//! Entry-zero exponential proportional hazards. With binary events the
//! exposure likelihood differs from the duration likelihood by a constant.
//! Share the fit and score covariance, and keep the retained duration model
//! independent of count diagnostics, responses and prediction semantics.
use crate::{
  EstimationProblem, EstimationSample, StatsError,
  binary::{BinaryCluster, BinaryOmnibusWald, omnibus_wald},
  estimates::NormalEstimate,
  fit_poisson_with_exposure,
  matrix::add_compensated,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod frailty;
pub use frailty::{fit_exponential_gamma, fit_exponential_inverse_gaussian};

pub const MAX_EXPONENTIAL_OBSERVATIONS: usize = 10_000;
pub const MAX_EXPONENTIAL_PARAMETERS: usize = 64;
pub const MAX_EXPONENTIAL_WORK: usize = 20_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExponentialResult {
  /// Optional slope display, omitted from retained fits and ordinary reports.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub hazard_ratios: Option<Vec<crate::HazardRatio>>,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub all_failures: bool,
  pub time_variable: String,
  pub failure_variable: String,
  pub predictor_names: Vec<String>,
  pub include_intercept: bool,
  pub robust: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster: Option<BinaryCluster>,
  pub observation_count: usize,
  pub failure_count: usize,
  pub censored_count: usize,
  pub coefficients: Vec<NormalEstimate>,
  /// With independent frailty the last covariance coordinate is lnfrailty.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub inverse_gaussian_frailty: Option<crate::InverseGaussianFrailty>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub gamma_frailty: Option<crate::InverseGaussianFrailty>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub covariance_correction: f64,
  pub log_likelihood: f64,
  pub normalized_log_likelihood: f64,
  pub null_log_likelihood: f64,
  pub null_normalized_log_likelihood: f64,
  pub likelihood_ratio: f64,
  pub likelihood_ratio_df: usize,
  pub likelihood_ratio_p_value: Option<f64>,
  pub omnibus_wald: BinaryOmnibusWald,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
  pub fitted_xb: Vec<f64>,
  pub fitted_hazard: Vec<f64>,
  pub fitted_cumulative_hazard: Vec<f64>,
  pub fitted_survival: Vec<f64>,
  pub sample: Option<EstimationSample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExponentialPredictionKind {
  Xb,
  Hazard,
  CumulativeHazard,
  Survival,
}

fn invalid(s: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("exponential: {s}"))
}
fn failed(s: &str) -> StatsError {
  StatsError::EstimationFailed(format!("exponential: {s}"))
}

/// The response contains time and the same-length event indicator contains
/// exact zeroes and ones. Optional cluster keys must align with these rows.
pub fn fit_exponential(
  problem: &EstimationProblem,
  failure_variable: &str,
  events: &[f64],
  robust: bool,
  cluster_variable: Option<&str>,
) -> Result<ExponentialResult, StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let k = problem.parameter_count();
  if n > MAX_EXPONENTIAL_OBSERVATIONS
    || k > MAX_EXPONENTIAL_PARAMETERS
    || n <= k
    || n * k * k > MAX_EXPONENTIAL_WORK
  {
    return Err(invalid("requires N<=10000, P<=64, N>P and N*P^2<=20000000"));
  }
  if failure_variable.trim().is_empty()
    || failure_variable == problem.outcome
    || events.len() != n
    || events.iter().any(|&v| v != 0. && v != 1.)
    || problem.response.iter().any(|&v| v <= 0.)
  {
    return Err(invalid(
      "require positive time and a distinct aligned binary failure indicator",
    ));
  }
  let failure_count = events.iter().filter(|&&d| d == 1.).count();
  if failure_count == 0 {
    return Err(invalid("at least one observed failure is required"));
  }
  if let Some(s) = &problem.sample
    && (s.total_observations < n
      || s.dropped_observations != s.total_observations - n
      || s
        .retained_indices
        .iter()
        .any(|&i| i >= s.total_observations)
      || s.retained_indices.iter().collect::<BTreeSet<_>>().len() != n)
  {
    return Err(invalid(
      "require consistent sample counts and unique original positions",
    ));
  }
  let mut exposure = problem.clone();
  exposure.outcome = failure_variable.to_owned();
  exposure.response.copy_from_slice(events);
  let fit = fit_poisson_with_exposure(
    &exposure,
    &problem.response,
    &problem.outcome,
    robust,
    cluster_variable,
  )
  .map_err(|e| failed(&format!("could not fit the event and exposure model ({e})")))?;
  // log L_normalized = sum[d*(xb+log(t)) - t*exp(xb)] for binary d.
  let (mut adjustment, mut corr) = (0., 0.);
  for (&time, &d) in problem.response.iter().zip(events) {
    if d == 1. {
      add_compensated(&mut adjustment, &mut corr, time.ln());
    }
  }
  let log_likelihood = fit.log_likelihood - adjustment;
  let null_log_likelihood = fit.null_log_likelihood - adjustment;
  if !log_likelihood.is_finite() || !null_log_likelihood.is_finite() {
    return Err(failed("duration likelihood is unrepresentable"));
  }
  let covariance_correction = match fit.cluster.as_ref() {
    Some(c) => c.group_count as f64 / (c.group_count - 1) as f64,
    None if robust => n as f64 / (n - 1) as f64,
    None => 1.,
  };
  let wald = fit.omnibus_wald.unwrap_or_else(|| {
    let values = fit.coefficients.iter().map(|v| v.value).collect::<Vec<_>>();
    omnibus_wald(&values, &fit.covariance, problem.include_intercept, None)
  });
  let mut result = ExponentialResult {
    all_failures: false,
    hazard_ratios: None,
    time_variable: problem.outcome.clone(),
    failure_variable: failure_variable.into(),
    predictor_names: fit.predictor_names,
    include_intercept: fit.include_intercept,
    robust: fit.robust,
    cluster: fit.cluster,
    observation_count: n,
    failure_count,
    censored_count: n - failure_count,
    coefficients: fit.coefficients,
    inverse_gaussian_frailty: None,
    gamma_frailty: None,
    covariance_matrix: fit.covariance,
    covariance_correction,
    log_likelihood,
    normalized_log_likelihood: fit.log_likelihood,
    null_log_likelihood,
    null_normalized_log_likelihood: fit.null_log_likelihood,
    likelihood_ratio: fit.likelihood_ratio,
    likelihood_ratio_df: fit.likelihood_ratio_df,
    likelihood_ratio_p_value: fit.likelihood_ratio_p_value,
    omnibus_wald: wald,
    iterations: fit.iterations,
    max_abs_scaled_score: fit.max_abs_scaled_score,
    max_abs_scaled_newton_step: fit.max_abs_scaled_newton_step,
    fitted_xb: Vec::with_capacity(n),
    fitted_hazard: Vec::with_capacity(n),
    fitted_cumulative_hazard: Vec::with_capacity(n),
    fitted_survival: Vec::with_capacity(n),
    sample: fit.sample,
  };
  for (row, &time) in problem.design_matrix.iter().zip(&problem.response) {
    let xb = index(&result, row)?;
    let hazard = positive(xb)?;
    let h = positive(xb + time.ln())?;
    result.fitted_xb.push(xb);
    result.fitted_hazard.push(hazard);
    result.fitted_cumulative_hazard.push(h);
    result.fitted_survival.push((-h).exp());
  }
  Ok(result)
}

