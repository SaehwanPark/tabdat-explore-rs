#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::distributions::chi_square_tail;
use crate::matrix::{
  choice_information_inverse, multiply, multiply_vector, qr_decompose_with_response, sandwich,
  solve_upper_triangular, transpose, xtx_inverse_from_r,
};
use crate::{InstrumentalVariablesProblem, IvOptions, StatsError, fit_two_stage_least_squares};

/// Legacy public name for the original no-constant panel estimator.
pub type ClusterGmmResult = LinearGmmResult;

/// Two-step linear GMM. The pilot-weight sandwich and objective are primary.
/// The second covariance and objective retain the Chapter 22 convention.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearGmmResult {
  pub parameter_names: Vec<String>,
  pub coefficients: Vec<f64>,
  pub fitted_values: Vec<f64>,
  pub residuals: Vec<f64>,
  pub fixed_covariance: Vec<Vec<f64>>,
  pub updated_covariance: Vec<Vec<f64>>,
  pub fixed_j: Option<f64>,
  pub updated_j: Option<f64>,
  pub fixed_j_p_value: Option<f64>,
  pub updated_j_p_value: Option<f64>,
  /// Zero for independent rows. Clustered fits count retained groups.
  pub cluster_count: usize,
}

impl LinearGmmResult {
  pub fn estimates(&self) -> Vec<crate::LogitEstimate> {
    self
      .parameter_names
      .iter()
      .zip(&self.coefficients)
      .enumerate()
      .map(|(i, (name, &value))| {
        let standard_error = self.fixed_covariance[i][i].sqrt();
        let statistic = value / standard_error;
        let half = 1.959963984540054 * standard_error;
        crate::LogitEstimate {
          name: name.clone(),
          value,
          standard_error,
          statistic,
          p_value: 2. * crate::normal_cdf(-statistic.abs()),
          confidence_lower: value - half,
          confidence_upper: value + half,
        }
      })
      .collect()
  }

  /// Normal contrasts and tests use the sandwich at the fixed pilot weight.
  pub fn lincom(
    &self,
    weights: &[f64],
    offset: f64,
    level: f64,
  ) -> Result<crate::NormalLinearCombinationInferenceResult, StatsError> {
    let result = crate::post_estimation::linear_combination_normal_inference(
      &self.coefficients,
      &self.fixed_covariance,
      weights,
      offset,
      level,
    )?;
    if result.standard_error == 0. {
      return Err(StatsError::IncompatibleHypothesis(
        "GMM contrast needs positive sampling variance".into(),
      ));
    }
    Ok(result)
  }

  pub fn test(
    &self,
    matrix: &[Vec<f64>],
    rhs: &[f64],
  ) -> Result<crate::WaldChiSquareTestResult, StatsError> {
    if matrix.len() > self.coefficients.len() {
      return Err(StatsError::IncompatibleHypothesis(
        "too many restrictions for the GMM fit".into(),
      ));
    }
    crate::post_estimation::wald_chi_square_test(
      &self.coefficients,
      &self.fixed_covariance,
      matrix,
      rhs,
    )
  }

  pub fn index_inference(
    &self,
    level: Option<f64>,
  ) -> Result<crate::LinearIndexInference, StatsError> {
    crate::LinearIndexInference::normal(
      self.coefficients.clone(),
      self.fixed_covariance.clone(),
      level,
    )
  }
}

