use super::*;
use crate::{CountProbabilityLaw, count_point_probabilities, nb2::softplus};

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroInflatedPrediction {
  pub xb: f64,
  pub count_mean: f64,
  pub structural_zero_probability: f64,
  pub mean: f64,
  pub variance: f64,
  pub zero_probability: f64,
  count_weight: f64,
  law: CountProbabilityLaw,
}

impl ZeroInflatedPrediction {
  pub(super) fn new(xb: f64, zg: f64, alpha: Option<f64>) -> Result<Self, StatsError> {
    let mu = xb.exp();
    let pi = (-softplus(-zg)).exp();
    // The count weight alone can underflow even when the mean and
    // mixture variance remain representable after multiplication by mu.
    let log_q = -softplus(zg);
    let q = log_q.exp();
    let log_mean = xb + log_q;
    let mean = log_mean.exp();
    let log_extra = match alpha {
      None => -softplus(-zg),
      Some(a) => (pi + a).ln(),
    };
    let variance = (log_mean + softplus(xb + log_extra)).exp();
    let (law, log_p0) = match alpha {
      Some(a) if a.is_finite() && a > 0.0 => (
        CountProbabilityLaw::Nb2 { alpha: a },
        -softplus(xb + a.ln()) / a,
      ),
      Some(_) => return Err(failed("invalid NB2 dispersion")),
      None => (CountProbabilityLaw::Poisson, -mu),
    };
    if !xb.is_finite()
      || !zg.is_finite()
      || [mu, mean, variance]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
    {
      return Err(failed("nonpositive or unrepresentable prediction moments"));
    }
    Ok(Self {
      xb,
      count_mean: mu,
      structural_zero_probability: pi,
      mean,
      variance,
      zero_probability: (pi + q * log_p0.exp()).min(1.0),
      count_weight: q,
      law,
    })
  }

  /// Unconditional mass at k and cumulative probability through k.
  pub fn probabilities(&self, k: usize) -> Result<(f64, f64), StatsError> {
    if k == 0 {
      return Ok((self.zero_probability, self.zero_probability));
    }
    let (pmf, cdf) = count_point_probabilities(self.law, self.count_mean, k)?;
    Ok((
      self.count_weight * pmf,
      (self.structural_zero_probability + self.count_weight * cdf).min(1.0),
    ))
  }
}

/// Predict from the two current predictor rows without intercept columns.
pub fn zero_inflated_predict_row(
  fit: &ZeroInflatedResult,
  x: &[f64],
  z: &[f64],
) -> Result<ZeroInflatedPrediction, StatsError> {
  if fit.is_hurdle() {
    return Err(invalid("requires a zero-inflated fit"));
  }
  let (xb, zg) = indexes(fit, x, z)?;
  ZeroInflatedPrediction::new(xb, zg, fit.alpha)
}

pub(super) fn indexes(
  fit: &TwoPartCountResult,
  x: &[f64],
  z: &[f64],
) -> Result<(f64, f64), StatsError> {
  let c = usize::from(fit.include_intercept);
  let k = x.len() + c;
  if x.len() != fit.predictors.len()
    || z.len() != fit.gate_predictors().len()
    || fit.inflate_predictors.is_empty() == fit.positive_predictors.is_empty()
    || fit.coefficients.len() != k + z.len() + c + usize::from(fit.law == ZeroInflatedLaw::Nb2)
    || (fit.law == ZeroInflatedLaw::Nb2) != fit.alpha.is_some()
    || x.iter().chain(z).any(|v| !v.is_finite())
  {
    return Err(invalid(
      "predictors must match both retained equations and be finite",
    ));
  }
  let index = |start: usize, row: &[f64]| {
    let coefficients = &fit.coefficients[start..];
    sum(
      std::iter::repeat_n(1.0, c)
        .chain(row.iter().copied())
        .zip(coefficients)
        .map(|(x, b)| x * b.value),
    )
  };
  Ok((index(0, x), index(k, z)))
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn zero_rounded_count_weight_can_have_representable_mixture_moments() {
    for alpha in [None, Some(2.0)] {
      let p = ZeroInflatedPrediction::new(500.0, 800.0, alpha).unwrap();
      assert_eq!(p.count_weight, 0.0);
      assert_eq!(p.structural_zero_probability, 1.0);
      assert_eq!(p.zero_probability, 1.0);
      assert!((p.mean.ln() + 300.0).abs() < 1e-12);
      assert!((p.variance.ln() - 200.0 - (1.0 + alpha.unwrap_or(0.0)).ln()).abs() < 1e-12);
      assert!(ZeroInflatedPrediction::new(0.0, 1000.0, alpha).is_err());
      assert!(ZeroInflatedPrediction::new(500.0, 0.0, alpha).is_err());
    }
  }
}
