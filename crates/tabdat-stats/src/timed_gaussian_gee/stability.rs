//! Whole-person selection diagnostic for pooled-pivot Gaussian GEE.
//! Failed attempts keep their place in the stream. Point estimates from a
//! changing subset of score periods do not define a bootstrap SE or interval.

use super::*;

/// Original or successful resample. Periods refer to the ascending time grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PooledPivotPoint {
  pub coefficients: Vec<f64>,
  pub phi: f64,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub score_time_values: Vec<f64>,
  pub score_observation_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PooledPivotAttempt {
  Converged { point: PooledPivotPoint },
  Failed { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PooledPivotStabilityResult {
  pub outcome: String,
  pub entity_variable: String,
  pub time_variable: String,
  pub parameter_names: Vec<String>,
  pub time_values: Vec<f64>,
  pub observation_count: usize,
  pub cluster_labels: Vec<String>,
  pub seed: u64,
  pub rng: String,
  pub original: PooledPivotPoint,
  pub replications: usize,
  pub successful: usize,
  pub failed: usize,
  pub same_score_periods: usize,
  /// Counts among successful refits only, in time_values order.
  pub period_selection_counts: Vec<usize>,
  pub replicate_cluster_indices: Vec<Vec<usize>>,
  pub attempts: Vec<PooledPivotAttempt>,
  pub sample: EstimationSample,
}

/// Refit each draw with its own pooled moment matrix and score-period selection.
/// All attempts are diagnostic, including when every draw happens to converge.
pub fn diagnose_pooled_pivot_gee(
  problem: &EstimationProblem,
  entity_variable: &str,
  time_variable: &str,
  time_values: &[f64],
  period_indices: &[usize],
  replications: usize,
  seed: u64,
) -> Result<PooledPivotStabilityResult, StatsError> {
  let n = problem.observation_count();
  let k = problem.parameter_count();
  if !(2..=500).contains(&replications)
    || n
      .saturating_mul(k)
      .saturating_mul(k)
      .saturating_mul(replications)
      > 50_000_000
  {
    return Err(invalid(
      "pooled-pivot diagnostic requires 2 to 500 draws and rows*K^2*replications<=50000000",
    ));
  }
  let structure = WorkingCorrelation::PooledPivot;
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
  let summarize = |fit: TimedGeePoint| PooledPivotPoint {
    coefficients: fit.beta,
    phi: fit.phi,
    iterations: fit.iterations,
    max_abs_scaled_score: fit.max_abs_scaled_score,
    score_time_values: fit
      .weights
      .periods
      .iter()
      .map(|&j| time_values[j])
      .collect(),
    score_observation_count: labels.len() * fit.weights.periods.len(),
  };
  let original = summarize(
    fit(&original_groups).map_err(|e| failed(&format!("pooled-pivot original fit failed: {e}")))?,
  );
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut replicate_cluster_indices = Vec::with_capacity(replications);
  let mut attempts = Vec::with_capacity(replications);
  let mut period_selection_counts = vec![0; time_values.len()];
  let mut same_score_periods = 0;
  let mut successful = 0;
  for _ in 0..replications {
    let draws = (0..labels.len())
      .map(|_| draw_index(&mut rng, labels.len()))
      .collect::<Vec<_>>();
    // Repeated selections are separate blocks, each with the full grid.
    let groups = draws.iter().map(|&i| by_label[i]).collect::<Vec<_>>();
    let attempt = match fit(&groups) {
      Ok(fit) => {
        for &j in &fit.weights.periods {
          period_selection_counts[j] += 1;
        }
        let point = summarize(fit);
        successful += 1;
        same_score_periods += usize::from(point.score_time_values == original.score_time_values);
        PooledPivotAttempt::Converged { point }
      }
      Err(e) => PooledPivotAttempt::Failed {
        reason: e.to_string(),
      },
    };
    attempts.push(attempt);
    replicate_cluster_indices.push(draws);
  }
  Ok(PooledPivotStabilityResult {
    outcome: problem.outcome.clone(),
    entity_variable: entity_variable.into(),
    time_variable: time_variable.into(),
    parameter_names: problem.parameter_names(),
    time_values: time_values.to_vec(),
    observation_count: n,
    cluster_labels: labels,
    seed,
    rng: BOOTSTRAP_RNG.into(),
    original,
    replications,
    successful,
    failed: replications - successful,
    same_score_periods,
    period_selection_counts,
    replicate_cluster_indices,
    attempts,
    sample: design.sample.clone(),
  })
}
