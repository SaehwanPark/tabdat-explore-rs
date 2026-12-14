//! Affine inference from retained panel count models. Conditional FE only
//! has slopes. Both random-effects models retain the fitted log mixing
//! parameter and its cross-covariances with the mean coefficients.
use crate::{
  ConditionalPoissonResult, GammaPoissonResult, LogitEstimate,
  NormalLinearCombinationInferenceResult, NormalPoissonResult, StatsError, WaldChiSquareTestResult,
  post_estimation::{
    linear_combination_normal_inference, validate_mean_coefficient_names, wald_chi_square_test,
  },
};

#[derive(Debug, Clone, Copy)]
pub enum PanelPoissonInference<'a> {
  Conditional(&'a ConditionalPoissonResult),
  Gamma(&'a GammaPoissonResult),
  Normal(&'a NormalPoissonResult),
}

type Coordinates<'a> = (Vec<f64>, &'a [Vec<f64>]);

impl<'a> PanelPoissonInference<'a> {
  fn terms(self) -> impl Iterator<Item = &'a LogitEstimate> {
    let (mean, extra) = match self {
      Self::Conditional(r) => (&r.coefficients, None),
      Self::Gamma(r) => (&r.coefficients, Some(&r.ln_alpha)),
      Self::Normal(r) => (&r.coefficients, Some(&r.ln_variance)),
    };
    mean.iter().chain(extra)
  }

  /// The actual estimation coordinates, including the fitted intercept name.
  pub fn parameter_names(self) -> Vec<String> {
    self.terms().map(|c| c.name.clone()).collect()
  }

  fn validated(self) -> Result<Coordinates<'a>, StatsError> {
    let names = self.parameter_names();
    let (predictors, matrix, extra) = match self {
      Self::Conditional(r) => (&r.predictor_names, &r.covariance, None),
      Self::Gamma(r) => (
        &r.predictor_names,
        &r.covariance,
        Some(("lnalpha", &r.covariance_parameter_names)),
      ),
      Self::Normal(r) => (
        &r.predictor_names,
        &r.covariance,
        Some(("lnsigma2", &r.covariance_parameter_names)),
      ),
    };
    let invalid = || {
      StatsError::IncompatibleHypothesis(
        "panel Poisson inference needs the fitted parameter order and full covariance".into(),
      )
    };
    let k = names.len();
    if let Some((mix, order)) = extra
      && (order != &names
        || names.last().map(String::as_str) != Some(mix)
        || predictors.iter().any(|p| p == mix)
        || names[0] == mix)
    {
      return Err(invalid());
    }
    let intercept = extra.is_some();
    validate_mean_coefficient_names(&names[..k - usize::from(intercept)], predictors, intercept)?;
    if predictors.is_empty() || matrix.len() != k || matrix.iter().any(|row| row.len() != k) {
      return Err(invalid());
    }
    // An interior fit supplies inverse information on every coordinate.
    // Pairwise correlations in [-1, 1] alone cannot certify that matrix.
    let mut correlation = vec![vec![0.0; k]; k];
    let mut values = Vec::with_capacity(k);
    for (i, term) in self.terms().enumerate() {
      let sd = matrix[i][i].sqrt();
      if !sd.is_finite()
        || sd <= 0.0
        || !term.standard_error.is_finite()
        || (sd - term.standard_error).abs() > 1e-10 * sd
      {
        return Err(invalid());
      }
      correlation[i][i] = 1.0;
      for (j, row) in matrix[..i].iter().enumerate() {
        let other = row[j].sqrt();
        let x = matrix[i][j] / sd / other;
        let y = row[i] / sd / other;
        if !x.is_finite() || !y.is_finite() || (x - y).abs() > 1e-10 {
          return Err(invalid());
        }
        let midpoint = x.midpoint(y);
        correlation[i][j] = midpoint;
        correlation[j][i] = midpoint;
      }
      values.push(term.value);
    }
    crate::matrix::scaled_cholesky(&correlation, "panel Poisson covariance")
      .map_err(|_| invalid())?;
    Ok((values, matrix))
  }

  pub fn lincom(
    self,
    weights: &[f64],
    offset: f64,
    confidence_level: f64,
  ) -> Result<NormalLinearCombinationInferenceResult, StatsError> {
    let (beta, covariance) = self.validated()?;
    linear_combination_normal_inference(&beta, covariance, weights, offset, confidence_level)
  }

  pub fn test(self, r: &[Vec<f64>], null: &[f64]) -> Result<WaldChiSquareTestResult, StatsError> {
    let (beta, covariance) = self.validated()?;
    wald_chi_square_test(&beta, covariance, r, null)
  }
}
