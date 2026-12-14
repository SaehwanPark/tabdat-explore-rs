#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::distributions::{chi_square_tail, normal_cdf, normal_quantile};
use crate::error::StatsError;
use crate::estimates::{CovarianceMatrix, CovarianceType};
use crate::matrix::{
  multiply, multiply_vector, scaled_cholesky, student_t_pvalue, student_t_quantile, transpose,
};
use crate::result::LeastSquaresResult;
use std::collections::BTreeSet;

/// Owned post-estimation model state for hypothesis testing, predictions, and combinations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostEstimationModel {
  /// Ordered parameter names.
  pub parameter_names: Vec<String>,
  /// Point coefficient vector beta.
  pub parameters: Vec<f64>,
  /// Covariance matrix V = Var(beta).
  pub covariance: CovarianceMatrix,
  /// Residual degrees of freedom.
  pub degrees_of_freedom: usize,
}

/// Result of evaluating a linear combination of coefficients (c' * beta).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearCombinationResult {
  /// Estimated point combination value c' * beta.
  pub estimate: f64,
  /// Standard error sqrt(c' * V * c).
  pub standard_error: f64,
  /// Test statistic against null hypothesis c' * beta = 0.
  pub statistic: Option<f64>,
}

/// Result of a linear combination with Student-t inference and a confidence interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearCombinationInferenceResult {
  /// Estimated point combination value, including any constant offset.
  pub estimate: f64,
  /// Standard error sqrt(c' * V * c).
  pub standard_error: f64,
  /// Test statistic against the null hypothesis that the combination equals zero.
  pub statistic: Option<f64>,
  /// Two-sided Student-t p-value, or NaN when the standard error is zero.
  pub p_value: f64,
  /// Lower confidence interval endpoint.
  pub ci_lower: f64,
  /// Upper confidence interval endpoint.
  pub ci_upper: f64,
  /// Confidence level in percent.
  pub confidence_level: f64,
  /// Reference degrees of freedom used for inference.
  pub degrees_of_freedom: usize,
}

/// Result of a linear combination with asymptotic standard-normal inference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalLinearCombinationInferenceResult {
  /// Estimated point combination value, including any constant offset.
  pub estimate: f64,
  /// Standard error sqrt(c' * V * c).
  pub standard_error: f64,
  /// Standard-normal z statistic against a zero combination, absent for zero SE.
  pub statistic: Option<f64>,
  /// Two-sided standard-normal p-value, or NaN when the standard error is zero.
  pub p_value: f64,
  /// Lower confidence interval endpoint.
  pub ci_lower: f64,
  /// Upper confidence interval endpoint.
  pub ci_upper: f64,
  /// Confidence level in percent.
  pub confidence_level: f64,
}

/// Result of testing a joint linear hypothesis R * beta = r.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaldTestResult {
  /// Wald F-statistic, adjusted for design degrees of freedom after survey fits.
  pub f_statistic: f64,
  /// Chi-squared statistic W.
  pub chi2_statistic: f64,
  /// Numerator degrees of freedom (number of restrictions q).
  pub df_num: usize,
  /// Denominator degrees of freedom for the F reference distribution.
  pub df_denom: usize,
}

/// Asymptotic Wald test against a chi-square reference distribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaldChiSquareTestResult {
  /// Chi-square Wald statistic.
  pub statistic: f64,
  /// Number of tested restrictions and chi-square degrees of freedom.
  pub degrees_of_freedom: usize,
  /// Upper-tail chi-square probability.
  pub p_value: f64,
}

pub(crate) fn validate_mean_coefficient_names(
  coefficient_names: &[String],
  predictor_names: &[String],
  include_intercept: bool,
) -> Result<(), StatsError> {
  let unique_names = coefficient_names
    .iter()
    .map(String::as_str)
    .collect::<BTreeSet<_>>();
  let predictor_order_matches = coefficient_names
    .iter()
    .skip(usize::from(include_intercept))
    .map(String::as_str)
    .eq(predictor_names.iter().map(String::as_str));
  if coefficient_names.len() != predictor_names.len() + usize::from(include_intercept)
    || unique_names.len() != coefficient_names.len()
    || coefficient_names.iter().any(String::is_empty)
    || !predictor_order_matches
  {
    return Err(StatsError::IncompatibleHypothesis(
      "post-estimation inference requires the exact fitted mean coefficient names and order".into(),
    ));
  }
  Ok(())
}

