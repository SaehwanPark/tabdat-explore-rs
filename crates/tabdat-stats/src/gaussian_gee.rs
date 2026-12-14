//! Gaussian GEE, including identity-link exchangeable and independent log-link means.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::distributions::chi_square_tail;
use crate::matrix::{
  choice_information_inverse, qr_decompose_with_response, solve_upper_triangular,
  xtx_inverse_from_r,
};
use crate::{EstimationProblem, EstimationSample, LogitEstimate, StatsError, normal_cdf};

const NORMAL_95: f64 = 1.959963984540054;
const COEFFICIENT_TOLERANCE: f64 = 1e-12;
const SCORE_TOLERANCE: f64 = 1e-10;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaussianGeeCorrelation {
  Independent,
  #[default]
  Exchangeable,
}

impl GaussianGeeCorrelation {
  pub const fn is_exchangeable(&self) -> bool {
    matches!(self, Self::Exchangeable)
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaussianGeeOptions {
  pub max_iterations: usize,
  pub correlation: GaussianGeeCorrelation,
}
impl Default for GaussianGeeOptions {
  fn default() -> Self {
    Self {
      max_iterations: 100,
      correlation: GaussianGeeCorrelation::Exchangeable,
    }
  }
}

/// Report both GEE covariance blocks. A user can select one for inference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeeCovariance {
  Working,
  Sandwich,
}

/// Normal and chi-square inference for one explicitly labeled covariance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianGeeInference {
  /// Present only for a requested identity-link G/(G-1) sandwich adjustment.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub group_adjustment: Option<f64>,
  pub coefficients: Vec<LogitEstimate>,
  pub covariance: Vec<Vec<f64>>,
  pub wald_statistic: f64,
  pub wald_df: usize,
  pub wald_p_value: f64,
}

impl GaussianGeeInference {
  pub fn parameter_names(&self) -> Vec<String> {
    self.coefficients.iter().map(|b| b.name.clone()).collect()
  }

  fn values(&self) -> Result<Vec<f64>, StatsError> {
    let k = self.coefficients.len();
    if k < 2
      || self
        .coefficients
        .iter()
        .map(|b| &b.name)
        .collect::<BTreeSet<_>>()
        .len()
        != k
    {
      return Err(invalid("GEE requires distinct intercept and slope names"));
    }
    Ok(self.coefficients.iter().map(|b| b.value).collect())
  }

  /// Reuse one complete working or sandwich block, with its fitted correction.
  pub fn lincom(
    &self,
    weights: &[f64],
    offset: f64,
    level: f64,
  ) -> Result<crate::NormalLinearCombinationInferenceResult, StatsError> {
    let contrast = crate::post_estimation::linear_combination_normal_inference(
      &self.values()?,
      &self.covariance,
      weights,
      offset,
      level,
    )?;
    if contrast.standard_error == 0. {
      return Err(StatsError::IncompatibleHypothesis(
        "GEE contrast needs positive sampling variance".into(),
      ));
    }
    Ok(contrast)
  }

  /// All supported GEE fits require more independent groups than coefficients.
  pub fn test(
    &self,
    r: &[Vec<f64>],
    rhs: &[f64],
  ) -> Result<crate::WaldChiSquareTestResult, StatsError> {
    if r.len() > self.coefficients.len() {
      return Err(StatsError::IncompatibleHypothesis(
        "too many restrictions for the GEE fit".into(),
      ));
    }
    crate::post_estimation::wald_chi_square_test(&self.values()?, &self.covariance, r, rhs)
  }

  /// Check the retained design order before scoring current rows.
  pub fn index_inference(
    &self,
    predictors: &[String],
    level: Option<f64>,
  ) -> Result<crate::LinearIndexInference, StatsError> {
    if !self
      .coefficients
      .iter()
      .skip(1)
      .map(|b| &b.name)
      .eq(predictors)
    {
      return Err(invalid("GEE predictor and coefficient names must align"));
    }
    crate::LinearIndexInference::normal(self.values()?, self.covariance.clone(), level)
  }

