//! Probability-weighted regression with design-based inference.
use super::{SurveyDesign, SurveySummary, finite, invalid, sum};
use crate::{
  CoefficientEstimate, LinearCombinationInferenceResult, LinearIndexInference, StatsError,
  WaldTestResult,
  matrix::{
    qr_decompose_with_response, solve_upper_triangular, student_t_pvalue, student_t_quantile,
    xtx_inverse_from_r,
  },
  post_estimation::wald_chi_square_test,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyRegression {
  pub summary: SurveySummary,
  pub domain_count: usize,
  pub domain_size: f64,
  pub domain_psus: usize,
  pub coefficients: Vec<CoefficientEstimate>,
  pub lower: Vec<f64>,
  pub upper: Vec<f64>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub r_squared: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub glm: Option<super::SurveyGlmDiagnostics>,
}

impl SurveyDesign {
  /// Columns are the outcome followed by numeric predictors. The first
  /// parameter is a constant. Nonmembers retain their PSU with zero scores.
  pub fn regress(
    &self,
    predictors: &[String],
    columns: &[Vec<f64>],
    domain: &[bool],
  ) -> Result<SurveyRegression, StatsError> {
    let counts = self.validate_regression(predictors, columns, domain)?;
    let (domain_count, domain_size, _) = counts;
    let p = columns.len();
    let rows: Vec<_> = (0..domain.len()).filter(|&i| domain[i]).collect();
    // Scale each variable independently. Centering in the covariance happens
    // across PSUs, never by subtracting the mean of observation-level scores.
    let mut scales = vec![0_f64; p];
    for (scale, col) in scales.iter_mut().zip(columns) {
      for &i in &rows {
        *scale = scale.max(finite(col[i])?.abs());
      }
      if *scale == 0. {
        *scale = 1.;
      }
    }
    let y_scale = std::mem::replace(&mut scales[0], 1.);
    let mut design = Vec::with_capacity(domain_count);
    let mut y = Vec::with_capacity(domain_count);
    let mut weight_sum = 0.;
    let mut weighted_y = 0.;
    for &i in &rows {
      let w = finite((self.weights[i] / domain_size) * domain_count as f64)?;
      if w <= 0. {
        return Err(invalid("survey weight underflow during normalization"));
      }
      let root = w.sqrt();
      let mut row = Vec::with_capacity(p);
      row.push(root);
      row.extend((1..p).map(|j| root * (columns[j][i] / scales[j])));
      design.push(row);
      let value = columns[0][i] / y_scale;
      y.push(root * value);
      weighted_y += w * value;
      weight_sum += w;
    }
    let mean = weighted_y / weight_sum;
    let qr = qr_decompose_with_response(&design, &y)?;
    // An exactly constant response has zero scores. Do not turn QR
    // roundoff into apparent uncertainty or a t ratio in that case.
    let constant = rows.iter().all(|&i| columns[0][i] == columns[0][rows[0]]);
    let beta = if constant {
      let mut b = vec![0.; p];
      b[0] = columns[0][rows[0]] / y_scale;
      b
    } else {
      solve_upper_triangular(&qr.r, &qr.qty)?
    };
    let bread = xtx_inverse_from_r(&qr.r)?;
    let mut influence = vec![vec![0.; domain.len()]; p];
    let mut rss = 0.;
    let mut tss = 0.;
    for ((&i, x), &response) in rows.iter().zip(&design).zip(&y) {
      // Both x and residual already include sqrt(w). Undo units only after
      // applying (X'WX)^(-1) to each weighted score.
      let residual = response - sum(x.iter().zip(&beta).map(|(a, b)| a * b));
      for (j, b) in bread.iter().enumerate() {
        let change = residual * sum(b.iter().zip(x).map(|(a, b)| a * b));
        influence[j][i] = finite((change * y_scale) / scales[j])?;
      }
      rss += residual * residual;
      tss += (response - x[0] * mean).powi(2);
    }
    let r_squared = if !constant && tss > 0. {
      Some(finite(1. - rss / tss)?.clamp(0., 1.))
    } else {
      None
    };
    let parameters = beta
      .iter()
      .zip(&scales)
      .map(|(b, s)| (b * y_scale) / s)
      .collect::<Vec<_>>();
    self.regression_report(predictors, counts, &parameters, &influence, r_squared)
  }

  pub(super) fn validate_regression(
    &self,
    predictors: &[String],
    columns: &[Vec<f64>],
    domain: &[bool],
  ) -> Result<(usize, f64, usize), StatsError> {
    self.validate_columns(columns)?;
    let (domain_count, domain_size, domain_psus) = self.domain_summary(domain)?;
    let p = columns.len();
    let mut names = BTreeSet::from(["intercept".to_owned(), "_cons".to_owned()]);
    if p < 2
      || predictors.len() != p - 1
      || predictors
        .iter()
        .any(|n| n.trim().is_empty() || !names.insert(n.to_ascii_lowercase()))
    {
      return Err(invalid(
        "expected distinct numeric predictors excluding intercept and _cons",
      ));
    }
    if domain_count <= p {
      return Err(StatsError::ZeroDegreesOfFreedom {
        observations: domain_count,
        parameters: p,
      });
    }

    Ok((domain_count, domain_size, domain_psus))
  }

  pub(super) fn regression_report(
    &self,
    predictors: &[String],
    (domain_count, domain_size, domain_psus): (usize, f64, usize),
    parameters: &[f64],
    influence: &[Vec<f64>],
    r_squared: Option<f64>,
  ) -> Result<SurveyRegression, StatsError> {
    let covariance_matrix = self.linearized_covariance(influence)?;
    let p = parameters.len();
    let df = self.summary.design_df as f64;
    let t = student_t_quantile(0.975, df);
    let mut coefficients = Vec::with_capacity(p);
    let mut lower = Vec::with_capacity(p);
    let mut upper = Vec::with_capacity(p);
    for (j, name) in std::iter::once("intercept")
      .chain(predictors.iter().map(String::as_str))
      .enumerate()
    {
      let value = finite(parameters[j])?;
      let se = finite(covariance_matrix[j][j].sqrt())?;
      let probability = if se > 0. {
        Some(finite(student_t_pvalue(finite(value / se)?, df))?)
      } else {
        None
      };
      coefficients.push(CoefficientEstimate::new(name, value, Some(se), probability));
      lower.push(finite(value - t * se)?);
      upper.push(finite(value + t * se)?);
    }
    Ok(SurveyRegression {
      summary: self.summary.clone(),
      domain_count,
      domain_size,
      domain_psus,
      coefficients,
      lower,
      upper,
      covariance_matrix,
      r_squared,
      glm: None,
    })
  }
}

impl SurveyRegression {
  pub fn parameter_names(&self) -> Vec<String> {
    self.coefficients.iter().map(|b| b.name.clone()).collect()
  }

  fn parameters(&self) -> Vec<f64> {
    self.coefficients.iter().map(|b| b.value).collect()
  }

  pub fn index_inference(&self, level: Option<f64>) -> Result<LinearIndexInference, StatsError> {
    LinearIndexInference::from_parts(
      self.parameters(),
      self.covariance_matrix.clone(),
      self.summary.design_df,
      level,
    )
  }

  pub fn lincom(
    &self,
    weights: &[f64],
    offset: f64,
    confidence_level: f64,
  ) -> Result<LinearCombinationInferenceResult, StatsError> {
    let fit = self
      .index_inference(Some(confidence_level))?
      .predict(weights)?;
    let estimate = finite(fit.estimate + offset)?;
    let standard_error = fit.standard_error;
    let (lo, hi) = fit
      .interval
      .ok_or_else(|| invalid("missing survey contrast interval"))?;
    let degrees_of_freedom = self.summary.design_df;
    let statistic = (standard_error > 0.)
      .then(|| finite(estimate / standard_error))
      .transpose()?;
    let p_value = statistic
      .map(|t| student_t_pvalue(t, degrees_of_freedom as f64))
      .unwrap_or(f64::NAN);
    Ok(LinearCombinationInferenceResult {
      estimate,
      standard_error,
      statistic,
      p_value,
      ci_lower: finite(lo + offset)?,
      ci_upper: finite(hi + offset)?,
      confidence_level,
      degrees_of_freedom,
    })
  }

  /// Adjusted design-based Wald F, with q restrictions and d = PSUs - strata.
  pub fn test(
    &self,
    r_matrix: &[Vec<f64>],
    r_vector: &[f64],
  ) -> Result<WaldTestResult, StatsError> {
    let d = self.summary.design_df;
    let q = r_matrix.len();
    if q == 0 || q > d || q > self.coefficients.len() {
      return Err(StatsError::IncompatibleHypothesis(
        "survey restrictions must fit the parameter count and design degrees of freedom".into(),
      ));
    }
    let test = wald_chi_square_test(
      &self.parameters(),
      &self.covariance_matrix,
      r_matrix,
      r_vector,
    )?;
    let df_denom = d - q + 1;
    Ok(WaldTestResult {
      f_statistic: test.statistic * (df_denom as f64 / d as f64) / q as f64,
      chi2_statistic: test.statistic,
      df_num: q,
      df_denom,
    })
  }
}
