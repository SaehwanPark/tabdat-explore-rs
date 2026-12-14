//! Balanced time-keyed Gaussian identity-link GEE.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use serde::{Deserialize, Serialize};

use crate::bootstrap::{BOOTSTRAP_RNG, BootstrapCoefficient, draw_index, summarize_pairs};
use crate::matrix::{qr_decompose_with_response, solve_upper_triangular, xtx_inverse_from_r};
use crate::{EstimationProblem, EstimationSample, GaussianGeeInference, StatsError};

mod pooled_pivot;
mod stability;
pub use pooled_pivot::PooledPivotDiagnostics;
pub use stability::{
  PooledPivotAttempt, PooledPivotPoint, PooledPivotStabilityResult, diagnose_pooled_pivot_gee,
};

const COEFFICIENT_TOLERANCE: f64 = 1e-6;
const SCORE_TOLERANCE: f64 = 1e-6;
const MAX_PERIODS: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkingCorrelation {
  Unstructured,
  PooledPivot,
  Ar1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnstructuredGaussianGeeOptions {
  pub max_iterations: usize,
}

impl Default for UnstructuredGaussianGeeOptions {
  fn default() -> Self {
    Self {
      max_iterations: 100,
    }
  }
}

/// Owned marginal fit and inference on a balanced time grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimedGaussianGeeResult {
  /// Omitted for existing fits, which expose both blocks without selecting one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub postestimation_covariance: Option<crate::GeeCovariance>,
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub entity_variable: String,
  pub time_variable: String,
  pub time_values: Vec<f64>,
  pub observation_count: usize,
  pub group_count: usize,
  pub period_count: usize,
  /// The scale divisor is N-K for period standardization and N otherwise.
  pub phi: f64,
  /// The score block is indexed by score_time_values for a pooled pivot fit.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub pooled_pivot: Option<PooledPivotDiagnostics>,
  /// Positive definite working correlation on the score periods.
  pub correlation_matrix: Vec<Vec<f64>>,
  pub working: GaussianGeeInference,
  /// Uncorrected panel-cluster sandwich covariance.
  pub sandwich: GaussianGeeInference,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub fitted_means: Vec<f64>,
  pub sample: EstimationSample,
}

/// Period standardization is the default. The pooled pivot method is explicit.
pub type UnstructuredGaussianGeeResult = TimedGaussianGeeResult;

/// Owned balanced AR(1) fit, including the lag-one Pearson moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ar1GaussianGeeResult {
  pub rho: f64,
  pub adjacent_pair_count: usize,
  #[serde(flatten)]
  pub fit: TimedGaussianGeeResult,
}

/// Read-only whole-entity pairs bootstrap of the Gaussian AR(1) point fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ar1GaussianGeeBootstrapResult {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
  pub time_variable: String,
  pub time_values: Vec<f64>,
  pub observation_count: usize,
  pub replications: usize,
  pub seed: u64,
  pub rng: String,
  pub confidence_level: f64,
  pub interval_method: String,
  pub cluster_labels: Vec<String>,
  pub cluster_sizes: Vec<usize>,
  /// Zero-based first-seen group indices, in draw order.
  pub replicate_cluster_indices: Vec<Vec<usize>>,
  pub replicate_coefficients: Vec<Vec<f64>>,
  pub original_rho: f64,
  pub original_phi: f64,
  pub replicate_rhos: Vec<f64>,
  pub replicate_phis: Vec<f64>,
  pub coefficients: Vec<BootstrapCoefficient>,
  pub covariance_parameter_names: Vec<String>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub sample: EstimationSample,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("xtgee: {message}"))
}

fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("xtgee: {message}"))
}

fn residuals(x: &[Vec<f64>], y: &[f64], beta: &[f64]) -> Vec<f64> {
  x.iter()
    .zip(y)
    .map(|(row, y)| y - row.iter().zip(beta).map(|(x, b)| x * b).sum::<f64>())
    .collect()
}

fn max_scaled_difference(left: &[f64], right: &[f64]) -> f64 {
  left
    .iter()
    .zip(right)
    .map(|(left, right)| (left - right).abs() / (1.0 + left.abs()))
    .fold(0.0, f64::max)
}

