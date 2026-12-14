//! One-slope lower-censored LAD by repeated median regression with
//! permanent trimming. The local fit and its objective audit are distinct.
#![forbid(unsafe_code)]

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use serde::{Deserialize, Serialize};

use crate::{
  EstimationProblem, EstimationSample, StatsError,
  bootstrap::{draw_index, percentile, summarize_pairs},
  matrix::add_compensated,
  normal_cdf, normal_quantile,
  quantile::{quantile_design, quantile_point_coefficients},
  student_t_quantile,
};

const MAX_ROWS: usize = 500;
const MAX_PASSES: usize = 50;
const MAX_LAD_ROWS: usize = 500_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CladLine {
  pub intercept: f64,
  pub slope: f64,
  pub absolute_loss: f64,
  pub above_limit_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CladPass {
  pub observation_count: usize,
  pub boundary_count: usize,
  pub trimmed_count: usize,
  pub intercept: f64,
  pub slope: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CladCoefficient {
  pub name: String,
  pub estimate: f64,
  pub bootstrap_mean: f64,
  pub bias: f64,
  pub standard_error: f64,
  pub symmetric_interval: [f64; 2],
  pub percentile_interval: [f64; 2],
  pub below_count: usize,
  pub tie_count: usize,
  pub bias_correction: Option<f64>,
  pub adjusted_probabilities: Option<[f64; 2]>,
  pub bias_corrected_interval: Option<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CladDraw {
  pub indices: Vec<usize>,
  pub coefficients: [f64; 2],
  pub final_observation_count: usize,
  /// Trimmed rows whose final index is strictly above the limit.
  pub removed_above_limit: usize,
  pub passes: usize,
  pub above_limit_count: usize,
  pub absolute_loss: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CladResult {
  pub outcome: String,
  pub predictor: String,
  pub lower_limit: f64,
  pub drop_boundary: bool,
  pub observation_count: usize,
  pub censored_count: usize,
  pub sample: Option<EstimationSample>,
  pub final_observation_count: usize,
  /// Trimmed rows whose final index is strictly above the limit.
  pub removed_above_limit: usize,
  pub final_indices: Vec<usize>,
  pub passes: Vec<CladPass>,
  pub final_pseudo_r_squared: Option<f64>,
  pub fitted: CladLine,
  pub better_pair_line: Option<CladLine>,
  pub coefficients: Vec<CladCoefficient>,
  pub covariance_parameter_names: Vec<String>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub seed: u64,
  pub replications: usize,
  pub symmetric_df: usize,
  pub draws: Vec<CladDraw>,
}

fn invalid(message: impl Into<String>) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

fn sum(v: impl Iterator<Item = f64>) -> f64 {
  let (mut s, mut c) = (0.0, 0.0);
  for value in v {
    add_compensated(&mut s, &mut c, value);
  }
  s
}

fn sign_at_limit(beta: [f64; 2], x: f64, ll: f64) -> (f64, bool) {
  let [a, b] = beta;
  let fitted = b.mul_add(x, a);
  let scale = a.abs().max((b * x).abs()).max(ll.abs());
  let boundary = (fitted - ll).abs() <= 128.0 * f64::EPSILON * scale;
  (fitted, boundary)
}

fn evaluate(x: &[Vec<f64>], y: &[f64], beta: [f64; 2], ll: f64) -> Option<CladLine> {
  let mut above = 0;
  let mut loss = 0.0;
  let mut correction = 0.0;
  for (row, &outcome) in x.iter().zip(y) {
    let (v, boundary) = sign_at_limit(beta, row[1], ll);
    if !v.is_finite() {
      return None;
    }
    above += usize::from(v > ll && !boundary);
    add_compensated(&mut loss, &mut correction, (outcome - v.max(ll)).abs());
  }
  loss.is_finite().then_some(CladLine {
    intercept: beta[0],
    slope: beta[1],
    absolute_loss: loss,
    above_limit_count: above,
  })
}

// A concrete counterexample to a global optimum, when one is found.
// Compare on the full sample, never on different trimmed samples.
fn pair_witness(x: &[Vec<f64>], y: &[f64], ll: f64, local: &CladLine) -> Option<CladLine> {
  let mut best = None;
  let mut threshold = local.absolute_loss * (1.0 - 1e-10);
  for i in 0..y.len() {
    for j in 0..i {
      let dx = x[i][1] - x[j][1];
      if dx == 0.0 || !dx.is_finite() {
        continue;
      }
      let b = (y[i] - y[j]) / dx;
      let a = (-b).mul_add(x[i][1], y[i]);
      if !a.is_finite() || !b.is_finite() {
        continue;
      }
      if let Some(candidate) = evaluate(x, y, [a, b], ll)
        && candidate.absolute_loss < threshold
      {
        threshold = candidate.absolute_loss;
        best = Some(candidate);
      }
    }
  }
  best
}

struct LocalFit {
  line: CladLine,
  passes: Vec<CladPass>,
  indices: Vec<usize>,
  pseudo: Option<f64>,
  removed_above_limit: usize,
}

fn trim(
  x: &[Vec<f64>],
  y: &[f64],
  ll: f64,
  drop_boundary: bool,
  budget: &mut usize,
) -> Result<LocalFit, StatsError> {
  let mut indices: Vec<_> = (0..y.len()).collect();
  let mut passes = vec![];
  for pass in 1..=MAX_PASSES {
    if indices.len() <= 2 {
      return Err(invalid("trimming left fewer than three observations"));
    }
    *budget = budget
      .checked_sub(indices.len())
      .ok_or_else(|| invalid("exceeded 500000 cumulative median-regression rows"))?;
    let design: Vec<_> = indices.iter().map(|&i| x[i].clone()).collect();
    let mut response: Vec<_> = indices.iter().map(|&i| y[i]).collect();
    let b = quantile_point_coefficients(&design, &response, 0.5, true)
      .map_err(|e| invalid(format!("median regression pass {pass}: {e}")))?;
    let beta = [b[0], b[1]];
    let mut keep = Vec::with_capacity(indices.len());
    let mut boundary_count = 0;
    for &i in &indices {
      let (value, boundary) = sign_at_limit(beta, x[i][1], ll);
      if !value.is_finite() {
        return Err(invalid("nonfinite fitted median"));
      }
      boundary_count += usize::from(boundary);
      let retained = if boundary { !drop_boundary } else { value > ll };
      if retained {
        keep.push(i);
      }
    }
    passes.push(CladPass {
      observation_count: indices.len(),
      boundary_count,
      trimmed_count: indices.len() - keep.len(),
      intercept: b[0],
      slope: b[1],
    });
    if keep.len() == indices.len() {
      let line = evaluate(x, y, beta, ll).ok_or_else(|| invalid("censored loss overflow"))?;
      let residual = sum(
        indices
          .iter()
          .map(|&i| (y[i] - b[1].mul_add(x[i][1], b[0])).abs()),
      );
      response.sort_by(f64::total_cmp);
      let median = percentile(&response, 0.5);
      let null = sum(response.iter().map(|&v| (v - median).abs()));
      if !residual.is_finite() || !null.is_finite() {
        return Err(invalid("final LAD loss overflow"));
      }
      let pseudo = (null > 0.0)
        .then(|| 1.0 - residual / null)
        .filter(|v| v.is_finite());
      // At convergence every final row either has a positive relative
      // index or is a retained tie. Trimming is permanent, so an earlier
      // deletion can now have a positive index on the original sample.
      let removed_above_limit = line
        .above_limit_count
        .checked_sub(indices.len() - boundary_count)
        .ok_or_else(|| invalid("inconsistent trimming counts"))?;
      return Ok(LocalFit {
        removed_above_limit,
        line,
        passes,
        indices,
        pseudo,
      });
    }
    indices = keep;
  }
  Err(invalid("trimming failed to stabilize within 50 passes"))
}

fn intervals(
  c: crate::BootstrapCoefficient,
  mut values: Vec<f64>,
  critical: f64,
) -> Result<CladCoefficient, StatsError> {
  let width = c.standard_error * critical;
  let symmetric_interval = [c.estimate - width, c.estimate + width];
  if symmetric_interval.iter().any(|v| !v.is_finite()) {
    return Err(invalid("symmetric interval overflow"));
  }
  // Numerical duplicates of the same LAD vertex can differ by several
  // ulps after sample centering and QR. Keep ties out of the strict count.
  let tolerance = 256.0 * f64::EPSILON * c.estimate.abs().max(c.standard_error);
  let below_count = values
    .iter()
    .filter(|&&v| v < c.estimate - tolerance)
    .count();
  let tie_count = values
    .iter()
    .filter(|&&v| (v - c.estimate).abs() <= tolerance)
    .count();
  let p = below_count as f64 / values.len() as f64;
  let bias_correction = (p > 0.0 && p < 1.0).then(|| normal_quantile(p));
  let adjusted_probabilities =
    bias_correction.map(|z| [0.025, 0.975].map(|q| normal_cdf(2.0 * z + normal_quantile(q))));
  if adjusted_probabilities.is_some_and(|pair| pair.iter().any(|p| !(0.0..=1.0).contains(p))) {
    return Err(invalid("nonfinite adjusted probability"));
  }
  values.sort_by(f64::total_cmp);
  let endpoints =
    |probs: [f64; 2]| probs.map(|q| crate::bootstrap::percentile_type_two(&values, q));
  Ok(CladCoefficient {
    name: c.name,
    estimate: c.estimate,
    bootstrap_mean: c.bootstrap_mean,
    bias: c.bias,
    standard_error: c.standard_error,
    symmetric_interval,
    percentile_interval: endpoints([0.025, 0.975]),
    below_count,
    tie_count,
    bias_correction,
    adjusted_probabilities,
    bias_corrected_interval: adjusted_probabilities.map(endpoints),
  })
}

/// Local lower-censored median regression with IID pairs uncertainty.
/// Every sample restarts at its full size. No failed replicate is replaced.
pub fn fit_clad(
  problem: &EstimationProblem,
  ll: f64,
  seed: u64,
  replications: usize,
  drop_boundary: bool,
) -> Result<CladResult, StatsError> {
  let n = problem.observation_count();
  if !ll.is_finite()
    || !problem.include_intercept
    || problem.predictor_names.len() != 1
    || problem.predictor_names[0] == problem.intercept_name
    || problem.predictor_names[0] == problem.outcome
  {
    return Err(invalid(
      "requires one distinct predictor, an intercept and a finite lower limit",
    ));
  }
  if !(3..=MAX_ROWS).contains(&n) || !(2..=500).contains(&replications) {
    return Err(invalid(
      "requires 3 to 500 complete rows and 2 to 500 replications",
    ));
  }
  let x = quantile_design(problem, 0.5, false)?;
  let y = &problem.response;
  if y.iter().any(|&v| v < ll) {
    return Err(invalid(
      "observed outcome must be at or above the lower limit",
    ));
  }
  let mut budget = MAX_LAD_ROWS;
  let original = trim(&x, y, ll, drop_boundary, &mut budget)?;
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut draws = Vec::with_capacity(replications);
  for r in 1..=replications {
    let indices: Vec<_> = (0..n).map(|_| draw_index(&mut rng, n)).collect();
    let design: Vec<_> = indices.iter().map(|&i| x[i].clone()).collect();
    let response: Vec<_> = indices.iter().map(|&i| y[i]).collect();
    let fit = trim(&design, &response, ll, drop_boundary, &mut budget)
      .map_err(|e| StatsError::EstimationFailed(format!("bootstrap replicate {r}: {e}")))?;
    draws.push(CladDraw {
      indices,
      coefficients: [fit.line.intercept, fit.line.slope],
      final_observation_count: fit.indices.len(),
      removed_above_limit: fit.removed_above_limit,
      passes: fit.passes.len(),
      above_limit_count: fit.line.above_limit_count,
      absolute_loss: fit.line.absolute_loss,
    });
  }
  let names = vec![
    problem.intercept_name.clone(),
    problem.predictor_names[0].clone(),
  ];
  let values: Vec<Vec<_>> = (0..2)
    .map(|j| draws.iter().map(|d| d.coefficients[j]).collect())
    .collect();
  let (summary, covariance_matrix) = summarize_pairs(
    &names,
    &[original.line.intercept, original.line.slope],
    values.clone(),
  )?;
  let df = replications - 1;
  let critical = student_t_quantile(0.975, df as f64);
  let coefficients = summary
    .into_iter()
    .zip(values)
    .map(|(c, v)| intervals(c, v, critical))
    .collect::<Result<_, _>>()?;
  let better_pair_line = pair_witness(&x, y, ll, &original.line);
  Ok(CladResult {
    outcome: problem.outcome.clone(),
    predictor: problem.predictor_names[0].clone(),
    lower_limit: ll,
    drop_boundary,
    observation_count: n,
    censored_count: y.iter().filter(|&&v| v == ll).count(),
    sample: problem.sample.clone(),
    final_observation_count: original.indices.len(),
    removed_above_limit: original.removed_above_limit,
    final_indices: original.indices,
    passes: original.passes,
    final_pseudo_r_squared: original.pseudo,
    fitted: original.line,
    better_pair_line,
    coefficients,
    covariance_parameter_names: names,
    covariance_matrix,
    seed,
    replications,
    symmetric_df: df,
    draws,
  })
}
