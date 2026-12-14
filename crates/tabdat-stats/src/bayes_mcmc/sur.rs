//! Joint Gaussian regression with a common prior on the original coefficients.
use super::*;
use crate::{
  BAYESIAN_SUR_PRIOR_PRECISION_DF, BayesianSurOptions, BayesianSurRow, SurEquation,
  sample_bayesian_sur, validate_sur_design,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BayesSurDesign {
  pub equations: [SurEquation; 2],
  pub prior_variance: f64,
  pub precision_df: usize,
}

fn variance(options: &BayesMcmcOptions) -> Result<f64, StatsError> {
  match options.priors.as_slice() {
    [] => Ok(10.),
    [(name, BayesPrior::Normal { mean, sd })]
      if name.eq_ignore_ascii_case("coefficients")
        && *mean == 0.
        && *sd > 0.
        && sd.powi(2).is_finite()
        && sd.powi(2).recip().is_finite() =>
    {
      Ok(sd.powi(2))
    }
    _ => Err(invalid(
      "bayes: sureg supports one shared prior(coefficients,normal(0,sd))",
    )),
  }
}

fn validate_options(opts: &BayesMcmcOptions) -> Result<(), StatsError> {
  if !(20..=100_000).contains(&opts.draws)
    || !(1..=8).contains(&opts.chains)
    || opts.burnin > 10_000
    || !(1..=100).contains(&opts.thin)
    || opts.draws * opts.thin > 100_000
    || opts.draws * opts.chains > 100_000
    || (opts.burnin + opts.draws * opts.thin) * opts.chains > 200_000
  {
    return Err(invalid(
      "bayes: sureg requires draws 20..100000, chains 1..8, burnin 0..10000, thin 1..100, draws*thin <= 100000, at most 100000 retained and 200000 total sweeps",
    ));
  }
  Ok(())
}

/// Fit two equations to complete rows in y1,x1,y2,x2 order. All prior
/// coefficients refer to the original (uncentered) units.
pub fn fit_bayes_sur(
  equations: &[SurEquation],
  rows: &[Vec<f64>],
  sample: EstimationSample,
  options: &BayesMcmcOptions,
) -> Result<BayesMcmcResult, StatsError> {
  validate_sur_design(equations, sample.total_observations)?;
  let [a, b] = equations else {
    return Err(invalid("bayes: sureg requires exactly two equations"));
  };
  if equations.iter().any(|eq| {
    eq.predictors.len() != 1
      || equations
        .iter()
        .any(|other| eq.predictors[0].eq_ignore_ascii_case(&other.outcome))
  }) {
    return Err(invalid(
      "bayes: sureg requires one exogenous predictor per equation",
    ));
  }
  if sample.total_observations > 10_000
    || rows.is_empty()
    || rows.len() != sample.retained_indices.len()
    || sample
      .total_observations
      .checked_sub(sample.dropped_observations)
      != Some(rows.len())
    || sample
      .retained_indices
      .windows(2)
      .any(|pair| pair[0] >= pair[1])
    || sample
      .retained_indices
      .iter()
      .any(|&i| i >= sample.total_observations)
    || sample.weights.is_some()
    || sample.cluster_groups.is_some()
  {
    return Err(invalid(
      "bayes: sureg requires 1..10000 ordered unweighted input rows and at least one complete pair",
    ));
  }
  validate_options(options)?;
  let prior_variance = variance(options)?;
  let paired = rows
    .iter()
    .map(|row| {
      let &[y1, x1, y2, x2] = row.as_slice() else {
        return Err(invalid("expected y1, x1, y2, x2"));
      };
      Ok(BayesianSurRow { x1, x2, y1, y2 })
    })
    .collect::<Result<Vec<_>, _>>()?;
  let mut samples = Vec::with_capacity(options.chains);
  for chain in 0..options.chains {
    let full = sample_bayesian_sur(
      &paired,
      BayesianSurOptions {
        prior_variance,
        burn: options.burnin,
        retained: options.draws * options.thin,
        seed: chain_seed(options.seed, chain),
      },
    )?;
    samples.push(
      full
        .into_iter()
        .skip(options.thin - 1)
        .step_by(options.thin)
        .map(Vec::from)
        .collect::<Vec<_>>(),
    );
  }
  let priors = equations
    .iter()
    .flat_map(|eq| {
      ["intercept", eq.predictors[0].as_str()]
        .into_iter()
        .map(|term| NamedBayesPrior {
          name: format!("{}__{term}", eq.outcome),
          prior: BayesPrior::Normal {
            mean: 0.,
            sd: prior_variance.sqrt(),
          },
          supplied: !options.priors.is_empty(),
        })
    })
    .collect::<Vec<_>>();
  let names = priors
    .iter()
    .map(|spec| spec.name.as_str())
    .chain(["sigma11", "sigma12", "sigma22"]);
  let (estimates, diagnostics) = summarize_parameters(names, &samples)?;
  Ok(BayesMcmcResult {
    outcome: format!("{}, {}", a.outcome, b.outcome),
    predictors: vec![a.predictors[0].clone(), b.predictors[0].clone()],
    command_name: "sureg".into(),
    include_intercept: true,
    observation_count: rows.len(),
    sample: Some(sample),
    draws: options.draws,
    burnin: options.burnin,
    chains: options.chains,
    thin: options.thin,
    seed: options.seed,
    sampler: "normal_wishart_gibbs".into(),
    priors,
    predictor_centers: vec![0.; 2],
    sigma_prior_scale: None,
    sur: Some(BayesSurDesign {
      equations: [a.clone(), b.clone()],
      prior_variance,
      precision_df: BAYESIAN_SUR_PRIOR_PRECISION_DF,
    }),
    ci_level: 0.95,
    estimates,
    diagnostics,
    samples,
  })
}
