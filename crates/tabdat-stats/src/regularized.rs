//! Regularized least squares in the supplied units. Intercepts are unpenalized.
use crate::{
  CoefficientEstimate, CovarianceType, EstimationProblem, EstimationSample, LeastSquaresOptions,
  StatsError,
  bayesian_ridge::Spectrum,
  fit_least_squares_with_options,
  panel_means::average,
  penalized::{TrainingDesign, dot, invalid, sum},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const SELECTION_THRESHOLD: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegularizedEstimator {
  Lasso,
  Ridge,
  Elasticnet,
  Postlasso,
}

impl RegularizedEstimator {
  pub fn name(self) -> &'static str {
    match self {
      Self::Lasso => "lasso",
      Self::Ridge => "ridge",
      Self::Elasticnet => "elasticnet",
      Self::Postlasso => "postlasso",
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegularizedResult {
  pub estimator: RegularizedEstimator,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub sample: Option<EstimationSample>,
  pub alpha: f64,
  pub l1_ratio: Option<f64>,
  /// Objective expressed uniformly as RSS/(2n) + l1 |b|_1 + l2 |b|²/2.
  pub l1_penalty: f64,
  pub l2_penalty: f64,
  pub penalized_objective: f64,
  pub penalized_slopes: Vec<f64>,
  pub penalized_intercept: Option<f64>,
  /// The screening threshold applies only to the post-Lasso refit.
  pub selected_predictors: Vec<String>,
  pub selection_threshold: f64,
  pub coefficients: Vec<CoefficientEstimate>,
  pub rss: f64,
  pub r_squared: Option<f64>,
  pub sweeps: Option<usize>,
  pub kkt_error: Option<f64>,
  /// OLS uncertainty treats the selected design as fixed.
  pub covariance: Option<String>,
  pub covariance_matrix: Option<Vec<Vec<f64>>>,
  pub residual_df: Option<usize>,
  pub adjusted_r_squared: Option<f64>,
  pub root_mse: Option<f64>,
}

impl RegularizedResult {
  pub fn prediction_names(&self) -> &[String] {
    if self.estimator == RegularizedEstimator::Postlasso {
      &self.selected_predictors
    } else {
      &self.predictors
    }
  }
}

pub(crate) fn validate_problem(problem: &EstimationProblem) -> Result<(), StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let names = &problem.predictor_names;
  let p = names.len();
  if n > 100_000 || !(1..=64).contains(&p) || n * p * p > 20_000_000 {
    return Err(invalid(
      "requires 1..100000 rows, 1..64 predictors and N*P²<=20000000",
    ));
  }
  if problem.weights.is_some()
    || problem
      .sample
      .as_ref()
      .is_some_and(|s| s.weights.is_some() || s.cluster_groups.is_some())
  {
    return Err(invalid("weights and cluster keys are unsupported"));
  }
  if names.iter().collect::<BTreeSet<_>>().len() != p
    || names.contains(&problem.outcome)
    || problem.include_intercept && names.contains(&problem.intercept_name)
  {
    return Err(invalid(
      "requires distinct predictors separate from the outcome and intercept",
    ));
  }
  Ok(())
}

/// Fit one fixed penalty. Post-Lasso reports the screen and refit separately.
/// Only the latter can carry conventional OLS or HC1 uncertainty.
pub fn fit_regularized(
  problem: &EstimationProblem,
  estimator: RegularizedEstimator,
  alpha: f64,
  l1_ratio: Option<f64>,
  robust: bool,
) -> Result<RegularizedResult, StatsError> {
  use RegularizedEstimator::*;
  validate_problem(problem)?;
  let n = problem.observation_count();
  let y = &problem.response;
  let x = &problem.design_matrix;
  let names = &problem.predictor_names;
  let constant = problem.include_intercept;
  if !alpha.is_finite() || alpha <= 0. {
    return Err(invalid("alpha must be finite and positive"));
  }
  if (estimator == Elasticnet) != l1_ratio.is_some() || robust && estimator != Postlasso {
    return Err(invalid("incompatible regularization options"));
  }
  let ratio = l1_ratio.unwrap_or(if estimator == Ridge { 0. } else { 1. });
  if !(0.0..=1.0).contains(&ratio) {
    return Err(invalid("l1_ratio must be between 0 and 1"));
  }
  let l1 = alpha * ratio;
  let l2 = if estimator == Ridge {
    alpha / n as f64
  } else {
    alpha * (1. - ratio)
  };
  if (ratio > 0. && l1 == 0.) || (ratio < 1. && l2 == 0.) {
    return Err(invalid("penalty underflow"));
  }
  let mean = average(y.iter().copied())?;
  let (slopes, sweeps, kkt_error) = if l1 == 0. {
    let spectrum = Spectrum::new(problem, mean)?;
    let penalty = if estimator == Ridge {
      alpha
    } else {
      alpha * n as f64
    };
    (spectrum.ridge_slopes(problem, penalty)?, None, None)
  } else {
    let training = TrainingDesign::new(x, (0..n).collect(), constant)?;
    let mut work = 50_000_000;
    let fit = training.elastic_net(y, l1, l2, &mut work)?;
    (fit.slopes, Some(fit.sweeps), Some(fit.kkt_error))
  };
  let mut coefficients = Vec::with_capacity(problem.parameter_count());
  let intercept = if constant {
    let mut center = Vec::with_capacity(names.len());
    for j in 0..names.len() {
      center.push(average(x.iter().map(|row| row[j]))?);
    }
    let b = mean - dot(&center, &slopes);
    coefficients.push(CoefficientEstimate::new(
      &problem.intercept_name,
      b,
      None,
      None,
    ));
    Some(b)
  } else {
    None
  };
  let mut selected = Vec::new();
  let mut indices = Vec::new();
  for (j, (name, &slope)) in names.iter().zip(&slopes).enumerate() {
    coefficients.push(CoefficientEstimate::new(name, slope, None, None));
    if slope.abs() > SELECTION_THRESHOLD {
      selected.push(name.clone());
      indices.push(j);
    }
  }
  let rss = sum(
    x.iter()
      .zip(y)
      .map(|(row, v)| (v - (intercept.unwrap_or(0.) + dot(row, &slopes))).powi(2)),
  );
  let tss = sum(y.iter().map(|v| (v - mean).powi(2)));
  let mut objective = (rss / n as f64) * 0.5;
  if l1 > 0. {
    objective += l1 * sum(slopes.iter().map(|v| v.abs()));
  }
  if l2 > 0. {
    objective += 0.5 * sum(slopes.iter().map(|v| (v * l2) * v));
  }
  let r_squared = (tss > 0.).then(|| 1. - rss / tss);
  if !objective.is_finite() || !tss.is_finite() || r_squared.is_some_and(|r| !r.is_finite()) {
    return Err(invalid("unrepresentable fitted values, objective or score"));
  }
  let mut result = RegularizedResult {
    estimator,
    outcome: problem.outcome.clone(),
    predictors: names.clone(),
    include_intercept: constant,
    observation_count: n,
    sample: problem.sample.clone(),
    alpha,
    l1_ratio,
    l1_penalty: l1,
    l2_penalty: l2,
    penalized_objective: objective,
    penalized_slopes: slopes,
    penalized_intercept: intercept,
    coefficients,
    selected_predictors: selected,
    selection_threshold: SELECTION_THRESHOLD,
    sweeps,
    kkt_error,
    rss,
    r_squared,
    adjusted_r_squared: None,
    root_mse: None,
    residual_df: None,
    covariance: None,
    covariance_matrix: None,
  };
  if estimator == Postlasso {
    if result.selected_predictors.is_empty() && !constant {
      return Err(invalid("no predictors selected for a no-intercept refit"));
    }
    let selected_x = x
      .iter()
      .map(|row| indices.iter().map(|&j| row[j]).collect())
      .collect();
    let reduced = EstimationProblem {
      predictor_names: result.selected_predictors.clone(),
      design_matrix: selected_x,
      outcome: problem.outcome.clone(),
      response: y.clone(),
      include_intercept: constant,
      intercept_name: problem.intercept_name.clone(),
      sample: problem.sample.clone(),
      weights: None,
    };
    let covariance_type = if robust {
      CovarianceType::RobustHc1
    } else {
      CovarianceType::NonRobust
    };
    let refit = fit_least_squares_with_options(&reduced, &LeastSquaresOptions { covariance_type })?;
    result.rss = refit
      .fit_statistics
      .residual_sum_of_squares
      .ok_or_else(|| invalid("missing refit residual sum of squares"))?;
    result.r_squared = refit.r_squared();
    result.adjusted_r_squared = refit.adjusted_r_squared();
    result.root_mse = refit.root_mse();
    result.residual_df = Some(refit.degrees_of_freedom());
    result.covariance = Some(if robust { "robust" } else { "nonrobust" }.into());
    if !result.rss.is_finite()
      || [result.r_squared, result.adjusted_r_squared, result.root_mse]
        .into_iter()
        .flatten()
        .any(|v| !v.is_finite())
      || refit.coefficients.iter().any(|c| {
        !c.value.is_finite()
          || [c.standard_error, c.statistic, c.p_value]
            .into_iter()
            .flatten()
            .any(|v| !v.is_finite())
      })
      || refit
        .covariance
        .matrix
        .iter()
        .flatten()
        .any(|v| !v.is_finite())
    {
      return Err(invalid("nonfinite post-Lasso refit"));
    }
    result.covariance_matrix = Some(refit.covariance.matrix);
    result.coefficients = refit.coefficients;
  }
  Ok(result)
}