  /// Recompute all normal and joint tests from a raw identity-link unit
  /// sandwich. The multiplier applies to the covariance, not the standard errors.
  pub fn with_group_adjustment(&self, groups: usize) -> Result<Self, StatsError> {
    let k = self.coefficients.len();
    if groups < 2
      || self.group_adjustment.is_some()
      || k < 2
      || self.wald_df != k - 1
      || self.covariance.len() != k
      || self.covariance.iter().any(|row| row.len() != k)
    {
      return Err(invalid(
        "group adjustment needs a raw sandwich, aligned parameters and at least two groups",
      ));
    }
    let multiplier = groups as f64 / (groups - 1) as f64;
    let values = self
      .coefficients
      .iter()
      .map(|c| c.value)
      .collect::<Vec<_>>();
    let names = self
      .coefficients
      .iter()
      .map(|c| c.name.clone())
      .collect::<Vec<_>>();
    let mut adjusted = inference(
      &names,
      &values,
      crate::matrix::scale(&self.covariance, multiplier),
    )?;
    adjusted.group_adjustment = Some(multiplier);
    Ok(adjusted)
  }
}

/// Owned marginal mean model with separate working and group-score inference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianGeeResult {
  /// Omitted for existing fits, which expose both blocks without selecting one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub postestimation_covariance: Option<crate::GeeCovariance>,
  #[serde(
    rename = "correlation_structure",
    default,
    skip_serializing_if = "GaussianGeeCorrelation::is_exchangeable"
  )]
  pub correlation: GaussianGeeCorrelation,
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub entity_variable: String,
  pub observation_count: usize,
  pub group_count: usize,
  pub minimum_group_size: usize,
  pub maximum_group_size: usize,
  pub singleton_group_count: usize,
  pub ordered_pair_count: usize,
  pub phi: f64,
  pub rho: f64,
  pub working: GaussianGeeInference,
  pub sandwich: GaussianGeeInference,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub fitted_means: Vec<f64>,
  pub sample: EstimationSample,
}

/// Independent Gaussian log-link GEE. The mean and correction differ from
/// identity-link GEE even when both use independent working correlation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianLogGeeResult {
  pub fit: GaussianGeeResult,
  pub start_values: Vec<f64>,
  pub relative_full_gauss_newton_step: f64,
  pub evaluation_work: usize,
  pub sandwich_correction: f64,
}

pub fn fit_gaussian_log_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
) -> Result<GaussianLogGeeResult, StatsError> {
  let design = gaussian_gee_design(problem, entity_variable, 1)?;
  if design.sample.total_observations > crate::nls::MAX_NLS_OBSERVATIONS
    || problem.predictor_names.len() + 1 > crate::nls::MAX_NLS_PARAMETERS
    || design
      .sample
      .retained_indices
      .windows(2)
      .any(|w| w[0] >= w[1])
    || problem
      .predictor_names
      .iter()
      .any(|name| name == "intercept")
  {
    return Err(invalid(
      "log link requires ordered samples, at most 10000 rows, 1..31 slopes and no reserved intercept name",
    ));
  }
  crate::nls::log_gee_solution(problem, entity_variable, &design.groups, design.sample)
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("xtgee: {message}"))
}
fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("xtgee: {message}"))
}