/// Evaluate an affine coefficient combination with an asymptotic normal reference.
///
/// `offset` is coefficient-independent and does not contribute to variance.
/// A zero standard error retains the point estimate/interval and leaves
/// statistic and p-value unavailable, matching linear-model `lincom` output.
pub fn linear_combination_normal_inference(
  parameters: &[f64],
  covariance: &[Vec<f64>],
  weights: &[f64],
  offset: f64,
  confidence_level: f64,
) -> Result<NormalLinearCombinationInferenceResult, StatsError> {
  if !confidence_level.is_finite() || confidence_level <= 0.0 || confidence_level >= 100.0 {
    return Err(StatsError::IncompatibleHypothesis(
      "confidence level must be between 0 and 100".into(),
    ));
  }
  let parameter_count = parameters.len();
  if parameter_count == 0 || covariance.len() != parameter_count {
    return Err(StatsError::DimensionMismatch(format!(
      "covariance row count ({}) must match positive parameter count ({parameter_count})",
      covariance.len()
    )));
  }
  if weights.len() != parameter_count {
    return Err(StatsError::DimensionMismatch(format!(
      "combination weights length ({}) must match parameter count ({parameter_count})",
      weights.len()
    )));
  }
  for (index, row) in covariance.iter().enumerate() {
    if row.len() != parameter_count {
      return Err(StatsError::DimensionMismatch(format!(
        "covariance row {index} length ({}) must match parameter count ({parameter_count})",
        row.len()
      )));
    }
  }
  if !offset.is_finite()
    || parameters.iter().any(|value| !value.is_finite())
    || weights.iter().any(|value| !value.is_finite())
    || covariance.iter().flatten().any(|value| !value.is_finite())
  {
    return Err(StatsError::NonFiniteValue(
      "linear combination inputs must be finite".into(),
    ));
  }

  let estimate = offset
    + weights
      .iter()
      .zip(parameters)
      .map(|(&weight, &parameter)| weight * parameter)
      .sum::<f64>();
  let covariance_weights = multiply_vector(covariance, weights)?;
  let variance = weights
    .iter()
    .zip(covariance_weights)
    .map(|(&weight, covariance_weight)| weight * covariance_weight)
    .sum::<f64>();
  if !variance.is_finite() {
    return Err(StatsError::NonFiniteValue(
      "linear combination variance is not finite".into(),
    ));
  }
  let standard_error = variance.max(0.0).sqrt();
  if !estimate.is_finite() || !standard_error.is_finite() {
    return Err(StatsError::NonFiniteValue(
      "linear combination estimate or standard error is not finite".into(),
    ));
  }

  let (statistic, p_value, ci_lower, ci_upper) = if standard_error == 0.0 {
    (None, f64::NAN, estimate, estimate)
  } else {
    let z = estimate / standard_error;
    let p_value = 2.0 * normal_cdf(-z.abs());
    let critical_value = normal_quantile(0.5 + confidence_level / 200.0);
    let ci_lower = estimate - critical_value * standard_error;
    let ci_upper = estimate + critical_value * standard_error;
    if !z.is_finite()
      || !p_value.is_finite()
      || !critical_value.is_finite()
      || !ci_lower.is_finite()
      || !ci_upper.is_finite()
    {
      return Err(StatsError::NonFiniteValue(
        "linear combination normal inference is not finite".into(),
      ));
    }
    (Some(z), p_value, ci_lower, ci_upper)
  };

  Ok(NormalLinearCombinationInferenceResult {
    estimate,
    standard_error,
    statistic,
    p_value,
    ci_lower,
    ci_upper,
    confidence_level,
  })
}