// Correlation scaling makes the positive-definiteness test invariant to units.
pub(crate) fn spd_inverse(matrix: &[Vec<f64>], label: &str) -> Result<Vec<Vec<f64>>, StatsError> {
  let n = matrix.len();
  if n == 0 || matrix.iter().any(|row| row.len() != n) {
    return Err(StatsError::DimensionMismatch(format!(
      "{label} must be square"
    )));
  }
  let scales: Vec<_> = (0..n).map(|i| matrix[i][i].sqrt()).collect();
  if scales.iter().any(|v| !v.is_finite() || *v <= 0.0) {
    return Err(StatsError::SingularMatrix(format!(
      "{label} is not positive definite"
    )));
  }
  let correlation = (0..n)
    .map(|i| {
      (0..n)
        .map(|j| matrix[i][j] / scales[i] / scales[j])
        .collect()
    })
    .collect::<Vec<Vec<f64>>>();
  let inverse = choice_information_inverse(&correlation)
    .map_err(|_| StatsError::SingularMatrix(format!("{label} is singular or ill-conditioned")))?;
  Ok(
    (0..n)
      .map(|i| {
        (0..n)
          .map(|j| inverse[i][j] / scales[i] / scales[j])
          .collect()
      })
      .collect(),
  )
}

// H = Q R after dividing each column by its norm. Reject a relative
// pivot <= 1e-6, equivalent in exact arithmetic to the former 1e-12
// Cholesky guard on the diagonal of the normalized cross-product.
struct ScaledQr {
  r: Vec<Vec<f64>>,
  qty: Vec<f64>,
  norms: Vec<f64>,
}

impl ScaledQr {
  fn new(mut h: Vec<Vec<f64>>, rhs: &[f64], label: &str) -> Result<Self, StatsError> {
    let singular = || StatsError::SingularMatrix(format!("{label} is singular or ill-conditioned"));
    let mut norms = vec![0_f64; h[0].len()];
    for row in &h {
      for (norm, x) in norms.iter_mut().zip(row) {
        *norm = norm.hypot(*x);
      }
    }
    if norms.iter().any(|v| !v.is_finite() || *v <= 0.) {
      return Err(singular());
    }
    for row in &mut h {
      for (x, norm) in row.iter_mut().zip(&norms) {
        *x /= norm;
      }
    }
    let qr = qr_decompose_with_response(&h, rhs).map_err(|_| singular())?;
    if qr
      .r
      .iter()
      .enumerate()
      .any(|(i, row)| !row[i].is_finite() || row[i].abs() <= 1e-6)
    {
      return Err(singular());
    }
    Ok(Self {
      r: qr.r,
      qty: qr.qty,
      norms,
    })
  }

  fn solve(&self) -> Result<Vec<f64>, StatsError> {
    Ok(
      solve_upper_triangular(&self.r, &self.qty)?
        .iter()
        .zip(&self.norms)
        .map(|(x, n)| x / n)
        .collect(),
    )
  }

  fn inverse_information(&self) -> Result<Vec<Vec<f64>>, StatsError> {
    let mut v = xtx_inverse_from_r(&self.r)?;
    for (i, row) in v.iter_mut().enumerate() {
      for (j, x) in row.iter_mut().enumerate() {
        *x = *x / self.norms[i] / self.norms[j];
      }
    }
    Ok(v)
  }
}

// If C has one score row per independent unit and C=Q R, the moment
// covariance is R'R. Applying R'^(-1) avoids forming or inverting C'C.
struct ScoreFactor(Vec<Vec<f64>>);

impl ScoreFactor {
  fn new(
    z: &[Vec<f64>],
    residuals: &[f64],
    groups: Option<&[String]>,
    step: &str,
  ) -> Result<Self, StatsError> {
    let scores: Vec<Vec<f64>> = if let Some(groups) = groups {
      let mut sums = BTreeMap::<&str, Vec<f64>>::new();
      for ((row, u), id) in z.iter().zip(residuals).zip(groups) {
        let score = sums.entry(id).or_insert_with(|| vec![0.; row.len()]);
        for (s, v) in score.iter_mut().zip(row) {
          *s += v * u;
        }
      }
      sums.into_values().collect()
    } else {
      z.iter()
        .zip(residuals)
        .map(|(row, u)| row.iter().map(|v| v * u).collect())
        .collect()
    };
    let unit = if groups.is_some() { "cluster" } else { "row" };
    let rhs = vec![0.; scores.len()];
    let mut factor = ScaledQr::new(scores, &rhs, &format!("{step} {unit} moment covariance"))?;
    for row in &mut factor.r {
      for (x, n) in row.iter_mut().zip(&factor.norms) {
        *x *= n;
      }
    }
    Ok(Self(factor.r))
  }