fn fit_independent(
  problem: &EstimationProblem,
  entity_variable: &str,
  x: &[Vec<f64>],
  groups: &[Vec<usize>],
  scales: &[f64],
  group_size_bounds: (usize, usize),
  sample: &EstimationSample,
) -> Result<GaussianGeeResult, StatsError> {
  let (minimum_group_size, maximum_group_size) = group_size_bounds;
  let y = &problem.response;
  let k = x.first().map_or(0, Vec::len);

  // With R=I, a single scaled QR solve is the GEE coefficient update and equals
  // OLS on this exact joint-finite sample. The returned second matrix is (X'X)^-1.
  let (beta, bread) = whiten_and_solve(x, y, groups, scales, 1.0, 0.0)?;
  let residual = y
    .iter()
    .zip(x)
    .map(|(response, row)| {
      response
        - row
          .iter()
          .zip(&beta)
          .map(|(value, coefficient)| value * coefficient)
          .sum::<f64>()
    })
    .collect::<Vec<_>>();
  let rss = residual.iter().map(|value| value * value).sum::<f64>();
  let phi = rss / y.len() as f64;
  let response_scale = y.iter().map(|value| value.abs()).fold(0.0_f64, f64::max);
  if !rss.is_finite()
    || !phi.is_finite()
    || phi <= 0.0
    || phi.sqrt() <= 128.0 * f64::EPSILON * response_scale
  {
    return Err(failed("nonfinite or numerically zero residual scale"));
  }

  let working_covariance = bread
    .iter()
    .map(|row| row.iter().map(|value| phi * value).collect::<Vec<_>>())
    .collect::<Vec<_>>();
  let mut meat = vec![vec![0.0; k]; k];
  for group in groups {
    let score = (0..k)
      .map(|column| {
        group
          .iter()
          .map(|&row| x[row][column] * residual[row])
          .sum::<f64>()
      })
      .collect::<Vec<_>>();
    if score.iter().any(|value| !value.is_finite()) {
      return Err(failed("nonfinite independent-GEE group score"));
    }
    for i in 0..k {
      for j in 0..k {
        meat[i][j] += score[i] * score[j];
      }
    }
  }
  let sandwich_covariance = crate::matrix::sandwich(&bread, &meat)?;
  let score = (0..k)
    .map(|column| {
      residual
        .iter()
        .zip(x)
        .map(|(error, row)| row[column] * error)
        .sum::<f64>()
    })
    .collect::<Vec<_>>();
  let scaled_step = (0..k)
    .map(|i| (0..k).map(|j| bread[i][j] * score[j]).sum::<f64>().abs() / (1.0 + beta[i].abs()))
    .fold(0.0_f64, f64::max);
  if !scaled_step.is_finite() || scaled_step > SCORE_TOLERANCE {
    return Err(failed(
      "independent estimating-score certificate did not pass",
    ));
  }
  let names = problem.parameter_names();
  let working = inference(&names, &beta, working_covariance)?;
  let sandwich = inference(&names, &beta, sandwich_covariance)?;
  let fitted_means = x
    .iter()
    .map(|row| {
      row
        .iter()
        .zip(&beta)
        .map(|(value, coefficient)| value * coefficient)
        .sum()
    })
    .collect::<Vec<f64>>();
  if fitted_means.iter().any(|value| !value.is_finite()) {
    return Err(failed("nonfinite fitted means"));
  }
  Ok(GaussianGeeResult {
    postestimation_covariance: None,
    correlation: GaussianGeeCorrelation::Independent,
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    entity_variable: entity_variable.into(),
    observation_count: y.len(),
    group_count: groups.len(),
    minimum_group_size,
    maximum_group_size,
    singleton_group_count: groups.iter().filter(|group| group.len() == 1).count(),
    ordered_pair_count: 0,
    phi,
    rho: 0.0,
    working,
    sandwich,
    iterations: 1,
    max_abs_scaled_score: scaled_step,
    fitted_means,
    sample: sample.clone(),
  })
}

// Applying the symmetric inverse square root preserves admissible negative rho;
// it is not a random-intercept variance-component transformation.
fn whiten_and_solve(
  x: &[Vec<f64>],
  y: &[f64],
  groups: &[Vec<usize>],
  scales: &[f64],
  phi: f64,
  rho: f64,
) -> Result<(Vec<f64>, Vec<Vec<f64>>), StatsError> {
  let k = scales.len();
  let max_size = groups.iter().map(Vec::len).max().unwrap_or(0);
  if !phi.is_finite()
    || phi <= 0.0
    || !rho.is_finite()
    || rho >= 1.0
    || 1.0 + (max_size - 1) as f64 * rho <= 0.0
  {
    return Err(failed(
      "nonpositive scale or non-positive-definite exchangeable correlation",
    ));
  }
  let multiplier = 1.0 / (phi * (1.0 - rho)).sqrt();
  let mut wx = vec![vec![0.0; k]; x.len()];
  let mut wy = vec![0.0; y.len()];
  for group in groups {
    let n = group.len() as f64;
    let theta = 1.0 - ((1.0 - rho) / (1.0 + (n - 1.0) * rho)).sqrt();
    let ym = group.iter().map(|&i| y[i]).sum::<f64>() / n;
    let xm = (0..k)
      .map(|j| group.iter().map(|&i| x[i][j]).sum::<f64>() / n)
      .collect::<Vec<_>>();
    for &i in group {
      wy[i] = multiplier * (y[i] - theta * ym);
      for j in 0..k {
        wx[i][j] = multiplier * (x[i][j] - theta * xm[j]) / scales[j];
      }
    }
  }
  if wy.iter().chain(wx.iter().flatten()).any(|v| !v.is_finite()) {
    return Err(failed("nonfinite whitened design or response"));
  }
  let qr = qr_decompose_with_response(&wx, &wy)?;
  let b = solve_upper_triangular(&qr.r, &qr.qty)?
    .iter()
    .zip(scales)
    .map(|(v, s)| v / s)
    .collect::<Vec<_>>();
  let normalized = xtx_inverse_from_r(&qr.r)?;
  let covariance = (0..k)
    .map(|i| {
      (0..k)
        .map(|j| normalized[i][j] / scales[i] / scales[j])
        .collect()
    })
    .collect::<Vec<Vec<f64>>>();
  if b
    .iter()
    .chain(covariance.iter().flatten())
    .any(|v| !v.is_finite())
  {
    return Err(failed("nonfinite coefficients or working covariance"));
  }
  Ok((b, covariance))
}

