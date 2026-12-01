//! Whole-entity pairs bootstrap of exchangeable Gaussian GEE.

use std::collections::HashMap;

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use serde::{Deserialize, Serialize};

use crate::bootstrap::{BOOTSTRAP_RNG, BootstrapCoefficient, draw_index, summarize_pairs};
use crate::gaussian_gee::fit_exchangeable_gaussian_gee_point;
use crate::{EstimationProblem, EstimationSample, StatsError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeableGaussianGeeBootstrapResult {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
  pub observation_count: usize,
  pub replications: usize,
  pub seed: u64,
  pub rng: String,
  pub confidence_level: f64,
  pub interval_method: String,
  pub cluster_labels: Vec<String>,
  pub cluster_sizes: Vec<usize>,
  /// Zero-based first-seen entity indices, in draw order.
  pub replicate_cluster_indices: Vec<Vec<usize>>,
  pub replicate_observation_counts: Vec<usize>,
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
  StatsError::InvalidEstimation(format!("exchangeable Gaussian GEE bootstrap: {message}"))
}

/// Fit the original point and resample G selected entities with replacement.
/// Repeated draws receive distinct group identifiers in their copied design.
/// The coefficient bootstrap does not require analytic covariance per draw.
pub fn bootstrap_exchangeable_gaussian_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  replications: usize,
  seed: u64,
) -> Result<ExchangeableGaussianGeeBootstrapResult, StatsError> {
  if !(2..=500).contains(&replications) {
    return Err(invalid("requires 2 to 500 replications"));
  }
  problem.validate()?;
  let sample = problem
    .sample
    .as_ref()
    .ok_or_else(|| invalid("requires sample-aligned entities"))?;
  let keys = sample
    .cluster_groups
    .as_ref()
    .filter(|keys| keys.len() == problem.observation_count())
    .ok_or_else(|| invalid("requires sample-aligned entities"))?;
  let mut lookup = HashMap::new();
  let mut labels = Vec::new();
  let mut clusters: Vec<Vec<usize>> = Vec::new();
  for (row, key) in keys.iter().enumerate() {
    let index = *lookup.entry(key.as_str()).or_insert_with(|| {
      labels.push(key.clone());
      clusters.push(Vec::new());
      clusters.len() - 1
    });
    clusters[index].push(row);
  }
  let k = problem.parameter_count();
  let g = clusters.len();
  if g <= k || g > 10_000 {
    return Err(invalid(
      "requires at most 10000 entities and G>parameter count",
    ));
  }
  let largest = clusters.iter().map(Vec::len).max().unwrap();
  let maximum_rows = g.saturating_mul(largest);
  if maximum_rows > 40_000 {
    return Err(invalid(
      "G * largest selected entity size must be at most 40000",
    ));
  }
  if maximum_rows
    .saturating_mul(k)
    .saturating_mul(k)
    .saturating_mul(replications)
    > 50_000_000
  {
    return Err(invalid(
      "G * largest selected entity size * K^2 * replications must be at most 50000000",
    ));
  }
  let original =
    fit_exchangeable_gaussian_gee_point(problem, entity_variable).map_err(|error| {
      StatsError::EstimationFailed(format!(
        "exchangeable Gaussian GEE bootstrap original fit failed: {error}"
      ))
    })?;
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut replicate_cluster_indices = Vec::with_capacity(replications);
  let mut replicate_observation_counts = Vec::with_capacity(replications);
  let mut replicate_coefficients = Vec::with_capacity(replications);
  let mut replicate_rhos = Vec::with_capacity(replications);
  let mut replicate_phis = Vec::with_capacity(replications);
  let mut by_parameter = vec![Vec::with_capacity(replications); k];
  for replicate in 1..=replications {
    let draws = (0..g).map(|_| draw_index(&mut rng, g)).collect::<Vec<_>>();
    let n = draws.iter().map(|&index| clusters[index].len()).sum();
    let mut response = Vec::with_capacity(n);
    let mut rows = Vec::with_capacity(n);
    let mut copied_keys = Vec::with_capacity(n);
    for (copy, &index) in draws.iter().enumerate() {
      let key = format!("{copy:05}");
      for &row in &clusters[index] {
        response.push(problem.response[row]);
        rows.push(problem.design_matrix[row].clone());
        copied_keys.push(key.clone());
      }
    }
    let copied_sample = EstimationSample::new((0..n).collect(), n, 0, None, Some(copied_keys))?;
    let copied = EstimationProblem::new(
      &problem.outcome,
      problem.predictor_names.clone(),
      response,
      rows,
    )?
    .with_intercept_name(&problem.intercept_name)
    .with_sample(copied_sample);
    let point = fit_exchangeable_gaussian_gee_point(&copied, entity_variable).map_err(|error| {
      StatsError::EstimationFailed(format!(
        "exchangeable Gaussian GEE bootstrap replicate {replicate} failed: {error}"
      ))
    })?;
    for (values, &coefficient) in by_parameter.iter_mut().zip(&point.beta) {
      values.push(coefficient);
    }
    replicate_cluster_indices.push(draws);
    replicate_observation_counts.push(n);
    replicate_coefficients.push(point.beta);
    replicate_rhos.push(point.rho);
    replicate_phis.push(point.phi);
  }
  let names = problem.parameter_names();
  let (coefficients, covariance_matrix) = summarize_pairs(&names, &original.beta, by_parameter)?;
  Ok(ExchangeableGaussianGeeBootstrapResult {
    outcome: problem.outcome.clone(),
    predictors: problem.predictor_names.clone(),
    entity_variable: entity_variable.into(),
    observation_count: problem.observation_count(),
    replications,
    seed,
    rng: BOOTSTRAP_RNG.into(),
    confidence_level: 0.95,
    interval_method: "type7_percentile_95".into(),
    cluster_labels: labels,
    cluster_sizes: clusters.iter().map(Vec::len).collect(),
    replicate_cluster_indices,
    replicate_observation_counts,
    replicate_coefficients,
    original_rho: original.rho,
    original_phi: original.phi,
    replicate_rhos,
    replicate_phis,
    coefficients,
    covariance_parameter_names: names,
    covariance_matrix,
    sample: sample.clone(),
  })
}