fn index(result: &ExponentialResult, row: &[f64]) -> Result<f64, StatsError> {
  let skip = usize::from(result.include_intercept);
  if row.len() != result.predictor_names.len()
    || row.iter().any(|x| !x.is_finite())
    || result.coefficients.len() != row.len() + skip
  {
    return Err(invalid(
      "need finite predictors in fitted order and aligned parameters",
    ));
  }
  let mut value = if skip == 1 {
    result.coefficients[0].value
  } else {
    0.
  };
  let mut correction = 0.;
  for (x, b) in row.iter().zip(&result.coefficients[skip..]) {
    add_compensated(&mut value, &mut correction, x * b.value);
  }
  value
    .is_finite()
    .then_some(value)
    .ok_or_else(|| failed("unrepresentable log hazard"))
}

fn positive(log: f64) -> Result<f64, StatsError> {
  let value = log.exp();
  (value.is_finite() && value > 0.)
    .then_some(value)
    .ok_or_else(|| failed("positive hazard is unrepresentable"))
}

/// Current-time survival can round to one or zero. A direct request for a
/// positive hazard must be representable. Only an unmixed hazard is constant in time.
impl ExponentialResult {
  pub fn frailty_report(
    &self,
  ) -> Option<(crate::FrailtyDistribution, &crate::InverseGaussianFrailty)> {
    self
      .inverse_gaussian_frailty
      .as_ref()
      .map(|f| (crate::FrailtyDistribution::InverseGaussian, f))
      .or_else(|| {
        self
          .gamma_frailty
          .as_ref()
          .map(|f| (crate::FrailtyDistribution::Gamma, f))
      })
  }
}

pub fn exponential_predict_row(
  result: &ExponentialResult,
  row: &[f64],
  time: Option<f64>,
  kind: ExponentialPredictionKind,
) -> Result<f64, StatsError> {
  use ExponentialPredictionKind::*;
  let xb = index(result, row)?;
  let frailty = result.frailty_report();
  match kind {
    Xb => return Ok(xb),
    Hazard if frailty.is_none() => return positive(xb),
    _ => {}
  }
  let t = time
    .filter(|&t| t.is_finite() && t >= 0.)
    .ok_or_else(|| invalid("prediction requires nonnegative finite time"))?;
  if t == 0. {
    return match kind {
      Hazard => positive(xb),
      Survival => Ok(1.),
      _ => Ok(0.),
    };
  }
  let mut log = xb + t.ln();
  if let Some((dist, frailty)) = frailty {
    let marginal = crate::inverse_gaussian::MarginalHazard::for_prediction_dist(
      dist,
      log,
      frailty.log_variance,
    )?;
    if kind == Hazard {
      return positive(xb + marginal.log_hazard_adjustment);
    }
    log = marginal.log_cumulative;
  }
  if kind == Survival {
    Ok((-log.exp()).exp())
  } else {
    positive(log)
  }
}