fn moments(
  y: &[f64],
  x: &[Vec<f64>],
  groups: &[Vec<usize>],
  b: &[f64],
  pairs: usize,
) -> Result<(Vec<f64>, f64, f64), StatsError> {
  let residual = y
    .iter()
    .zip(x)
    .map(|(y, row)| y - row.iter().zip(b).map(|(x, b)| x * b).sum::<f64>())
    .collect::<Vec<_>>();
  let sumsq = residual.iter().map(|v| v * v).sum::<f64>();
  let phi = sumsq / y.len() as f64;
  let cross = groups
    .iter()
    .map(|g| {
      let sum = g.iter().map(|&i| residual[i]).sum::<f64>();
      sum * sum - g.iter().map(|&i| residual[i] * residual[i]).sum::<f64>()
    })
    .sum::<f64>();
  let rho = cross / (phi * pairs as f64);
  let response_scale = y.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
  if !phi.is_finite()
    || phi.sqrt() <= 128.0 * f64::EPSILON * response_scale
    || !rho.is_finite()
    || residual.iter().any(|v| !v.is_finite())
  {
    return Err(failed(
      "nonfinite or numerically zero residual scale or correlation",
    ));
  }
  Ok((residual, phi, rho))
}

pub(crate) fn inference(
  names: &[String],
  b: &[f64],
  covariance: Vec<Vec<f64>>,
) -> Result<GaussianGeeInference, StatsError> {
  let k = b.len();
  let se = (0..k).map(|i| covariance[i][i].sqrt()).collect::<Vec<_>>();
  if se.iter().any(|v| !v.is_finite() || *v <= 0.0)
    || covariance.iter().flatten().any(|v| !v.is_finite())
  {
    return Err(failed("nonpositive or nonfinite coefficient variance"));
  }
  let coefficients = (0..k)
    .map(|i| {
      let statistic = b[i] / se[i];
      LogitEstimate {
        name: names[i].clone(),
        value: b[i],
        standard_error: se[i],
        statistic,
        p_value: 2.0 * normal_cdf(-statistic.abs()),
        confidence_lower: b[i] - NORMAL_95 * se[i],
        confidence_upper: b[i] + NORMAL_95 * se[i],
      }
    })
    .collect::<Vec<_>>();
  // Standardizing the slope covariance keeps its Cholesky scale-independent.
  let corr = (1..k)
    .map(|i| (1..k).map(|j| covariance[i][j] / se[i] / se[j]).collect())
    .collect::<Vec<Vec<f64>>>();
  let inverse = choice_information_inverse(&corr)?;
  let z = (1..k).map(|i| b[i] / se[i]).collect::<Vec<_>>();
  let wald = (0..k - 1)
    .map(|i| (0..k - 1).map(|j| z[i] * inverse[i][j] * z[j]).sum::<f64>())
    .sum::<f64>();
  let p = chi_square_tail(wald, k - 1);
  if !wald.is_finite()
    || wald < 0.0
    || !p.is_finite()
    || coefficients.iter().any(|c| {
      !c.statistic.is_finite()
        || !c.p_value.is_finite()
        || !c.confidence_lower.is_finite()
        || !c.confidence_upper.is_finite()
    })
  {
    return Err(failed("nonfinite normal or Wald inference"));
  }
  Ok(GaussianGeeInference {
    group_adjustment: None,
    coefficients,
    covariance,
    wald_statistic: wald,
    wald_df: k - 1,
    wald_p_value: p,
  })
}

struct GaussianGeeDesign<'a> {
  x: Vec<Vec<f64>>,
  groups: Vec<Vec<usize>>,
  scales: Vec<f64>,
  sample: &'a EstimationSample,
  ordered_pairs: usize,
}