fn residual_moments(
  residual: &[f64],
  groups: &[&[usize]],
  period_count: usize,
) -> Result<Vec<Vec<f64>>, StatsError> {
  let mut moment_covariance = vec![vec![0.0; period_count]; period_count];
  for first in 0..period_count {
    for second in first..period_count {
      let cross = groups
        .iter()
        .map(|group| residual[group[first]] * residual[group[second]])
        .sum::<f64>()
        / groups.len() as f64;
      if !cross.is_finite() {
        return Err(failed("nonfinite unstructured Pearson covariance moment"));
      }
      moment_covariance[first][second] = cross;
      moment_covariance[second][first] = cross;
    }
  }
  Ok(moment_covariance)
}

fn pearson_correlation(
  residual: &[f64],
  groups: &[&[usize]],
  period_count: usize,
) -> Result<Vec<Vec<f64>>, StatsError> {
  let moment_covariance = residual_moments(residual, groups, period_count)?;
  let standard_deviations = (0..period_count)
    .map(|period| moment_covariance[period][period].sqrt())
    .collect::<Vec<_>>();
  if standard_deviations
    .iter()
    .any(|value| !value.is_finite() || *value <= f64::MIN_POSITIVE)
  {
    return Err(failed(
      "nonfinite or numerically zero Pearson residual scale by period",
    ));
  }
  let mut correlation = vec![vec![0.0; period_count]; period_count];
  for (period, row) in correlation.iter_mut().enumerate() {
    row[period] = 1.0;
  }
  for first in 0..period_count {
    for second in first + 1..period_count {
      let value =
        moment_covariance[first][second] / standard_deviations[first] / standard_deviations[second];
      correlation[first][second] = value;
      correlation[second][first] = value;
    }
  }
  Ok(correlation)
}

fn ar1_correlation(
  residual: &[f64],
  groups: &[&[usize]],
  period_count: usize,
) -> Result<Vec<Vec<f64>>, StatsError> {
  let observation_count = groups.len() * period_count;
  let phi = grouped_rss(residual, groups) / observation_count as f64;
  if !phi.is_finite() || phi <= 0.0 {
    return Err(failed("nonfinite or numerically zero Gaussian scale"));
  }
  let pair_count = groups.len() * (period_count - 1);
  let rho = groups
    .iter()
    .flat_map(|group| group.windows(2))
    .map(|pair| residual[pair[0]] * residual[pair[1]])
    .sum::<f64>()
    / pair_count as f64
    / phi;
  if !rho.is_finite() || rho.abs() >= 1.0 || 1.0 - rho * rho <= 1e-10 {
    return Err(failed(
      "AR(1) Pearson working correlation is singular or out of range",
    ));
  }
  Ok(
    (0..period_count)
      .map(|row| {
        (0..period_count)
          .map(|column| rho.powi(row.abs_diff(column) as i32))
          .collect()
      })
      .collect(),
  )
}

struct WorkingWeights {
  matrix: Vec<Vec<f64>>,
  periods: Vec<usize>,
  candidate: Option<Vec<Vec<f64>>>,
}

impl WorkingWeights {
  fn full(matrix: Vec<Vec<f64>>) -> Self {
    Self {
      periods: (0..matrix.len()).collect(),
      matrix,
      candidate: None,
    }
  }
}

impl WorkingCorrelation {
  fn estimate(
    self,
    residual: &[f64],
    groups: &[&[usize]],
    period_count: usize,
  ) -> Result<WorkingWeights, StatsError> {
    match self {
      Self::Unstructured => {
        pearson_correlation(residual, groups, period_count).map(WorkingWeights::full)
      }
      Self::PooledPivot => pooled_pivot::estimate(residual, groups, period_count),
      Self::Ar1 => ar1_correlation(residual, groups, period_count).map(WorkingWeights::full),
    }
  }
}

fn grouped_rss(residual: &[f64], groups: &[&[usize]]) -> f64 {
  groups
    .iter()
    .flat_map(|group| group.iter())
    .map(|&index| residual[index] * residual[index])
    .sum()
}

