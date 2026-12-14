//! Affine restrictions on the fitted PH parameter vector. The covariance
//! includes any shape and log frailty variance in their estimation units.
use crate::{
  CoxResult, ExponentialResult, GompertzResult, HazardRatio, NormalEstimate,
  NormalLinearCombinationInferenceResult, StatsError, WaldChiSquareTestResult, WeibullResult,
  post_estimation::{linear_combination_normal_inference, wald_chi_square_test},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy)]
pub enum PhInference<'a> {
  Exponential(&'a ExponentialResult),
  Weibull(&'a WeibullResult),
  Gompertz(&'a GompertzResult),
  Cox(&'a CoxResult),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HazardContrast {
  pub log_hazard_ratio: NormalEstimate,
  pub hazard_ratio: HazardRatio,
  pub conditional_on_frailty: bool,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub conditional_on_failure_count: bool,
  pub confidence_level: f64,
}

fn invalid(message: &str) -> StatsError {
  StatsError::IncompatibleHypothesis(message.into())
}

impl<'a> PhInference<'a> {
  fn coefficients(self) -> &'a [NormalEstimate] {
    match self {
      Self::Exponential(r) => &r.coefficients,
      Self::Weibull(r) => &r.coefficients,
      Self::Gompertz(r) => &r.coefficients,
      Self::Cox(r) => &r.coefficients,
    }
  }

  fn covariance(self) -> &'a [Vec<f64>] {
    match self {
      Self::Exponential(r) => &r.covariance_matrix,
      Self::Weibull(r) => &r.covariance_matrix,
      Self::Gompertz(r) => &r.covariance_matrix,
      Self::Cox(r) => &r.covariance_matrix,
    }
  }

  pub fn include_intercept(self) -> bool {
    match self {
      Self::Exponential(r) => r.include_intercept,
      Self::Weibull(r) => r.include_intercept,
      Self::Gompertz(r) => r.include_intercept,
      Self::Cox(_) => false,
    }
  }

  fn clusters(self) -> Option<usize> {
    match self {
      Self::Exponential(r) => r.cluster.as_ref().map(|c| c.group_count),
      Self::Cox(r) => r.cluster_count,
      _ => None,
    }
  }

  fn parameters(self) -> Vec<(&'a str, f64)> {
    let mut terms = self
      .coefficients()
      .iter()
      .map(|b| (b.name.as_str(), b.value))
      .collect::<Vec<_>>();
    match self {
      Self::Weibull(r) => {
        terms.push(("lnshape", r.shape.log_value));
        if let Some(frailty) = &r.inverse_gaussian_frailty {
          terms.push(("lnfrailty", frailty.log_variance));
        }
      }
      Self::Exponential(r) => {
        if let Some(frailty) = &r.inverse_gaussian_frailty {
          terms.push(("lnfrailty", frailty.log_variance));
        }
      }
      Self::Gompertz(r) => terms.push(("gamma", r.shape.value)),
      _ => {}
    }
    terms
  }

  pub fn parameter_names(self) -> Vec<String> {
    self
      .parameters()
      .into_iter()
      .map(|(name, _)| name.to_owned())
      .collect()
  }

  fn values(self) -> Vec<f64> {
    self.parameters().into_iter().map(|(_, b)| b).collect()
  }

  pub fn lincom(
    self,
    weights: &[f64],
    offset: f64,
    level: f64,
  ) -> Result<NormalLinearCombinationInferenceResult, StatsError> {
    let result = linear_combination_normal_inference(
      &self.values(),
      self.covariance(),
      weights,
      offset,
      level,
    )?;
    if result.standard_error == 0. {
      return Err(invalid("PH contrast needs positive sampling variance"));
    }
    Ok(result)
  }

  pub fn test(
    self,
    matrix: &[Vec<f64>],
    rhs: &[f64],
  ) -> Result<WaldChiSquareTestResult, StatsError> {
    if matrix.len() > self.covariance().len() || self.clusters().is_some_and(|g| matrix.len() >= g)
    {
      return Err(invalid("too many restrictions for the PH covariance rank"));
    }
    wald_chi_square_test(&self.values(), self.covariance(), matrix, rhs)
  }

  /// A same-time comparison of two profiles has no intercept, offset
  /// or ancillary weight, including with a fixed value of the frailty.
  pub fn ratio(
    self,
    label: String,
    weights: &[f64],
    offset: f64,
  ) -> Result<HazardContrast, StatsError> {
    let slopes = usize::from(self.include_intercept())..self.coefficients().len();
    if offset != 0.
      || !weights.iter().any(|&x| x != 0.)
      || weights
        .iter()
        .enumerate()
        .any(|(i, &x)| x != 0. && !slopes.contains(&i))
    {
      return Err(invalid(
        "hr requires a nonzero slope contrast without intercept, offset, shape or frailty terms",
      ));
    }
    let fit = self.lincom(weights, offset, 95.)?;
    let log_hazard_ratio = NormalEstimate {
      name: label,
      value: fit.estimate,
      standard_error: fit.standard_error,
      statistic: fit.statistic,
      p_value: Some(fit.p_value),
      confidence_lower: Some(fit.ci_lower),
      confidence_upper: Some(fit.ci_upper),
    };
    Ok(HazardContrast {
      hazard_ratio: HazardRatio::from(&log_hazard_ratio),
      log_hazard_ratio,
      conditional_on_failure_count: matches!(self, Self::Cox(r) if r.ties == crate::CoxTies::Exactp),
      conditional_on_frailty: match self {
        Self::Weibull(r) => r.inverse_gaussian_frailty.is_some(),
        Self::Exponential(r) => r.inverse_gaussian_frailty.is_some(),
        _ => false,
      },
      confidence_level: fit.confidence_level,
    })
  }
}