pub(crate) fn wald_chi_square_test(
  parameters: &[f64],
  covariance: &[Vec<f64>],
  r_matrix: &[Vec<f64>],
  r_vector: &[f64],
) -> Result<WaldChiSquareTestResult, StatsError> {
  let q = r_matrix.len();
  if q == 0 {
    return Err(StatsError::IncompatibleHypothesis(
      "restriction matrix R must have at least one row".into(),
    ));
  }
  if r_vector.len() != q {
    return Err(StatsError::DimensionMismatch(format!(
      "restriction vector r length ({}) must match R rows ({q})",
      r_vector.len()
    )));
  }
  let p = parameters.len();
  if p == 0 || covariance.len() != p {
    return Err(StatsError::DimensionMismatch(format!(
      "covariance row count ({}) must match positive parameter count ({p})",
      covariance.len()
    )));
  }
  if parameters.iter().any(|value| !value.is_finite())
    || r_vector.iter().any(|value| !value.is_finite())
    || r_matrix.iter().flatten().any(|value| !value.is_finite())
    || covariance.iter().flatten().any(|value| !value.is_finite())
  {
    return Err(StatsError::IncompatibleHypothesis(
      "Wald parameters, covariance and restrictions must be finite".into(),
    ));
  }
  for (idx, row) in r_matrix.iter().enumerate() {
    if row.len() != p {
      return Err(StatsError::DimensionMismatch(format!(
        "R row {idx} length ({}) must match parameter count ({p})",
        row.len()
      )));
    }
  }
  for (idx, row) in covariance.iter().enumerate() {
    if row.len() != p {
      return Err(StatsError::DimensionMismatch(format!(
        "covariance row {idx} length ({}) must match parameter count ({p})",
        row.len()
      )));
    }
  }

  let r_beta = multiply_vector(r_matrix, parameters)?;
  let difference = r_beta
    .iter()
    .zip(r_vector)
    .map(|(value, null)| value - null)
    .collect::<Vec<_>>();
  let r_v = multiply(r_matrix, covariance)?;
  let r_v_rt = multiply(&r_v, &transpose(r_matrix)?)?;
  // Standardize each restriction separately. A common scale can make
  // independent restrictions in different units look rank deficient.
  let sd: Vec<_> = (0..q).map(|i| r_v_rt[i][i].sqrt()).collect();
  if sd.iter().any(|s| !s.is_finite() || *s == 0.) {
    return Err(StatsError::SingularMatrix(
      "restriction variance must be finite and positive".into(),
    ));
  }
  let mut correlation = r_v_rt;
  for (i, row) in correlation.iter_mut().enumerate() {
    for (j, entry) in row.iter_mut().enumerate() {
      *entry = *entry / sd[i].min(sd[j]) / sd[i].max(sd[j]);
      if !entry.is_finite() {
        return Err(StatsError::SingularMatrix(
          "non-finite restriction correlation".into(),
        ));
      }
    }
  }
  // A sandwich and R V R' can round the two triangles differently. A
  // one-triangle factorization would then depend on restriction order.
  // Compare correlations in dimensionless units before taking the symmetric
  // part. Large discrepancies and nonpositive pivots remain errors.
  for i in 1..q {
    let (earlier, rest) = correlation.split_at_mut(i);
    for (lower, row) in rest[0][..i].iter_mut().zip(earlier) {
      let upper = &mut row[i];
      if (*lower - *upper).abs() > f64::EPSILON.sqrt() {
        return Err(StatsError::SingularMatrix(
          "restriction covariance is not numerically symmetric".into(),
        ));
      }
      let value = lower.midpoint(*upper);
      *lower = value;
      *upper = value;
    }
  }
  let lower = scaled_cholesky(&correlation, "restriction correlation")
    .map_err(|_| StatsError::SingularMatrix("degenerate restriction covariance".into()))?;
  // If D is the diagonal of standard errors and C = L L', the Wald
  // statistic is the squared length of L^{-1} D^{-1} (R beta - r).
  let mut whitened = vec![0.; q];
  for i in 0..q {
    let prior = (0..i).map(|j| lower[i][j] * whitened[j]).sum::<f64>();
    whitened[i] = (difference[i] / sd[i] - prior) / lower[i][i];
  }
  let statistic = whitened.iter().map(|d| d * d).sum::<f64>();
  if !statistic.is_finite() || statistic < 0.0 {
    return Err(StatsError::IncompatibleHypothesis(
      "Wald chi-square statistic is negative or non-finite".into(),
    ));
  }
  let p_value = chi_square_tail(statistic, q);
  if !p_value.is_finite() || !(0.0..=1.0).contains(&p_value) {
    return Err(StatsError::IncompatibleHypothesis(
      "Wald chi-square probability is invalid".into(),
    ));
  }
  Ok(WaldChiSquareTestResult {
    statistic,
    degrees_of_freedom: q,
    p_value,
  })
}

impl PostEstimationModel {
  /// Create post-estimation model from an estimated least squares result.
  pub fn from_least_squares(result: &LeastSquaresResult) -> Self {
    let parameters: Vec<f64> = result.coefficients.iter().map(|c| c.value).collect();
    // Cluster post-estimation must use the same G-1 inference df as coefficients,
    // while fit statistics continue to report residual N-K degrees of freedom.
    let degrees_of_freedom = match (
      &result.covariance.covariance_type,
      result
        .sample
        .as_ref()
        .and_then(|sample| sample.cluster_groups.as_ref()),
    ) {
      (CovarianceType::Cluster(_), Some(groups)) => groups
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len()
        .saturating_sub(1),
      _ => result.fit_statistics.degrees_of_freedom,
    };
    Self {
      parameter_names: result.parameter_names.clone(),
      parameters,
      covariance: result.covariance.clone(),
      degrees_of_freedom,
    }
  }

  /// Look up estimated coefficient point value by parameter name.
  pub fn parameter(&self, name: &str) -> Result<f64, StatsError> {
    match self.covariance.index_of(name) {
      Some(idx) => Ok(self.parameters[idx]),
      None => Err(StatsError::UnknownParameter(name.to_string())),
    }
  }

