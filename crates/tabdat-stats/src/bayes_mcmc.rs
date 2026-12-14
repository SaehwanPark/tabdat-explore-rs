//! Posterior simulation for bounded regression commands. Draws have
//! chain, retained iteration and original-unit parameter axes, in order.
mod autocorrelation;
pub use autocorrelation::posterior_chain_acf;
mod design;
mod gaussian;
mod logit;
pub use logit::fit_bayes_logit;
mod sur;
pub use sur::{BayesSurDesign, fit_bayes_sur};
mod prediction;
pub use prediction::BayesianPrediction;

use crate::{
  EstimationProblem, EstimationSample, StatsError,
  gaussian_diagnostics::{diagnostic, effective_size, mean, quantile, sample_variance, split},
  gaussian_imputation::Variates,
  penalized::{dot, sum},
};
use design::Design;
use serde::{Deserialize, Serialize};

pub const BAYES_MCMC_RNG: &str = "xoshiro256++/splitmix64/open52/box-muller/marsaglia-tsang-v1";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum BayesPrior {
  Normal { mean: f64, sd: f64 },
  Uniform { lower: f64, upper: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedBayesPrior {
  pub name: String,
  pub prior: BayesPrior,
  pub supplied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BayesMcmcOptions {
  pub draws: usize,
  pub burnin: usize,
  pub chains: usize,
  pub thin: usize,
  pub seed: u64,
  pub priors: Vec<(String, BayesPrior)>,
}
impl Default for BayesMcmcOptions {
  fn default() -> Self {
    Self {
      draws: 1000,
      burnin: 1000,
      chains: 4,
      thin: 1,
      seed: 0,
      priors: Vec::new(),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BayesMcmcMetrics {
  pub r_hat: Option<f64>,
  pub ess_bulk: Option<f64>,
  pub ess_tail: Option<f64>,
  pub mcse_mean: Option<f64>,
  pub mcse_sd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BayesMcmcEstimate {
  pub name: String,
  pub mean: f64,
  pub sd: f64,
  pub mcse: Option<f64>,
  pub ci_lower: f64,
  pub ci_upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BayesMcmcResult {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub command_name: String,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub sample: Option<EstimationSample>,
  pub draws: usize,
  pub burnin: usize,
  pub chains: usize,
  pub thin: usize,
  pub seed: u64,
  pub sampler: String,
  pub priors: Vec<NamedBayesPrior>,
  /// Means subtracted when fitting the intercept prior, zeros without it.
  pub predictor_centers: Vec<f64>,
  pub sigma_prior_scale: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sur: Option<BayesSurDesign>,
  pub ci_level: f64,
  pub estimates: Vec<BayesMcmcEstimate>,
  pub diagnostics: Vec<BayesMcmcMetrics>,
  /// Chain, retained iteration and parameter. Excluded from the report envelope.
  pub samples: Vec<Vec<Vec<f64>>>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}
fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(message.into())
}

impl BayesMcmcOptions {
  fn sweeps(&self, p: usize) -> Result<usize, StatsError> {
    if !(12..=10_000).contains(&self.draws)
      || !(1..=8).contains(&self.chains)
      || self.burnin > 20_000
      || !(1..=100).contains(&self.thin)
    {
      return Err(invalid(
        "requires draws 12..10000, chains 1..8, burnin 0..20000 and thin 1..100",
      ));
    }
    let per = self.burnin + self.draws * self.thin;
    let total = per * self.chains;
    if total > 200_000
      || self.draws * self.chains > 40_000
      || self.draws as u64 * self.draws as u64 * self.chains as u64 * (p as u64 + 1) > 2_000_000_000
    {
      return Err(invalid(
        "posterior sample or diagnostic work exceeds the limit",
      ));
    }
    Ok(per)
  }
}

// Deterministic separate chain streams. Response simulation uses a distinct
// domain so no prediction consumes a fitting innovation.
fn chain_seed(seed: u64, chain: usize) -> u64 {
  seed.wrapping_add((chain as u64).wrapping_mul(0xD2B74407B1CE6E93))
}

fn stream(seed: u64, chain: usize) -> Variates {
  Variates::new(chain_seed(seed, chain))
}

fn summarize(
  name: &str,
  chains: &[Vec<f64>],
) -> Result<(BayesMcmcEstimate, BayesMcmcMetrics), StatsError> {
  let mut all = chains.iter().flatten().copied().collect::<Vec<_>>();
  let center = mean(&all);
  let sd = sample_variance(&all, center).sqrt();
  if !center.is_finite() || !sd.is_finite() || sd <= 0. {
    return Err(failed("posterior draws have no representable variation"));
  }
  let ranked = diagnostic(chains);
  let ess = effective_size(&split(chains)).filter(|v| v.is_finite() && *v > 0.);
  let mcse = ess.map(|size| sd / size.sqrt()).filter(|v| v.is_finite());
  // The uncertainty of SD depends on the autocorrelation of squared
  // deviations, which can be quite different from that of the draws.
  // Standardize first so the fourth moment cannot overflow.
  let squared = chains
    .iter()
    .map(|chain| {
      chain
        .iter()
        .map(|x| ((x - center) / sd).powi(2))
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let m2 = (all.len() - 1) as f64 / all.len() as f64;
  let v2 = sum(squared.iter().flatten().map(|x| (x - m2).powi(2))) / all.len() as f64;
  let mcse_sd = effective_size(&split(&squared))
    .filter(|v| v.is_finite() && *v > 0.)
    .map(|size| sd * (v2 / (4. * m2 * size)).sqrt())
    .filter(|v| v.is_finite());
  all.sort_unstable_by(f64::total_cmp);
  let estimate = BayesMcmcEstimate {
    name: name.into(),
    mean: center,
    sd,
    mcse,
    ci_lower: quantile(&all, 0.025),
    ci_upper: quantile(&all, 0.975),
  };
  let metrics = BayesMcmcMetrics {
    r_hat: ranked.r_hat.filter(|v| chains.len() > 1 && v.is_finite()),
    ess_bulk: ranked.ess_bulk.filter(|v| v.is_finite()),
    ess_tail: ranked.ess_tail.filter(|v| v.is_finite()),
    mcse_mean: mcse,
    mcse_sd,
  };
  Ok((estimate, metrics))
}

fn summarize_parameters<'a>(
  names: impl Iterator<Item = &'a str>,
  samples: &[Vec<Vec<f64>>],
) -> Result<(Vec<BayesMcmcEstimate>, Vec<BayesMcmcMetrics>), StatsError> {
  let mut estimates = Vec::new();
  let mut diagnostics = Vec::new();
  for (j, name) in names.enumerate() {
    let chains = samples
      .iter()
      .map(|chain| chain.iter().map(|draw| draw[j]).collect::<Vec<_>>())
      .collect::<Vec<_>>();
    let (point, metrics) = summarize(name, &chains)?;
    estimates.push(point);
    diagnostics.push(metrics);
  }
  Ok((estimates, diagnostics))
}

fn report(
  problem: &EstimationProblem,
  options: &BayesMcmcOptions,
  design: Design,
  sampler: &str,
  samples: Vec<Vec<Vec<f64>>>,
) -> Result<BayesMcmcResult, StatsError> {
  let names = design
    .priors
    .iter()
    .map(|v| v.name.as_str())
    .chain(design.sigma_scale.map(|_| "sigma"));
  let (estimates, diagnostics) = summarize_parameters(names, &samples)?;
  Ok(BayesMcmcResult {
    outcome: problem.outcome.clone(),
    predictors: problem.predictor_names.clone(),
    command_name: if design.sigma_scale.is_some() {
      "regress"
    } else {
      "logit"
    }
    .into(),
    include_intercept: problem.include_intercept,
    observation_count: problem.observation_count(),
    sample: problem.sample.clone(),
    draws: options.draws,
    burnin: options.burnin,
    chains: options.chains,
    thin: options.thin,
    seed: options.seed,
    sampler: sampler.into(),
    priors: design.priors,
    predictor_centers: design.centers,
    sigma_prior_scale: design.sigma_scale,
    sur: None,
    ci_level: 0.95,
    estimates,
    diagnostics,
    samples,
  })
}

pub use gaussian::fit_bayes_gaussian;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BayesContrast {
  pub estimate: BayesMcmcEstimate,
  pub diagnostics: BayesMcmcMetrics,
  pub probability_positive: f64,
}

impl BayesMcmcResult {
  /// Apply the same affine function to each retained parameter vector.
  /// Between-parameter dependence is preserved in the resulting chains.
  pub fn contrast(
    &self,
    name: &str,
    weights: &[f64],
    offset: f64,
  ) -> Result<BayesContrast, StatsError> {
    if weights.len() != self.estimates.len()
      || weights.is_empty()
      || weights.iter().any(|w| !w.is_finite())
      || !offset.is_finite()
      || !(1..=8).contains(&self.chains)
      || !(12..=100_000).contains(&self.draws)
      || self.chains * self.draws > 100_000
      || self.samples.len() != self.chains
      || self.samples.iter().any(|chain| chain.len() != self.draws)
    {
      return Err(invalid("invalid posterior contrast or sample dimensions"));
    }
    let mut positive = 0;
    let mut transformed = Vec::with_capacity(self.chains);
    for chain in &self.samples {
      let mut values = Vec::with_capacity(self.draws);
      for draw in chain {
        if draw.len() != weights.len() {
          return Err(invalid("invalid retained parameter dimensions"));
        }
        let value = offset + dot(weights, draw);
        if !value.is_finite() {
          return Err(invalid("non-finite posterior contrast"));
        }
        positive += usize::from(value > 0.);
        values.push(value);
      }
      transformed.push(values);
    }
    let (estimate, diagnostics) = summarize(name, &transformed)?;
    Ok(BayesContrast {
      estimate,
      diagnostics,
      probability_positive: positive as f64 / (self.draws * self.chains) as f64,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn diagnostics_match_arviz_for_continuous_chains() {
    // arviz_stats 1.3.3, array_stats on four 100-draw rows. Rank R-hat,
    // bulk ESS, tail ESS (.05, .95), MCSE mean and SD. Allow for the
    // inverse Gaussian CDF approximation and summation order.
    let chains = (1..=4)
      .map(|c| {
        (1..=100)
          .map(|i| {
            let base = (i * i * (7 + 2 * c) + i * (17 + 3 * c) + 31 * c) % 199;
            base as f64 / 199. - 0.5 + i as f64 / 50000. + c as f64 / 1000.
          })
          .collect()
      })
      .collect::<Vec<Vec<_>>>();
    let (point, d) = summarize("x", &chains).unwrap();
    assert_eq!(point.mcse, d.mcse_mean);
    for (value, target) in [
      (d.r_hat, 0.9961494903903366_f64),
      (d.ess_bulk, 304.07430645538784),
      (d.ess_tail, 336.22031358081597),
      (d.mcse_mean, 0.016150163573345262),
      (d.mcse_sd, 0.00625600456474967),
    ] {
      assert!(
        (value.unwrap() - target).abs() < 1e-8 * target,
        "{value:?} vs {target}"
      );
    }
  }
}