fn cholesky(correlation: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, StatsError> {
  let size = correlation.len();
  let mut lower = vec![vec![0.0; size]; size];
  for row in 0..size {
    if correlation[row].len() != size {
      return Err(invalid("working correlation matrix must be square"));
    }
    for column in 0..=row {
      let value = correlation[row][column]
        - (0..column)
          .map(|inner| lower[row][inner] * lower[column][inner])
          .sum::<f64>();
      if row == column {
        if !value.is_finite() || value <= 1e-12 {
          return Err(failed(
            "Pearson working correlation is not numerically positive definite",
          ));
        }
        lower[row][column] = value.sqrt();
      } else {
        lower[row][column] = value / lower[column][column];
      }
    }
  }
  Ok(lower)
}

fn solve_lower(lower: &[Vec<f64>], rhs: &[f64]) -> Vec<f64> {
  let mut solution = vec![0.0; rhs.len()];
  for row in 0..rhs.len() {
    let correction = (0..row)
      .map(|column| lower[row][column] * solution[column])
      .sum::<f64>();
    solution[row] = (rhs[row] - correction) / lower[row][row];
  }
  solution
}

fn solve_upper_from_lower(lower: &[Vec<f64>], rhs: &[f64]) -> Vec<f64> {
  let mut solution = vec![0.0; rhs.len()];
  for row in (0..rhs.len()).rev() {
    let correction = ((row + 1)..rhs.len())
      .map(|column| lower[column][row] * solution[column])
      .sum::<f64>();
    solution[row] = (rhs[row] - correction) / lower[row][row];
  }
  solution
}

fn gls_solve(
  x: &[Vec<f64>],
  y: &[f64],
  groups: &[&[usize]],
  weights: &WorkingWeights,
  scales: &[f64],
) -> Result<(Vec<f64>, Vec<Vec<f64>>), StatsError> {
  let lower = cholesky(&weights.matrix)?;
  let k = scales.len();
  let mut whitened_x = Vec::with_capacity(x.len());
  let mut whitened_y = Vec::with_capacity(y.len());
  for &group in groups {
    let mut prior_x = Vec::<Vec<f64>>::with_capacity(group.len());
    let mut prior_y = Vec::<f64>::with_capacity(group.len());
    for &period in &weights.periods {
      let index = group[period];
      let mut row = vec![0.0; k];
      for column in 0..k {
        let correction = (0..prior_x.len())
          .map(|period| lower[prior_x.len()][period] * prior_x[period][column])
          .sum::<f64>();
        row[column] =
          (x[index][column] / scales[column] - correction) / lower[prior_x.len()][prior_x.len()];
      }
      let correction = (0..prior_y.len())
        .map(|period| lower[prior_y.len()][period] * prior_y[period])
        .sum::<f64>();
      let response = (y[index] - correction) / lower[prior_y.len()][prior_y.len()];
      prior_x.push(row);
      prior_y.push(response);
    }
    whitened_x.extend(prior_x);
    whitened_y.extend(prior_y);
  }
  if whitened_x
    .iter()
    .flatten()
    .chain(&whitened_y)
    .any(|value| !value.is_finite())
  {
    return Err(failed("nonfinite whitened design or response"));
  }
  let qr = qr_decompose_with_response(&whitened_x, &whitened_y)?;
  let beta = solve_upper_triangular(&qr.r, &qr.qty)?
    .iter()
    .zip(scales)
    .map(|(value, scale)| value / scale)
    .collect::<Vec<_>>();
  let normalized = xtx_inverse_from_r(&qr.r)?;
  let bread = (0..k)
    .map(|row| {
      (0..k)
        .map(|column| normalized[row][column] / scales[row] / scales[column])
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  if beta
    .iter()
    .chain(bread.iter().flatten())
    .any(|value| !value.is_finite())
  {
    return Err(failed("nonfinite coefficients or GLS bread"));
  }
  Ok((beta, bread))
}

fn cluster_meat(
  x: &[Vec<f64>],
  residual: &[f64],
  groups: &[&[usize]],
  weights: &WorkingWeights,
) -> Result<Vec<Vec<f64>>, StatsError> {
  let lower = cholesky(&weights.matrix)?;
  let k = x[0].len();
  let mut meat = vec![vec![0.0; k]; k];
  for group in groups {
    let errors = weights
      .periods
      .iter()
      .map(|&period| residual[group[period]])
      .collect::<Vec<_>>();
    let whitened = solve_lower(&lower, &errors);
    let correlated = solve_upper_from_lower(&lower, &whitened);
    let score = (0..k)
      .map(|column| {
        weights
          .periods
          .iter()
          .zip(&correlated)
          .map(|(&period, value)| x[group[period]][column] * value)
          .sum::<f64>()
      })
      .collect::<Vec<_>>();
    for row in 0..k {
      for column in 0..k {
        meat[row][column] += score[row] * score[column];
      }
    }
  }
  if meat.iter().flatten().any(|value| !value.is_finite()) {
    return Err(failed("nonfinite panel-cluster score meat"));
  }
  Ok(meat)
}

/// Fit an unweighted, complete balanced Gaussian identity GEE.
/// `period_indices` aligns with the prepared problem; each value indexes the
/// ascending `time_values` vector and every group must contain each period once.
pub fn fit_unstructured_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
  options: &UnstructuredGaussianGeeOptions,
) -> Result<UnstructuredGaussianGeeResult, StatsError> {
  fit_timed_gaussian_gee(
    problem,
    entity_variable,
    time_variable,
    time_values,
    period_indices,
    options.max_iterations,
    WorkingCorrelation::Unstructured,
  )
}

/// Fit a pooled-denominator unstructured sensitivity model. All rows
/// determine the moments. Only periods with positive diagonal pivots weight
/// the estimating equation. Inspect pooled_pivot before interpreting results.
pub fn fit_pooled_pivot_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
  options: &UnstructuredGaussianGeeOptions,
) -> Result<UnstructuredGaussianGeeResult, StatsError> {
  fit_timed_gaussian_gee(
    problem,
    entity_variable,
    time_variable,
    time_values,
    period_indices,
    options.max_iterations,
    WorkingCorrelation::PooledPivot,
  )
}

/// Fit complete, balanced Gaussian AR(1) GEE on consecutive integer periods.
/// The time and design indices follow the same contract as unstructured GEE.
pub fn fit_ar1_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
) -> Result<Ar1GaussianGeeResult, StatsError> {
  let fit = fit_timed_gaussian_gee(
    problem,
    entity_variable,
    time_variable,
    time_values,
    period_indices,
    100,
    WorkingCorrelation::Ar1,
  )?;
  let rho = fit.correlation_matrix[0][1];
  let adjacent_pair_count = fit.observation_count - fit.group_count;
  Ok(Ar1GaussianGeeResult {
    rho,
    adjacent_pair_count,
    fit,
  })
}