  /// Evaluate a linear combination of parameters: c' * beta.
  ///
  /// `weights` must match parameter count and ordering.
  pub fn linear_combination(&self, weights: &[f64]) -> Result<LinearCombinationResult, StatsError> {
    self.linear_combination_with_offset(weights, 0.0)
  }

  /// Evaluate a linear combination with a constant offset: a + c' * beta.
  ///
  /// The offset shifts the estimate and null statistic, but does not change variance.
  pub fn linear_combination_with_offset(
    &self,
    weights: &[f64],
    offset: f64,
  ) -> Result<LinearCombinationResult, StatsError> {
    let p = self.parameters.len();
    if weights.len() != p {
      return Err(StatsError::DimensionMismatch(format!(
        "combination weights length ({}) must match parameter count ({p})",
        weights.len()
      )));
    }

    let estimate = offset
      + weights
        .iter()
        .zip(self.parameters.iter())
        .map(|(&c, &b)| c * b)
        .sum::<f64>();

    // Variance = c' * V * c; the constant offset has no variance.
    let v_c = multiply_vector(&self.covariance.matrix, weights)?;
    let variance: f64 = weights.iter().zip(v_c.iter()).map(|(&c, &vc)| c * vc).sum();
    let se = variance.max(0.0).sqrt();

    let statistic = if se > 0.0 { Some(estimate / se) } else { None };

    Ok(LinearCombinationResult {
      estimate,
      standard_error: se,
      statistic,
    })
  }

  /// Evaluate a linear combination and compute its two-sided Student-t inference.
  ///
  /// `weights` follow parameter order; `offset` is a coefficient-independent constant. The
  /// confidence level is expressed as a percentage in the open interval `(0, 100)`. Returns
  /// `IncompatibleHypothesis` for an invalid level and `InsufficientObservations` when the model
  /// has no positive residual degrees of freedom; callers needing a normal-reference fallback
  /// must select that policy explicitly.
  pub fn linear_combination_with_inference(
    &self,
    weights: &[f64],
    offset: f64,
    confidence_level: f64,
  ) -> Result<LinearCombinationInferenceResult, StatsError> {
    if !confidence_level.is_finite() || confidence_level <= 0.0 || confidence_level >= 100.0 {
      return Err(StatsError::IncompatibleHypothesis(
        "confidence level must be between 0 and 100".into(),
      ));
    }
    if self.degrees_of_freedom == 0 {
      return Err(StatsError::InsufficientObservations(
        "linear combination inference requires positive residual degrees of freedom".into(),
      ));
    }

    let combination = self.linear_combination_with_offset(weights, offset)?;
    let (p_value, ci_lower, ci_upper) = if combination.standard_error == 0.0 {
      (f64::NAN, combination.estimate, combination.estimate)
    } else {
      let statistic = combination.estimate / combination.standard_error;
      let df = self.degrees_of_freedom as f64;
      let p_value = student_t_pvalue(statistic, df);
      let critical_value = student_t_quantile(0.5 + confidence_level / 200.0, df);
      (
        p_value,
        combination.estimate - critical_value * combination.standard_error,
        combination.estimate + critical_value * combination.standard_error,
      )
    };

    Ok(LinearCombinationInferenceResult {
      estimate: combination.estimate,
      standard_error: combination.standard_error,
      statistic: combination.statistic,
      p_value,
      ci_lower,
      ci_upper,
      confidence_level,
      degrees_of_freedom: self.degrees_of_freedom,
    })
  }

  /// Test general linear hypothesis: R * beta = r.
  ///
  /// `r_matrix` is q x P, `r_vector` is q x 1.
  pub fn test_linear_hypothesis(
    &self,
    r_matrix: &[Vec<f64>],
    r_vector: &[f64],
  ) -> Result<WaldTestResult, StatsError> {
    let wald = self.test_linear_hypothesis_chi_square(r_matrix, r_vector)?;
    Ok(WaldTestResult {
      f_statistic: wald.statistic / wald.degrees_of_freedom as f64,
      chi2_statistic: wald.statistic,
      df_num: wald.degrees_of_freedom,
      df_denom: self.degrees_of_freedom,
    })
  }

  /// Test linear restrictions against their asymptotic chi-square reference.
  /// This form does not require or invent finite-sample residual degrees of freedom.
  pub fn test_linear_hypothesis_chi_square(
    &self,
    r_matrix: &[Vec<f64>],
    r_vector: &[f64],
  ) -> Result<WaldChiSquareTestResult, StatsError> {
    wald_chi_square_test(
      &self.parameters,
      &self.covariance.matrix,
      r_matrix,
      r_vector,
    )
  }
}
