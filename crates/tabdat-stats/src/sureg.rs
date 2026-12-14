//! One-step and iterated feasible GLS for seemingly unrelated linear regressions.
//! All equations use the same complete observations. Only the small residual
//! correlation matrix is factored. No observation-by-observation covariance.
use crate::{
  CoefficientEstimate, LinearIndexInference, NormalLinearCombinationInferenceResult, StatsError,
  WaldChiSquareTestResult,
  distributions::{chi_square_tail, normal_cdf, normal_quantile},
  matrix::{
    add_compensated, qr_decompose_with_response, scaled_cholesky, solve_upper_triangular,
    xtx_inverse_from_r,
  },
  post_estimation::{linear_combination_normal_inference, wald_chi_square_test},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod iterated;
mod reg3;
pub use iterated::SurIteration;
pub use reg3::{EquationFirstStage, Reg3Design, Reg3Fit, Reg3Iteration, Reg3Spec, fit_reg3};

pub const MAX_SUR_ROWS: usize = 100_000;
pub const MAX_SUR_EQUATIONS: usize = 8;
pub const MAX_SUR_PARAMETERS: usize = 32;
const MAX_STACKED_CELLS: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurEquation {
  pub outcome: String,
  pub predictors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurEquationReport {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub parameter_start: usize,
  pub rmse: f64,
  pub r_squared: f64,
  pub chi2: f64,
  pub df: usize,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearSystemFit {
  pub observation_count: usize,
  pub equations: Vec<SurEquationReport>,
  pub coefficients: Vec<CoefficientEstimate>,
  pub lower: Vec<f64>,
  pub upper: Vec<f64>,
  pub covariance_matrix: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurResult {
  #[serde(flatten)]
  pub model: LinearSystemFit,
  /// First-stage OLS residual cross-products on the common sample, divided by N.
  pub residual_covariance: Vec<Vec<f64>>,
  pub residual_correlation: Vec<Vec<f64>>,
  pub independence_chi2: f64,
  pub independence_df: usize,
  pub independence_p_value: f64,
  /// Present only when requested. The original OLS independence test
  /// continues to use the initial residual correlations above.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub iteration: Option<SurIteration>,
}

fn invalid(reason: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("sureg: {reason}"))
}

fn finite(v: f64) -> Result<f64, StatsError> {
  if v.is_finite() {
    Ok(v)
  } else {
    Err(invalid("nonfinite or unrepresentable estimate"))
  }
}

fn sum(values: impl Iterator<Item = f64>) -> f64 {
  let (mut total, mut error) = (0., 0.);
  for v in values {
    add_compensated(&mut total, &mut error, v);
  }
  total
}

fn names(eq: &SurEquation) -> impl Iterator<Item = String> + '_ {
  std::iter::once("intercept")
    .chain(eq.predictors.iter().map(String::as_str))
    .map(|term| format!("{}__{term}", eq.outcome))
}

/// Validate before data extraction. The input width equals the number of
/// coefficients because each outcome column is replaced by a constant.
pub fn validate_sur_design(equations: &[SurEquation], n: usize) -> Result<usize, StatsError> {
  if !(2..=MAX_SUR_EQUATIONS).contains(&equations.len()) {
    return Err(invalid("expected 2 to 8 equations"));
  }
  let mut outcomes = BTreeSet::new();
  let mut parameters = BTreeSet::new();
  for eq in equations {
    if eq.outcome.trim().is_empty() || !outcomes.insert(eq.outcome.to_ascii_lowercase()) {
      return Err(invalid("equation outcomes must be distinct and nonempty"));
    }
    if eq.predictors.is_empty() || eq.predictors.len() >= MAX_SUR_PARAMETERS {
      return Err(invalid(
        "each equation requires at least one numeric predictor and at most 31",
      ));
    }
    if eq
      .predictors
      .iter()
      .any(|x| x.trim().is_empty() || x.eq_ignore_ascii_case(&eq.outcome))
      || names(eq).any(|name| !parameters.insert(name.to_ascii_lowercase()))
    {
      return Err(invalid(
        "each equation requires distinct columns and unique coefficient names",
      ));
    }
  }
  if parameters.len() > MAX_SUR_PARAMETERS
    || n > MAX_SUR_ROWS
    || n * equations.len() * parameters.len() > MAX_STACKED_CELLS
  {
    return Err(invalid(
      "at most 32 parameters, 100000 rows and 2000000 stacked design cells",
    ));
  }
  Ok(parameters.len())
}

struct Stage {
  start: usize,
  scales: Vec<f64>,
  y_scale: f64,
  // In units of y/y_scale and X/scale, independent of the current whitening.
  coefficients: Vec<f64>,
  residual: Vec<f64>,
  rms: f64,
}

fn initial_ols(rows: &[Vec<f64>], start: usize, width: usize) -> Result<Stage, StatsError> {
  if rows.len() <= width {
    return Err(invalid(
      "each equation needs more complete rows than parameters",
    ));
  }
  let mut scales = vec![0_f64; width];
  for row in rows {
    for (s, x) in scales.iter_mut().zip(&row[start..]) {
      *s = s.max(x.abs());
    }
  }
  if scales.contains(&0.) {
    return Err(invalid("all-zero outcome or predictor"));
  }
  let y_scale = std::mem::replace(&mut scales[0], 1.);
  let mut x = Vec::with_capacity(rows.len());
  let mut y = Vec::with_capacity(rows.len());
  for row in rows {
    let mut design = Vec::with_capacity(width);
    design.push(1.);
    design.extend((1..width).map(|k| row[start + k] / scales[k]));
    x.push(design);
    y.push(row[start] / y_scale);
  }
  let qr = qr_decompose_with_response(&x, &y)?;
  let b = solve_upper_triangular(&qr.r, &qr.qty)?;
  let residual: Vec<_> = x
    .iter()
    .zip(y)
    .map(|(x, y)| y - sum(x.iter().zip(&b).map(|(a, b)| a * b)))
    .collect();
  let rms = finite((sum(residual.iter().map(|v| v * v)) / rows.len() as f64).sqrt())?;
  if rms <= 1e-12 {
    return Err(invalid(
      "an equation has zero or numerically unresolved residual variance",
    ));
  }
  Ok(Stage {
    start,
    scales,
    y_scale,
    coefficients: b,
    residual,
    rms,
  })
}

#[derive(Clone)]
struct System {
  covariance: Vec<Vec<f64>>,
  correlation: Vec<Vec<f64>>,
  lower: Vec<Vec<f64>>,
  chi2: f64,
}

fn residual_system(stages: &[Stage], n: usize) -> Result<System, StatsError> {
  let m = stages.len();
  let mut covariance = vec![vec![0.; m]; m];
  let mut correlation = covariance.clone();
  let mut chi2 = 0.;
  for (i, a) in stages.iter().enumerate() {
    for (j, b) in stages[..=i].iter().enumerate() {
      let cov = sum(a.residual.iter().zip(&b.residual).map(|(x, y)| x * y)) / n as f64;
      covariance[i][j] = finite(cov * a.y_scale * b.y_scale)?;
      if i == j && covariance[i][j] <= 0. {
        return Err(invalid("residual covariance underflow"));
      }
      covariance[j][i] = covariance[i][j];
      let r = if i == j {
        1.
      } else {
        finite(cov / a.rms / b.rms)?
      };
      correlation[i][j] = r;
      correlation[j][i] = r;
      if i != j {
        chi2 += n as f64 * r * r;
      }
    }
  }
  let lower = scaled_cholesky(&correlation, "residual correlation")
    .map_err(|_| invalid("singular or ill-conditioned equation residual covariance"))?;
  Ok(System {
    covariance,
    correlation,
    lower,
    chi2,
  })
}

// For each observation solve L z = y/sigma, L A = blockdiag(x). The
// standardized unknown is beta times the predictor scale divided by sigma.
// Each block has m rows and p columns, independent of other observations.
fn whiten(
  rows: &[Vec<f64>],
  stages: &[Stage],
  lower: &[Vec<f64>],
  p: usize,
) -> (Vec<Vec<f64>>, Vec<f64>) {
  let mut design: Vec<Vec<f64>> = Vec::with_capacity(rows.len() * stages.len());
  let mut response: Vec<f64> = Vec::with_capacity(design.capacity());
  for row in rows {
    let base = design.len();
    for (i, stage) in stages.iter().enumerate() {
      let mut y = (row[stage.start] / stage.y_scale) / stage.rms;
      let mut x = vec![0.; p];
      x[stage.start] = 1.;
      for (j, scale) in stage.scales.iter().enumerate().skip(1) {
        x[stage.start + j] = row[stage.start + j] / scale;
      }
      for (k, weight) in lower[i][..i].iter().enumerate() {
        y -= weight * response[base + k];
        for (value, previous) in x.iter_mut().zip(&design[base + k]) {
          *value -= weight * previous;
        }
      }
      response.push(y / lower[i][i]);
      for v in &mut x {
        *v /= lower[i][i];
      }
      design.push(x);
    }
  }
  (design, response)
}

fn equation_report(
  eq: &SurEquation,
  stage: &Stage,
  rows: &[Vec<f64>],
  beta: &[f64],
  v: &[Vec<f64>],
) -> Result<SurEquationReport, StatsError> {
  let start = stage.start;
  let df = eq.predictors.len();
  let n = rows.len() as f64;
  let mean = sum(rows.iter().map(|r| r[start] / stage.y_scale)) / n;
  let tss = sum(
    rows
      .iter()
      .map(|r| (r[start] / stage.y_scale - mean).powi(2)),
  );
  let rss = sum(rows.iter().map(|r| {
    let index =
      beta[start] + sum((1..=df).map(|j| r[start + j] / stage.scales[j] * beta[start + j]));
    (r[start] / stage.y_scale - stage.rms * index).powi(2)
  }));
  let restrictions = (1..=df)
    .map(|j| {
      let mut r = vec![0.; beta.len()];
      r[start + j] = 1.;
      r
    })
    .collect::<Vec<_>>();
  let joint = wald_chi_square_test(beta, v, &restrictions, &vec![0.; df])?;
  Ok(SurEquationReport {
    outcome: eq.outcome.clone(),
    predictors: eq.predictors.clone(),
    parameter_start: start,
    rmse: finite((rss / n).sqrt() * stage.y_scale)?,
    // GLS can have a larger residual sum of squares than the constant fit.
    r_squared: finite(1. - rss / tss)?,
    chi2: joint.statistic,
    df,
    p_value: joint.p_value,
  })
}

/// Each complete row concatenates the outcome and its predictors for each
/// equation in order. Repeat a shared predictor in every equation using it.
pub fn fit_sur(equations: &[SurEquation], rows: &[Vec<f64>]) -> Result<SurResult, StatsError> {
  fit_system(equations, rows, false)
}

/// Alternate Gaussian GLS and the unrestricted residual covariance update.
/// Uses the same common sample and coefficient ordering as [fit_sur].
pub fn fit_iterated_sur(
  equations: &[SurEquation],
  rows: &[Vec<f64>],
) -> Result<SurResult, StatsError> {
  fit_system(equations, rows, true)
}

struct Solution {
  beta: Vec<f64>,
  v: Vec<Vec<f64>>,
  iteration: Option<SurIteration>,
}

fn fit_system(
  equations: &[SurEquation],
  rows: &[Vec<f64>],
  iterated: bool,
) -> Result<SurResult, StatsError> {
  let n = rows.len();
  let m = equations.len();
  let p = validate_sur_design(equations, n)?;
  if rows
    .iter()
    .any(|row| row.len() != p || row.iter().any(|v| !v.is_finite()))
  {
    return Err(invalid(
      "complete, finite rows must follow the equation order",
    ));
  }
  let mut stages = Vec::with_capacity(m);
  let mut start = 0;
  for eq in equations {
    let width = eq.predictors.len() + 1;
    stages.push(initial_ols(rows, start, width)?);
    start += width;
  }
  let system = residual_system(&stages, n)?;
  let solution = solve_system(rows, None, &mut stages, &system, p, iterated)?;
  let model = report_system(equations, rows, &stages, &solution)?;
  let independence_df = m * (m - 1) / 2;
  Ok(SurResult {
    model,
    residual_covariance: system.covariance,
    residual_correlation: system.correlation,
    iteration: solution.iteration,
    independence_chi2: system.chi2,
    independence_df,
    independence_p_value: finite(chi_square_tail(system.chi2, independence_df))?,
  })
}

// With instruments use projected regressors for GLS and the actual
// regressors for every residual update and every equation diagnostic.
fn solve_system(
  rows: &[Vec<f64>],
  projected: Option<&[Vec<f64>]>,
  stages: &mut [Stage],
  system: &System,
  p: usize,
  iterated: bool,
) -> Result<Solution, StatsError> {
  if iterated {
    iterated::solve(rows, projected, stages, system, p)
  } else {
    let (x, y) = whiten(projected.unwrap_or(rows), stages, &system.lower, p);
    let qr = qr_decompose_with_response(&x, &y)?;
    Ok(Solution {
      beta: solve_upper_triangular(&qr.r, &qr.qty)?,
      v: xtx_inverse_from_r(&qr.r)?,
      iteration: None,
    })
  }
}

fn report_system(
  equations: &[SurEquation],
  rows: &[Vec<f64>],
  stages: &[Stage],
  solution: &Solution,
) -> Result<LinearSystemFit, StatsError> {
  let Solution { beta, v, .. } = solution;
  let p = beta.len();
  let reports = equations
    .iter()
    .zip(stages)
    .map(|(eq, stage)| equation_report(eq, stage, rows, beta, v))
    .collect::<Result<Vec<_>, _>>()?;
  let units = stages
    .iter()
    .flat_map(|s| s.scales.iter().map(|u| s.rms * s.y_scale / u))
    .collect::<Vec<_>>();
  let mut covariance_matrix = vec![vec![0.; p]; p];
  let mut coefficients = Vec::with_capacity(p);
  let mut lower = Vec::with_capacity(p);
  let mut upper = Vec::with_capacity(p);
  let critical = normal_quantile(0.975);
  for (i, name) in equations.iter().flat_map(names).enumerate() {
    for j in 0..=i {
      covariance_matrix[i][j] = finite(v[i][j] * units[i] * units[j])?;
      covariance_matrix[j][i] = covariance_matrix[i][j];
    }
    let value = finite(beta[i] * units[i])?;
    let se = finite(covariance_matrix[i][i].sqrt())?;
    if se == 0. {
      return Err(invalid("unrepresentable coefficient uncertainty"));
    }
    let z = finite(value / se)?;
    let prob = finite(2. * normal_cdf(-z.abs()))?;
    coefficients.push(CoefficientEstimate::new(name, value, Some(se), Some(prob)));
    lower.push(finite(value - critical * se)?);
    upper.push(finite(value + critical * se)?);
  }
  Ok(LinearSystemFit {
    observation_count: rows.len(),
    equations: reports,
    coefficients,
    lower,
    upper,
    covariance_matrix,
  })
}

impl std::ops::Deref for SurResult {
  type Target = LinearSystemFit;
  fn deref(&self) -> &Self::Target {
    &self.model
  }
}

impl LinearSystemFit {
  pub fn parameter_names(&self) -> Vec<String> {
    self.coefficients.iter().map(|b| b.name.clone()).collect()
  }
  fn parameters(&self) -> Vec<f64> {
    self.coefficients.iter().map(|b| b.value).collect()
  }
  pub fn lincom(
    &self,
    weights: &[f64],
    offset: f64,
    level: f64,
  ) -> Result<NormalLinearCombinationInferenceResult, StatsError> {
    linear_combination_normal_inference(
      &self.parameters(),
      &self.covariance_matrix,
      weights,
      offset,
      level,
    )
  }
  pub fn test(
    &self,
    r: &[Vec<f64>],
    target: &[f64],
  ) -> Result<WaldChiSquareTestResult, StatsError> {
    if r.len() > self.coefficients.len() {
      return Err(invalid("more restrictions than parameters"));
    }
    wald_chi_square_test(&self.parameters(), &self.covariance_matrix, r, target)
  }
  pub fn prediction(
    &self,
    equation: usize,
    level: Option<f64>,
  ) -> Result<LinearIndexInference, StatsError> {
    let error = || invalid("missing or inconsistent equation for prediction");
    let eq = self.equations.get(equation).ok_or_else(error)?;
    let end = eq
      .parameter_start
      .checked_add(1 + eq.predictors.len())
      .ok_or_else(error)?;
    let range = eq.parameter_start..end;
    let parameters = self
      .coefficients
      .get(range.clone())
      .ok_or_else(error)?
      .iter()
      .map(|b| b.value)
      .collect();
    let covariance = self
      .covariance_matrix
      .get(range.clone())
      .ok_or_else(error)?
      .iter()
      .map(|row| row.get(range.clone()).map(|x| x.to_vec()).ok_or_else(error))
      .collect::<Result<_, _>>()?;
    LinearIndexInference::normal(parameters, covariance, level)
  }
}