struct TimedGeeDesign<'a> {
  x: Vec<Vec<f64>>,
  groups: BTreeMap<&'a str, Vec<usize>>,
  sample: &'a EstimationSample,
}

impl TimedGeeDesign<'_> {
  /// Align the resampling index with first appearance, independent of map order.
  fn first_seen_labels(&self) -> Vec<String> {
    let mut seen = BTreeSet::new();
    self
      .sample
      .cluster_groups
      .as_ref()
      .expect("timed design requires cluster keys")
      .iter()
      .filter(|key| seen.insert(key.as_str()))
      .cloned()
      .collect()
  }
}

fn timed_gee_design<'a>(
  problem: &'a EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
  structure: WorkingCorrelation,
) -> Result<TimedGeeDesign<'a>, StatsError> {
  problem.validate()?;
  let n = problem.response.len();
  let slopes = problem.predictor_names.len();
  let k = slopes + 1;
  if !problem.include_intercept
    || problem.weights.is_some()
    || entity_variable.trim().is_empty()
    || time_variable.trim().is_empty()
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
      "requires intercept, unique K1..32 slopes, entity/time names and no weights",
    ));
  }
  let period_count = time_values.len();
  if !(2..=MAX_PERIODS).contains(&period_count)
    || time_values.iter().any(|value| !value.is_finite())
    || time_values.windows(2).any(|pair| pair[0] >= pair[1])
    || period_indices.len() != n
    || period_indices.iter().any(|period| *period >= period_count)
  {
    return Err(invalid(
      "requires 2..10 finite ascending shared time values",
    ));
  }
  let ar1 = structure == WorkingCorrelation::Ar1;
  if ar1
    && (time_values
      .iter()
      .any(|value| value.fract() != 0.0 || value.abs() > 9_007_199_254_740_991.0)
      || time_values.windows(2).any(|pair| pair[1] - pair[0] != 1.0))
  {
    return Err(invalid(
      "AR(1) requires consecutive exact integer time values",
    ));
  }
  let sample = problem
    .sample
    .as_ref()
    .ok_or_else(|| invalid("requires sample-aligned entity keys"))?;
  let keys = sample
    .cluster_groups
    .as_ref()
    .ok_or_else(|| invalid("requires sample-aligned entity keys"))?;
  if sample.weights.is_some()
    || keys.len() != n
    || (structure != WorkingCorrelation::Unstructured && sample.dropped_observations != 0)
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
      "invalid sample mapping, weights, entity alignment or resource bound",
    ));
  }
  let mut groups = BTreeMap::<&str, Vec<usize>>::new();
  for (index, key) in keys.iter().enumerate() {
    groups.entry(key).or_default().push(index);
  }
  for group in groups.values_mut() {
    group.sort_by_key(|&index| period_indices[index]);
    if group.len() != period_count
      || group
        .iter()
        .enumerate()
        .any(|(period, &index)| period_indices[index] != period)
    {
      return Err(invalid(
        "requires every entity to have each shared time value exactly once",
      ));
    }
  }
  let group_count = groups.len();
  if group_count > 10000 || group_count <= k {
    return Err(invalid(
      "requires at most10000 entities and G>parameter count",
    ));
  }
  let x = problem
    .design_matrix
    .iter()
    .map(|row| {
      std::iter::once(1.0)
        .chain(row.iter().copied())
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  Ok(TimedGeeDesign { x, groups, sample })
}

struct TimedGeePoint {
  beta: Vec<f64>,
  bread: Vec<Vec<f64>>,
  weights: WorkingWeights,
  relative_changes: Vec<f64>,
  residual: Vec<f64>,
  phi: f64,
  iterations: usize,
  max_abs_scaled_score: f64,
}

fn timed_gee_point(
  x: &[Vec<f64>],
  y: &[f64],
  groups: &[&[usize]],
  period_count: usize,
  max_iterations: usize,
  structure: WorkingCorrelation,
) -> Result<TimedGeePoint, StatsError> {
  let n = groups.len() * period_count;
  let k = x[0].len();
  let ar1 = structure == WorkingCorrelation::Ar1;
  let scales = (0..k)
    .map(|column| {
      groups
        .iter()
        .flat_map(|group| group.iter())
        .map(|&index| x[index][column].abs())
        .fold(0.0_f64, f64::max)
    })
    .collect::<Vec<_>>();
  if scales
    .iter()
    .any(|value| !value.is_finite() || *value == 0.0)
  {
    return Err(invalid("zero or nonfinite design column"));
  }

  let mut correlation = vec![vec![0.0; period_count]; period_count];
  for (period, row) in correlation.iter_mut().enumerate() {
    row[period] = 1.0;
  }
  let mut weights = WorkingWeights::full(correlation);
  let (mut beta, _) = gls_solve(x, y, groups, &weights, &scales)?;
  let mut relative_changes = Vec::new();
  let pooled = structure == WorkingCorrelation::PooledPivot;
  let (coefficient_tolerance, score_tolerance) = match structure {
    WorkingCorrelation::Unstructured | WorkingCorrelation::PooledPivot => {
      (COEFFICIENT_TOLERANCE, SCORE_TOLERANCE)
    }
    WorkingCorrelation::Ar1 => (1e-12, 1e-10),
  };
  let mut iterations = 0;
  let mut converged = false;
  while iterations < max_iterations {
    let residual = residuals(x, y, &beta);
    weights = structure.estimate(&residual, groups, period_count)?;
    let (next, _) = gls_solve(x, y, groups, &weights, &scales)?;
    let change = if pooled {
      let change = max_scaled_difference(&beta, &next);
      relative_changes.push(change);
      change
    } else {
      max_scaled_difference(&next, &beta)
    };
    beta = next;
    iterations += 1;
    if change <= coefficient_tolerance {
      converged = true;
      break;
    }
  }
  if !converged {
    return Err(failed(
      "GLS iteration did not converge before iteration limit",
    ));
  }

  let residual = residuals(x, y, &beta);
  let residual_ss = if ar1 || pooled {
    grouped_rss(&residual, groups)
  } else {
    residual.iter().map(|value| value * value).sum::<f64>()
  };
  let response_scale = groups
    .iter()
    .flat_map(|group| group.iter())
    .map(|&index| y[index].abs())
    .fold(0.0_f64, f64::max);
  let scale_divisor = if ar1 || pooled { n } else { n - k };
  let phi = residual_ss / scale_divisor as f64;
  if !residual_ss.is_finite()
    || residual_ss.sqrt() <= 128.0 * f64::EPSILON * response_scale
    || !phi.is_finite()
    || phi <= 0.0
  {
    return Err(failed("nonfinite or numerically zero Gaussian scale"));
  }
  let final_weights = structure.estimate(&residual, groups, period_count)?;
  if final_weights.periods != weights.periods {
    return Err(failed(
      "pooled correlation score periods changed at convergence",
    ));
  }
  let (step, bread) = gls_solve(
    x,
    if ar1 || pooled { &residual } else { y },
    groups,
    &final_weights,
    &scales,
  )?;
  let max_abs_scaled_score = if ar1 || pooled {
    // Solving on residuals gives the inverse-bread score without subtracting two fits.
    step
      .iter()
      .zip(&beta)
      .map(|(step, coefficient)| step.abs() / (1.0 + coefficient.abs()))
      .fold(0.0, f64::max)
  } else {
    max_scaled_difference(&step, &beta)
  };
  if !max_abs_scaled_score.is_finite() || max_abs_scaled_score > score_tolerance {
    return Err(failed(
      "final inverse-bread-scaled score failed convergence guard",
    ));
  }
  Ok(TimedGeePoint {
    beta,
    bread,
    weights: final_weights,
    relative_changes,
    residual,
    phi,
    iterations,
    max_abs_scaled_score,
  })
}

fn fit_timed_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
  max_iterations: usize,
  structure: WorkingCorrelation,
) -> Result<TimedGaussianGeeResult, StatsError> {
  if !(1..=100).contains(&max_iterations) {
    return Err(invalid("requires an iteration bound from 1 to 100"));
  }
  let design = timed_gee_design(
    problem,
    entity_variable,
    time_variable,
    time_values,
    period_indices,
    structure,
  )?;
  let x = &design.x;
  let groups = design
    .groups
    .values()
    .map(Vec::as_slice)
    .collect::<Vec<_>>();
  let period_count = time_values.len();
  let TimedGeePoint {
    beta,
    bread,
    mut weights,
    relative_changes,
    residual,
    phi,
    iterations,
    max_abs_scaled_score,
  } = timed_gee_point(
    x,
    &problem.response,
    &groups,
    period_count,
    max_iterations,
    structure,
  )?;
  let working_covariance = crate::matrix::scale(&bread, phi);
  let meat = cluster_meat(x, &residual, &groups, &weights)?;
  let sandwich_covariance = crate::matrix::sandwich(&bread, &meat)?;
  if structure != WorkingCorrelation::Unstructured
    && (0..beta.len())
      .any(|i| sandwich_covariance[i][i] <= 128.0 * f64::EPSILON * working_covariance[i][i])
  {
    return Err(failed(if structure == WorkingCorrelation::Ar1 {
      "AR(1) panel sandwich variance is numerically zero"
    } else {
      "pooled pivot panel sandwich variance is numerically zero"
    }));
  }
  let names = problem.parameter_names();
  let working = crate::gaussian_gee::inference(&names, &beta, working_covariance)?;
  let sandwich = crate::gaussian_gee::inference(&names, &beta, sandwich_covariance)?;
  let fitted_means = x
    .iter()
    .map(|row| row.iter().zip(&beta).map(|(x, b)| x * b).sum::<f64>())
    .collect::<Vec<_>>();
  if fitted_means.iter().any(|value| !value.is_finite()) {
    return Err(failed("nonfinite fitted means"));
  }
  Ok(TimedGaussianGeeResult {
    postestimation_covariance: None,
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    entity_variable: entity_variable.to_owned(),
    time_variable: time_variable.to_owned(),
    time_values: time_values.to_vec(),
    observation_count: problem.observation_count(),
    group_count: groups.len(),
    period_count,
    phi,
    pooled_pivot: pooled_pivot::diagnostics(
      &mut weights,
      time_values,
      groups.len(),
      relative_changes,
    ),
    correlation_matrix: weights.matrix,
    working,
    sandwich,
    iterations,
    max_abs_scaled_score,
    fitted_means,
    sample: design.sample.clone(),
  })
}