  fn whiten(&self, rhs: &[f64]) -> Vec<f64> {
    let mut result = rhs.to_vec();
    for i in 0..result.len() {
      let sum = (0..i).map(|j| self.0[j][i] * result[j]).sum::<f64>();
      result[i] = (result[i] - sum) / self.0[i][i];
    }
    result
  }

  fn design(&self, at: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, StatsError> {
    transpose(&at.iter().map(|row| self.whiten(row)).collect::<Vec<_>>())
  }
}

fn require_residual_variation(
  response: &[f64],
  fitted: &[f64],
  label: &str,
) -> Result<(), StatsError> {
  let scale = response
    .iter()
    .chain(fitted)
    .fold(0.0_f64, |a, v| a.max(v.abs()));
  let max_residual = response
    .iter()
    .zip(fitted)
    .fold(0.0_f64, |a, (y, f)| a.max((y - f).abs()));
  if !scale.is_finite() || !max_residual.is_finite() || max_residual <= 128.0 * f64::EPSILON * scale
  {
    return Err(StatsError::EstimationFailed(format!(
      "{label} residual variation is numerically degenerate"
    )));
  }
  Ok(())
}

// Put each column near unit magnitude before the pilot QR or any squared
// norm. Powers of two preserve ordinary binary values exactly. Keep the
// structural units so estimates and both covariance matrices can be restored.
fn equilibrate(rows: &mut [Vec<f64>]) -> Result<Vec<f64>, StatsError> {
  let mut units = vec![0_f64; rows[0].len()];
  for row in rows.iter() {
    for (unit, value) in units.iter_mut().zip(row) {
      *unit = unit.max(value.abs());
    }
  }
  for peak in &mut units {
    if *peak == 0. {
      return Err(StatsError::SingularMatrix("zero GMM design column".into()));
    }
    if peak.is_normal() {
      *peak = 2.0_f64.powi((peak.log2().floor() as i32).min(1023));
    }
  }
  for row in rows {
    for (value, unit) in row.iter_mut().zip(&units) {
      *value /= unit;
    }
  }
  Ok(units)
}

// With an intercept this is an invertible change of basis in X and Z.
// It reduces cancellation when covariates have large nonzero means. This
// changes neither the moment space nor the uncentered score convention.
fn center_slopes(rows: &mut [Vec<f64>]) -> Vec<f64> {
  let mut means = vec![0.; rows[0].len()];
  for row in rows.iter() {
    for (mean, x) in means.iter_mut().zip(row).skip(1) {
      *mean += x;
    }
  }
  for mean in &mut means {
    *mean /= rows.len() as f64;
  }
  for row in rows {
    for (value, mean) in row.iter_mut().zip(&means).skip(1) {
      *value -= mean;
    }
  }
  means
}

/// Fit no-intercept, all-endogenous linear IV using one-way cluster moments.
/// Both covariance matrices are uncorrected; J is unavailable when exactly identified.
pub fn fit_cluster_two_step_gmm(
  problem: &InstrumentalVariablesProblem,
) -> Result<ClusterGmmResult, StatsError> {
  if problem.include_intercept || !problem.exogenous_names.is_empty() {
    return Err(StatsError::IncompatibleHypothesis(
      "cluster GMM requires noconstant and no included exogenous variables".into(),
    ));
  }
  if problem
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_ref())
    .is_none()
  {
    return Err(StatsError::IncompatibleHypothesis(
      "cluster GMM requires cluster identifiers".into(),
    ));
  }
  fit_linear_two_step_gmm(problem)
}

