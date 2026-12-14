//! Binary links for probability-weighted Fisher scoring. Evaluate both tails
//! explicitly so that nearly certain observations retain small, nonzero scores.
use super::{SurveyGlm, finite, invalid};
use crate::{
  LinearIndexPrediction, StatsError,
  distributions::{log_normal_upper, normal_cdf, normal_pdf, normal_quantile, upper_mills_spacing},
};

fn logistic(eta: f64) -> f64 {
  let small = (-eta.abs()).exp();
  if eta < 0. {
    small / (1. + small)
  } else {
    1. / (1. + small)
  }
}

impl SurveyGlm {
  pub(super) fn intercept(self, mean: f64) -> Result<f64, StatsError> {
    if !(0. < mean && mean < 1.) {
      return Err(invalid(
        "survey binary fit requires both 0 and 1 in the estimation domain",
      ));
    }
    Ok(match self {
      Self::Logit | Self::Logistic => mean.ln() - (-mean).ln_1p(),
      Self::Probit => normal_quantile(mean),
    })
  }

  /// Log probability, score with respect to eta, expected information.
  /// In particular the probit bread uses the final GLM working weights.
  pub(super) fn evaluate(self, y: f64, eta: f64) -> (f64, f64, f64) {
    let sign = 2. * y - 1.;
    let z = sign * eta;
    let a = z.abs();
    match self {
      Self::Logit | Self::Logistic => {
        let e = (-a).exp();
        let q = if z < 0. { 1. } else { e } / (1. + e);
        (z.min(0.) - e.ln_1p(), sign * q, e / (1. + e).powi(2))
      }
      Self::Probit => {
        let small = normal_cdf(-a);
        let density = normal_pdf(a);
        let mills = if a > 8. {
          a + upper_mills_spacing(a)
        } else {
          density / small
        };
        let info = density * mills / (1. - small);
        if z < 0. {
          let log_p = if a > 8. {
            log_normal_upper(a)
          } else {
            small.ln()
          };
          (log_p, sign * mills, info)
        } else {
          ((-small).ln_1p(), sign * density / (1. - small), info)
        }
      }
    }
  }

  /// Transform link-scale t limits monotonically. The SE uses the derivative
  /// at the estimate and holds the row's covariates fixed.
  pub fn probability(
    self,
    index: LinearIndexPrediction,
  ) -> Result<LinearIndexPrediction, StatsError> {
    let inv = |x| match self {
      Self::Logit | Self::Logistic => logistic(x),
      Self::Probit => normal_cdf(x),
    };
    let eta = finite(index.estimate)?;
    let derivative = match self {
      Self::Logit | Self::Logistic => logistic(eta) * logistic(-eta),
      Self::Probit => normal_pdf(eta),
    };
    let interval = if let Some((lo, hi)) = index.interval {
      Some((finite(inv(finite(lo)?))?, finite(inv(finite(hi)?))?))
    } else {
      None
    };
    Ok(LinearIndexPrediction {
      estimate: finite(inv(eta))?,
      standard_error: finite(derivative * index.standard_error)?,
      interval,
    })
  }
}