/// Draw the original number of groups with replacement and refit the slope,
/// intercept, Pearson scale and AR(1) correlation on each sampled panel.
/// Copies have distinct positions even when they borrow the same source rows.
/// Analytic covariance is outside the point-refit contract.
pub fn bootstrap_ar1_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
  replications: usize,
  seed: u64,
) -> Result<Ar1GaussianGeeBootstrapResult, StatsError> {
  if !(2..=500).contains(&replications) {
    return Err(invalid("AR(1) bootstrap requires 2 to 500 replications"));
  }
  let n = problem.observation_count();
  let k = problem.parameter_count();
  if n
    .saturating_mul(k)
    .saturating_mul(k)
    .saturating_mul(replications)
    > 50_000_000
  {
    return Err(invalid(
      "AR(1) bootstrap requires rows*K^2*replications<=50000000",
    ));
  }
  let structure = WorkingCorrelation::Ar1;
  let design = timed_gee_design(
    problem,
    entity_variable,
    time_variable,
    time_values,
    period_indices,
    structure,
  )?;
  let labels = design.first_seen_labels();
  let by_label = labels
    .iter()
    .map(|label| design.groups[label.as_str()].as_slice())
    .collect::<Vec<_>>();
  let original_groups = design
    .groups
    .values()
    .map(Vec::as_slice)
    .collect::<Vec<_>>();
  let fit = |groups: &[&[usize]]| {
    timed_gee_point(
      &design.x,
      &problem.response,
      groups,
      time_values.len(),
      100,
      structure,
    )
  };
  let original = fit(&original_groups).map_err(|e| {
    StatsError::EstimationFailed(format!("AR(1) bootstrap original fit failed: {e}"))
  })?;
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut replicate_cluster_indices = Vec::with_capacity(replications);
  let mut replicate_coefficients = Vec::with_capacity(replications);
  let mut replicate_rhos = Vec::with_capacity(replications);
  let mut replicate_phis = Vec::with_capacity(replications);
  let mut by_parameter = vec![Vec::with_capacity(replications); k];
  for replicate in 1..=replications {
    let draws = (0..labels.len())
      .map(|_| draw_index(&mut rng, labels.len()))
      .collect::<Vec<_>>();
    let groups = draws
      .iter()
      .map(|&index| by_label[index])
      .collect::<Vec<_>>();
    let result = fit(&groups).map_err(|e| {
      StatsError::EstimationFailed(format!("AR(1) bootstrap replicate {replicate} failed: {e}"))
    })?;
    for (parameter, &value) in by_parameter.iter_mut().zip(&result.beta) {
      parameter.push(value);
    }
    replicate_cluster_indices.push(draws);
    replicate_coefficients.push(result.beta);
    replicate_rhos.push(result.weights.matrix[0][1]);
    replicate_phis.push(result.phi);
  }
  let names = problem.parameter_names();
  let (coefficients, covariance_matrix) = summarize_pairs(&names, &original.beta, by_parameter)?;
  Ok(Ar1GaussianGeeBootstrapResult {
    outcome: problem.outcome.clone(),
    predictors: problem.predictor_names.clone(),
    entity_variable: entity_variable.to_owned(),
    time_variable: time_variable.to_owned(),
    time_values: time_values.to_vec(),
    observation_count: n,
    replications,
    seed,
    rng: BOOTSTRAP_RNG.to_owned(),
    confidence_level: 0.95,
    interval_method: "type7_percentile_95".into(),
    cluster_sizes: vec![time_values.len(); labels.len()],
    cluster_labels: labels,
    replicate_cluster_indices,
    replicate_coefficients,
    original_rho: original.weights.matrix[0][1],
    original_phi: original.phi,
    replicate_rhos,
    replicate_phis,
    coefficients,
    covariance_parameter_names: names,
    covariance_matrix,
    sample: design.sample.clone(),
  })
}