fn gaussian_gee_design<'a>(
  problem: &'a EstimationProblem,
  entity_variable: &str,
  max_iterations: usize,
) -> Result<GaussianGeeDesign<'a>, StatsError> {
  problem.validate()?;
  let n = problem.response.len();
  let slopes = problem.predictor_names.len();
  let k = slopes + 1;
  if !problem.include_intercept
    || problem.weights.is_some()
    || entity_variable.trim().is_empty()
    || max_iterations == 0
    || max_iterations > 100
    || !(1..=32).contains(&slopes)
    || problem
      .predictor_names
      .iter()
      .collect::<BTreeSet<_>>()
      .len()
      != slopes
    || problem
      .predictor_names
      .iter()
      .any(|name| name == &problem.intercept_name)
  {
    return Err(invalid(
      "requires intercept, unique K1..32 slopes, group name, no weights and iteration bound1..100",
    ));
  }
  let sample = problem
    .sample
    .as_ref()
    .ok_or_else(|| invalid("requires sample-aligned group keys"))?;
  let keys = sample
    .cluster_groups
    .as_ref()
    .ok_or_else(|| invalid("requires sample-aligned group keys"))?;
  if sample.weights.is_some()
    || keys.len() != n
    || n.checked_add(sample.dropped_observations) != Some(sample.total_observations)
    || sample.total_observations > 40000
    || sample.total_observations.saturating_mul(k * k) > 20_000_000
    || sample.retained_indices.len() != n
    || sample
      .retained_indices
      .iter()
      .any(|&i| i >= sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .collect::<BTreeSet<_>>()
      .len()
      != n
  {
    return Err(invalid(
      "invalid sample mapping, weights, group alignment or resource bound",
    ));
  }
  let mut map = BTreeMap::<&str, Vec<usize>>::new();
  for (i, key) in keys.iter().enumerate() {
    map.entry(key).or_default().push(i);
  }
  let groups = map.into_values().collect::<Vec<_>>();
  let g = groups.len();
  if g > 10000 || g <= k {
    return Err(invalid(
      "requires at most10000 groups and G>parameter count",
    ));
  }
  let ordered_pairs = groups
    .iter()
    .map(|group| group.len() * (group.len() - 1))
    .sum::<usize>();
  let x = problem
    .design_matrix
    .iter()
    .map(|row| {
      std::iter::once(1.0)
        .chain(row.iter().copied())
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let scales = (0..k)
    .map(|j| x.iter().map(|row| row[j].abs()).fold(0.0, f64::max))
    .collect::<Vec<_>>();
  if scales.iter().any(|v| !v.is_finite() || *v == 0.0) {
    return Err(invalid("zero or nonfinite design column"));
  }
  Ok(GaussianGeeDesign {
    x,
    groups,
    scales,
    sample,
    ordered_pairs,
  })
}

pub(crate) struct ExchangeableGaussianGeePoint {
  pub(crate) beta: Vec<f64>,
  pub(crate) phi: f64,
  pub(crate) rho: f64,
  residual: Vec<f64>,
  working: Vec<Vec<f64>>,
  iterations: usize,
  max_scaled_score: f64,
}

fn exchangeable_gaussian_gee_point(
  design: &GaussianGeeDesign<'_>,
  y: &[f64],
  max_iterations: usize,
) -> Result<ExchangeableGaussianGeePoint, StatsError> {
  let GaussianGeeDesign {
    x,
    groups,
    scales,
    ordered_pairs: pairs,
    ..
  } = design;
  if *pairs == 0 {
    return Err(invalid("requires at least one within-group pair"));
  }
  let (mut b, _) = whiten_and_solve(x, y, groups, scales, 1.0, 0.0)?;
  let mut iterations = 0;
  let mut converged = false;
  while iterations < max_iterations {
    let (_, phi, rho) = moments(y, x, groups, &b, *pairs)?;
    let (next, _) = whiten_and_solve(x, y, groups, scales, phi, rho)?;
    iterations += 1;
    let relative = next
      .iter()
      .zip(&b)
      .map(|(a, b)| (a - b).abs() / (1.0 + b.abs()))
      .fold(0.0, f64::max);
    b = next;
    if relative <= COEFFICIENT_TOLERANCE {
      converged = true;
      break;
    }
  }
  if !converged || iterations >= max_iterations {
    return Err(failed(
      "coefficient iteration did not converge strictly before iteration limit",
    ));
  }
  let (residual, phi, rho) = moments(y, x, groups, &b, *pairs)?;
  let (step_fit, working) = whiten_and_solve(x, y, groups, scales, phi, rho)?;
  let max_scaled_score = step_fit
    .iter()
    .zip(&b)
    .map(|(a, b)| (a - b).abs() / (1.0 + b.abs()))
    .fold(0.0, f64::max);
  if !max_scaled_score.is_finite() || max_scaled_score > SCORE_TOLERANCE {
    return Err(failed(
      "final inverse-bread-scaled score failed convergence guard",
    ));
  }
  Ok(ExchangeableGaussianGeePoint {
    beta: b,
    phi,
    rho,
    residual,
    working,
    iterations,
    max_scaled_score,
  })
}

/// Estimate the marginal point for a bootstrap sample before analytic inference.
pub(crate) fn fit_exchangeable_gaussian_gee_point(
  problem: &EstimationProblem,
  entity_variable: &str,
) -> Result<ExchangeableGaussianGeePoint, StatsError> {
  let max_iterations = GaussianGeeOptions::default().max_iterations;
  let design = gaussian_gee_design(problem, entity_variable, max_iterations)?;
  exchangeable_gaussian_gee_point(&design, &problem.response, max_iterations)
}

/// Fit jointly finite, sample-aligned rows; callers select missing cases first.
/// Requires an intercept, explicit group keys and no weights. Both working and
/// uncorrected unit-sandwich normal inference are always returned.
pub fn fit_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  options: &GaussianGeeOptions,
) -> Result<GaussianGeeResult, StatsError> {
  let design = gaussian_gee_design(problem, entity_variable, options.max_iterations)?;
  let GaussianGeeDesign {
    x,
    groups,
    scales,
    sample,
    ordered_pairs: pairs,
  } = &design;
  let min_size = groups.iter().map(Vec::len).min().unwrap();
  let max_size = groups.iter().map(Vec::len).max().unwrap();
  if options.correlation == GaussianGeeCorrelation::Independent {
    return fit_independent(
      problem,
      entity_variable,
      x,
      groups,
      scales,
      (min_size, max_size),
      sample,
    );
  }
  let ExchangeableGaussianGeePoint {
    beta: b,
    phi,
    rho,
    residual,
    working,
    iterations,
    max_scaled_score,
  } = exchangeable_gaussian_gee_point(&design, &problem.response, options.max_iterations)?;
  let k = b.len();
  let mut meat = vec![vec![0.0; k]; k];
  for group in groups {
    let size = group.len() as f64;
    let adjustment = rho / (1.0 + (size - 1.0) * rho);
    let sum = group.iter().map(|&i| residual[i]).sum::<f64>();
    let score = (0..k)
      .map(|j| {
        group
          .iter()
          .map(|&i| x[i][j] * (residual[i] - adjustment * sum))
          .sum::<f64>()
          / (phi * (1.0 - rho))
      })
      .collect::<Vec<_>>();
    for i in 0..k {
      for j in 0..k {
        meat[i][j] += score[i] * score[j];
      }
    }
  }
  let sandwich = crate::matrix::sandwich(&working, &meat)?;
  let names = problem.parameter_names();
  let working = inference(&names, &b, working)?;
  let sandwich = inference(&names, &b, sandwich)?;
  let fitted_means = x
    .iter()
    .map(|row| row.iter().zip(&b).map(|(x, b)| x * b).sum::<f64>())
    .collect::<Vec<_>>();
  if fitted_means.iter().any(|v| !v.is_finite()) {
    return Err(failed("nonfinite fitted means"));
  }
  Ok(GaussianGeeResult {
    postestimation_covariance: None,
    correlation: GaussianGeeCorrelation::Exchangeable,
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    entity_variable: entity_variable.into(),
    observation_count: problem.observation_count(),
    group_count: groups.len(),
    minimum_group_size: min_size,
    maximum_group_size: max_size,
    singleton_group_count: groups.iter().filter(|group| group.len() == 1).count(),
    ordered_pair_count: *pairs,
    phi,
    rho,
    working,
    sandwich,
    iterations,
    max_abs_scaled_score: max_scaled_score,
    fitted_means,
    sample: (*sample).clone(),
  })
}
