//! Independent Gaussian GEE with log mean, sharing only the guarded mean
//! optimization with ordinary NLS. No Student-t or joint ML fit is constructed.
use super::*;
use crate::EstimationProblem;
use crate::gaussian_gee::{
  GaussianGeeCorrelation, GaussianGeeResult, GaussianLogGeeResult, inference as normal_inference,
};

fn index(first: usize, end: usize) -> NlsExpression {
  use NlsExpression::*;
  // Balance additions so that wide designs stay within the expression depth cap.
  if first + 1 < end {
    let mid = first + (end - first) / 2;
    Add(Box::new(index(first, mid)), Box::new(index(mid, end)))
  } else if first == 0 {
    Parameter(0)
  } else {
    Multiply(Box::new(Parameter(first)), Box::new(Predictor(first - 1)))
  }
}

pub(crate) fn log_gee_solution(
  problem: &EstimationProblem,
  entity: &str,
  groups: &[Vec<usize>],
  sample: &EstimationSample,
) -> Result<GaussianLogGeeResult, StatsError> {
  let y = &problem.response;
  let n = y.len();
  let k = problem.predictor_names.len() + 1;
  let g = groups.len();
  // Internal placeholders are independent of data labels. Return the original
  // names in both inference blocks, including the designated intercept name.
  let model = NlsModel {
    outcome: "y".into(),
    parameter_names: (0..k).map(|i| format!("b{i}")).collect(),
    predictor_names: (1..k).map(|i| format!("x{i}")).collect(),
    expression: NlsExpression::Exp(Box::new(index(0, k))),
  };
  let mut start = vec![0.0; k];
  let largest = y.iter().copied().fold(0.0_f64, f64::max);
  if largest <= 0.0 {
    return Err(invalid("Gaussian log link requires some positive response"));
  }
  // A positive constant mean works for counts and for signed Gaussian data.
  // Compute its logarithm without summing large raw outcomes.
  start[0] = largest.ln() + (sum(y.iter().map(|v| v.max(0.0) / largest)) / n as f64).ln();
  let (solution, response_scale) = optimize(
    &model,
    y,
    &problem.design_matrix,
    &start,
    Method::LeastSquares,
  )?;
  let Information::GaussNewtonInverse(bread) = solution.information else {
    unreachable!("least squares returns the scaled Gauss-Newton inverse")
  };
  let e = solution.evaluation;
  let scaled_phi = e.rss / n as f64;
  let phi = finite_product(finite_product(scaled_phi, response_scale)?, response_scale)?;
  if scaled_phi.sqrt() <= 128.0 * f64::EPSILON || phi <= 0.0 {
    return Err(failed(
      "Gaussian log-link residual scale is numerically zero",
    ));
  }
  let means = e.jets.iter().map(|v| v.mean).collect::<Vec<_>>();
  if means.iter().any(|v| !v.is_finite() || *v <= 0.0) {
    return Err(failed("nonpositive or nonfinite Gaussian log-link mean"));
  }
  // For Z = J / response_scale / column_scale, collect the score of each
  // independent group before taking outer products. The absolute-score bound
  // detects numerical cancellation within a group or when applying the bread.
  let mut influences = Vec::with_capacity(g);
  let mut bound = vec![0.0; k];
  for group in groups {
    let mut score = vec![0.0; k];
    let mut absolute = vec![0.0; k];
    for j in 0..k {
      let terms = group.iter().map(|&i| e.z[i][j] * e.residuals[i]);
      score[j] = sum(terms.clone());
      absolute[j] = sum(terms.map(f64::abs));
    }
    let mut influence = vec![0.0; k];
    for i in 0..k {
      let effect = sum((0..k).map(|j| bread[i][j] * score[j]));
      let limit = sum((0..k).map(|j| bread[i][j].abs() * absolute[j]));
      influence[i] = finite_ratio(effect, e.column_scale[i])?;
      bound[i] += (limit / e.column_scale[i]).powi(2);
    }
    influences.push(influence);
  }
  let correction = g as f64 / (g - 1) as f64;
  let mut working = vec![vec![0.0; k]; k];
  let mut sandwich = vec![vec![0.0; k]; k];
  for i in 0..k {
    for j in 0..=i {
      let value = finite_product(scaled_phi, bread[i][j])?;
      let value = finite_ratio(finite_ratio(value, e.column_scale[i])?, e.column_scale[j])?;
      let cross = sum(influences.iter().map(|u| u[i] * u[j]));
      if i == j && (!bound[i].is_finite() || cross <= (128.0 * f64::EPSILON).powi(2) * bound[i]) {
        return Err(failed("indeterminate Gaussian log-link group variance"));
      }
      working[i][j] = value;
      working[j][i] = value;
      sandwich[i][j] = finite_product(correction, cross)?;
      sandwich[j][i] = sandwich[i][j];
    }
  }
  let names = problem.parameter_names();
  Ok(GaussianLogGeeResult {
    start_values: start,
    sandwich_correction: correction,
    evaluation_work: solution.work,
    relative_full_gauss_newton_step: solution.step,
    fit: GaussianGeeResult {
      postestimation_covariance: None,
      correlation: GaussianGeeCorrelation::Independent,
      outcome: problem.outcome.clone(),
      predictor_names: problem.predictor_names.clone(),
      entity_variable: entity.into(),
      observation_count: n,
      group_count: g,
      minimum_group_size: groups.iter().map(Vec::len).min().unwrap(),
      maximum_group_size: groups.iter().map(Vec::len).max().unwrap(),
      singleton_group_count: groups.iter().filter(|rows| rows.len() == 1).count(),
      ordered_pair_count: 0,
      phi,
      rho: 0.0,
      working: normal_inference(&names, &solution.theta, working)?,
      sandwich: normal_inference(&names, &solution.theta, sandwich)?,
      iterations: solution.iterations,
      max_abs_scaled_score: solution.score,
      fitted_means: means,
      sample: sample.clone(),
    },
  })
}
