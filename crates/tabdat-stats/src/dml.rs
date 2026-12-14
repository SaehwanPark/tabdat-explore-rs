//! Partial-linear DML for a binary treatment with two cross-fitted Lasso
//! nuisance regressions and one pooled, no-intercept residual regression.
use crate::{
  CoefficientEstimate, CovarianceType, EstimationProblem, EstimationSample, LeastSquaresOptions,
  StatsError, fit_least_squares_with_options,
  panel_means::average,
  penalized::{MAX_COLUMNS, MAX_ROWS, TrainingDesign, invalid},
  shuffled_folds::shuffled_folds,
  student_t_quantile,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DmlOptions {
  pub folds: usize,
  pub seed: u32,
  pub alpha: f64,
  pub robust: bool,
}

impl Default for DmlOptions {
  fn default() -> Self {
    Self {
      folds: 5,
      seed: 0,
      alpha: 1.,
      robust: false,
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DmlFold {
  pub fold: usize,
  pub validation_count: usize,
  pub validation_treated: usize,
  pub outcome_nonzero: usize,
  pub treatment_nonzero: usize,
  pub outcome_sweeps: usize,
  pub treatment_sweeps: usize,
  pub max_relative_kkt_error: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DmlResult {
  pub outcome: String,
  pub controls: Vec<String>,
  pub treatment_variable: String,
  pub folds: usize,
  pub seed: u32,
  pub alpha: f64,
  pub include_intercept: bool,
  pub robust: bool,
  pub observation_count: usize,
  pub count_treated: usize,
  pub count_control: usize,
  pub df_residual: usize,
  pub coefficients: Vec<CoefficientEstimate>,
  pub lci: Option<f64>,
  pub uci: Option<f64>,
  pub outcome_rmse: f64,
  pub treatment_rmse: f64,
  pub raw_min: f64,
  pub raw_max: f64,
  pub raw_mean: f64,
  pub clipped_min: f64,
  pub clipped_max: f64,
  pub clipped_mean: f64,
  pub outside: usize,
  pub one_arm_training_folds: usize,
  pub diagnostics: Vec<DmlFold>,
  pub sample: Option<EstimationSample>,
  /// Complete-case order. Individual fold membership and held-out
  /// predictions are omitted from the command result.
  pub assignment: Vec<usize>,
  pub outcome_fit: Vec<f64>,
  pub treatment_fit: Vec<f64>,
}

fn rmse(residuals: &[f64]) -> Result<f64, StatsError> {
  let scale = residuals.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);
  if scale == 0. {
    return Ok(0.);
  }
  Ok(scale * average(residuals.iter().map(|v| (v / scale).powi(2)))?.sqrt())
}

/// Pass the outcome and controls as a complete-case problem. The treatment
/// vector must have the same row order. No weights or clusters are used.
pub fn fit_linear_dml(
  problem: &EstimationProblem,
  treatment_variable: &str,
  treatment: &[f64],
  options: &DmlOptions,
) -> Result<DmlResult, StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let p = problem.predictor_names.len();
  let DmlOptions {
    folds,
    alpha,
    seed,
    robust,
  } = *options;
  let mut names = BTreeSet::from([problem.outcome.as_str()]);
  if treatment_variable.trim().is_empty()
    || !names.insert(treatment_variable)
    || problem
      .predictor_names
      .iter()
      .any(|s| !names.insert(s.as_str()))
  {
    return Err(invalid(
      "outcome, treatment and controls must be named and distinct",
    ));
  }
  if problem.weights.is_some()
    || problem
      .sample
      .as_ref()
      .is_some_and(|s| s.weights.is_some() || s.cluster_groups.is_some())
  {
    return Err(invalid("dml does not accept weights or clusters"));
  }
  if p == 0 || p > MAX_COLUMNS || n > MAX_ROWS {
    return Err(invalid(
      "requires 1 to 128 controls and at most 100000 rows",
    ));
  }
  if !(2..=n).contains(&folds) {
    return Err(invalid(
      "folds must be between two and the complete observation count",
    ));
  }
  if n.saturating_mul(p * p).saturating_mul(folds) > 100_000_000 {
    return Err(invalid("cross-fitting work limit exceeded"));
  }
  if !alpha.is_finite() || alpha <= 0. {
    return Err(invalid("alpha must be finite and positive"));
  }
  if treatment.len() != n || treatment.iter().any(|&v| v != 0. && v != 1.) {
    return Err(invalid("aligned binary treatment values required"));
  }
  let count_treated = treatment.iter().filter(|&&d| d == 1.).count();
  if count_treated == 0 || count_treated == n {
    return Err(invalid("treatment must include both 0 and 1 values"));
  }
  let assignment = shuffled_folds(n, folds, seed);
  let mut outcome_fit = vec![0.; n];
  let mut treatment_fit = vec![0.; n];
  let mut diagnostics = Vec::with_capacity(folds);
  let mut one_arm_training_folds = 0;
  let mut work = 100_000_000;
  let x = &problem.design_matrix;
  for fold in 1..=folds {
    let (train, test): (Vec<_>, Vec<_>) = (0..n).partition(|&i| assignment[i] != fold);
    let validation_treated = test.iter().filter(|&&i| treatment[i] == 1.).count();
    if count_treated == validation_treated || count_treated - validation_treated == train.len() {
      one_arm_training_folds += 1;
    }
    let design = TrainingDesign::new(x, train, problem.include_intercept)?;
    let learner = |target: &str, y: &[f64], work: &mut usize| {
      design
        .lasso(y, alpha, work)
        .map_err(|e| StatsError::EstimationFailed(format!("fold {fold} {target}: {e}")))
    };
    let y = learner("outcome", &problem.response, &mut work)?;
    let d = learner("treatment", treatment, &mut work)?;
    for &i in &test {
      outcome_fit[i] = design.predict(&y, &x[i]);
      treatment_fit[i] = design.predict(&d, &x[i]);
    }
    let nonzero = |b: &[f64]| b.iter().filter(|&&v| v != 0.).count();
    diagnostics.push(DmlFold {
      fold,
      validation_count: test.len(),
      validation_treated,
      outcome_nonzero: nonzero(&y.slopes),
      treatment_nonzero: nonzero(&d.slopes),
      outcome_sweeps: y.sweeps,
      treatment_sweeps: d.sweeps,
      max_relative_kkt_error: y.kkt_error.max(d.kkt_error),
    });
  }
  // Never clip predictions in the estimating equation. The clipped
  // summary is retained solely for compatibility with estat dml.
  let dy = problem
    .response
    .iter()
    .zip(&outcome_fit)
    .map(|(v, m)| v - m)
    .collect::<Vec<_>>();
  let dd = treatment
    .iter()
    .zip(&treatment_fit)
    .map(|(v, m)| v - m)
    .collect::<Vec<_>>();
  if !dy.iter().chain(&dd).all(|v| v.is_finite()) {
    return Err(invalid("nonfinite held-out residual"));
  }
  let treatment_rmse = rmse(&dd)?;
  let outcome_rmse = rmse(&dy)?;
  if treatment_rmse < 1e-5 {
    return Err(invalid("orthogonalized treatment variation is near zero"));
  }
  let stage = EstimationProblem::new(
    "outcome residual",
    vec!["ATE".into()],
    dy,
    dd.into_iter().map(|v| vec![v]).collect(),
  )?
  .with_intercept(false);
  let covariance_type = if robust {
    CovarianceType::RobustHc1
  } else {
    CovarianceType::NonRobust
  };
  let fit = fit_least_squares_with_options(&stage, &LeastSquaresOptions { covariance_type })?;
  let df_residual = n - 1;
  let b = &fit.coefficients[0];
  let se = b
    .standard_error
    .ok_or_else(|| invalid("missing residual regression SE"))?;
  let half = student_t_quantile(0.975, df_residual as f64) * se;
  if b.statistic.is_some_and(|v| !v.is_finite())
    || b.p_value.is_some_and(|v| !v.is_finite())
    || ![
      outcome_rmse,
      treatment_rmse,
      b.value,
      se,
      b.value - half,
      b.value + half,
    ]
    .iter()
    .all(|v| v.is_finite())
  {
    return Err(invalid("nonfinite residual inference"));
  }
  let raw_min = treatment_fit.iter().copied().fold(f64::INFINITY, f64::min);
  let raw_max = treatment_fit
    .iter()
    .copied()
    .fold(f64::NEG_INFINITY, f64::max);
  let outside = treatment_fit
    .iter()
    .filter(|&&v| !(0.0..=1.0).contains(&v))
    .count();
  Ok(DmlResult {
    outcome: problem.outcome.clone(),
    controls: problem.predictor_names.clone(),
    treatment_variable: treatment_variable.into(),
    folds,
    alpha,
    seed,
    robust,
    include_intercept: problem.include_intercept,
    observation_count: n,
    count_treated,
    count_control: n - count_treated,
    df_residual,
    lci: (se > 0.).then_some(b.value - half),
    uci: (se > 0.).then_some(b.value + half),
    coefficients: fit.coefficients,
    outcome_rmse,
    treatment_rmse,
    raw_min,
    raw_max,
    raw_mean: average(treatment_fit.iter().copied())?,
    clipped_min: raw_min.clamp(0., 1.),
    clipped_max: raw_max.clamp(0., 1.),
    clipped_mean: average(treatment_fit.iter().map(|v| v.clamp(0., 1.)))?,
    outside,
    one_arm_training_folds,
    diagnostics,
    sample: problem.sample.clone(),
    assignment,
    outcome_fit,
    treatment_fit,
  })
}