/// Unweighted two-step IV with an uncentered HC0 or one-way CR0 moment
/// matrix. A supplied group vector selects CR0. Include the same constant
/// and exogenous columns in the structural and instrument matrices.
pub fn fit_linear_two_step_gmm(
  problem: &InstrumentalVariablesProblem,
) -> Result<LinearGmmResult, StatsError> {
  problem.validate()?;
  let n = problem.response.len();
  let included = usize::from(problem.include_intercept) + problem.exogenous_names.len();
  let k = included + problem.endogenous_names.len();
  let l = included + problem.instrument_names.len();
  if n > 10_000 || k > 8 || l > 72 {
    return Err(StatsError::IncompatibleHypothesis(
      "linear GMM supports at most 10000 rows, 8 regressors and 72 instruments including the constant and controls".into(),
    ));
  }
  if problem.include_intercept
    && problem
      .exogenous_names
      .iter()
      .chain(&problem.endogenous_names)
      .chain(&problem.instrument_names)
      .any(|s| s == "intercept")
  {
    return Err(StatsError::InvalidParameterName(
      "intercept is reserved when fitting a GMM constant".into(),
    ));
  }
  let groups = problem
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_deref());
  let cluster_count = if let Some(groups) = groups {
    if groups.len() != n {
      return Err(StatsError::DimensionMismatch(
        "cluster identifier count must equal sample size".into(),
      ));
    }
    let count = groups
      .iter()
      .collect::<std::collections::BTreeSet<_>>()
      .len();
    if count <= l {
      return Err(StatsError::InsufficientObservations(
        "cluster GMM requires more clusters than instruments".into(),
      ));
    }
    count
  } else {
    if n <= l {
      return Err(StatsError::InsufficientObservations(
        "independent GMM requires more rows than instruments".into(),
      ));
    }
    0
  };
  let mut scaled = problem.clone();
  let mut units = vec![1.; usize::from(problem.include_intercept)];
  units.extend(equilibrate(&mut scaled.exogenous)?);
  units.extend(equilibrate(&mut scaled.endogenous)?);
  equilibrate(&mut scaled.instruments)?;
  let pilot = fit_two_stage_least_squares(&scaled, &IvOptions::default())?;
  require_residual_variation(&problem.response, &pilot.regression.fitted_values, "pilot")?;
  let augment = |problem: &InstrumentalVariablesProblem, columns: &[Vec<f64>]| {
    problem
      .exogenous
      .iter()
      .zip(columns)
      .map(|(included, extra)| {
        problem
          .include_intercept
          .then_some(1.)
          .into_iter()
          .chain(included.iter().copied())
          .chain(extra.iter().copied())
          .collect()
      })
      .collect::<Vec<Vec<f64>>>()
  };
  let mut x = augment(&scaled, &scaled.endogenous);
  let mut z = augment(&scaled, &scaled.instruments);
  drop(scaled);
  let restore = if problem.include_intercept {
    center_slopes(&mut z);
    let means = center_slopes(&mut x);
    let mut t = vec![vec![0.; k]; k];
    for i in 0..k {
      t[i][i] = 1.;
      if i > 0 {
        t[0][i] = -means[i] * units[i];
      }
    }
    Some(t)
  } else {
    None
  };
  let sx = units;
  let zt = transpose(&z)?;
  let at = transpose(&multiply(&zt, &x)?)?;
  let b = multiply_vector(&zt, &problem.response)?;
  let w1 = ScoreFactor::new(&z, &pilot.regression.residuals, groups, "pilot")?;
  let design = w1.design(&at)?;
  // The whitened rectangular system has at most 72 rows and 8 columns.
  let solve =
    |rhs: &[f64]| ScaledQr::new(design.clone(), &w1.whiten(rhs), "GMM information")?.solve();
  let scaled_beta = solve(&b)?;
  let mut coefficients: Vec<_> = scaled_beta.iter().zip(&sx).map(|(b, s)| b / s).collect();
  if let Some(t) = &restore {
    coefficients = multiply_vector(t, &coefficients)?;
  }
  let fitted_values = multiply_vector(&augment(problem, &problem.endogenous), &coefficients)?;
  require_residual_variation(&problem.response, &fitted_values, "updated")?;
  let residuals: Vec<_> = problem
    .response
    .iter()
    .zip(&fitted_values)
    .map(|(y, f)| y - f)
    .collect();
  let w2 = ScoreFactor::new(&z, &residuals, groups, "updated")?;
  // For D = (A' W1 A)^(-1) A' W1 the fixed sandwich is D R2' R2 D'.
  // Apply the same least-squares map to each row of R2 as to Z'y.
  let influence = w2
    .0
    .iter()
    .map(|row| solve(row))
    .collect::<Result<Vec<_>, _>>()?;
  let fixed_scaled = multiply(&transpose(&influence)?, &influence)?;
  let updated_scaled = ScaledQr::new(w2.design(&at)?, &vec![0.; l], "updated GMM information")?
    .inverse_information()?;
  let rescale = |v: &[Vec<f64>]| -> Vec<Vec<f64>> {
    (0..k)
      .map(|i| (0..k).map(|j| v[i][j] / sx[i] / sx[j]).collect())
      .collect()
  };
  let mut fixed_covariance = rescale(&fixed_scaled);
  let mut updated_covariance = rescale(&updated_scaled);
  if let Some(t) = &restore {
    fixed_covariance = sandwich(t, &fixed_covariance)?;
    updated_covariance = sandwich(t, &updated_covariance)?;
  }
  if (0..k).any(|i| {
    !fixed_covariance[i][i].is_finite()
      || fixed_covariance[i][i] <= 0.0
      || !updated_covariance[i][i].is_finite()
      || updated_covariance[i][i] <= 0.0
  }) {
    return Err(StatsError::EstimationFailed(
      "GMM coefficient covariance has nonpositive or non-finite variance".into(),
    ));
  }
  let m = multiply_vector(&zt, &residuals)?;
  let objective = |w: &ScoreFactor| -> Result<f64, StatsError> {
    let value = w.whiten(&m).iter().map(|v| v * v).sum::<f64>();
    if !value.is_finite() || value < 0.0 {
      return Err(StatsError::EstimationFailed(
        "GMM objective is non-finite or negative".into(),
      ));
    }
    Ok(value)
  };
  let (fixed_j, updated_j, fixed_j_p_value, updated_j_p_value) = if l > k {
    let j1 = objective(&w1)?;
    let j2 = objective(&w2)?;
    (
      Some(j1),
      Some(j2),
      Some(chi_square_tail(j1, l - k)),
      Some(chi_square_tail(j2, l - k)),
    )
  } else {
    (None, None, None, None)
  };
  if fixed_j_p_value
    .iter()
    .chain(updated_j_p_value.iter())
    .any(|p| !p.is_finite())
  {
    return Err(StatsError::EstimationFailed(
      "GMM overidentification probability is non-finite".into(),
    ));
  }
  if coefficients
    .iter()
    .chain(&fitted_values)
    .chain(&residuals)
    .chain(fixed_covariance.iter().flatten())
    .chain(updated_covariance.iter().flatten())
    .any(|v| !v.is_finite())
  {
    return Err(StatsError::EstimationFailed(
      "GMM result contains non-finite values".into(),
    ));
  }
  let result = LinearGmmResult {
    parameter_names: pilot.regression.parameter_names,
    coefficients,
    fitted_values,
    residuals,
    fixed_covariance,
    updated_covariance,
    fixed_j,
    updated_j,
    fixed_j_p_value,
    updated_j_p_value,
    cluster_count,
  };
  if result.estimates().iter().any(|e| {
    !e.statistic.is_finite()
      || !e.p_value.is_finite()
      || !e.confidence_lower.is_finite()
      || !e.confidence_upper.is_finite()
  }) {
    return Err(StatsError::EstimationFailed(
      "unrepresentable GMM coefficient inference".into(),
    ));
  }
  Ok(result)
}
