//! Logit probability of crossing the hurdle times a zero-truncated
//! Poisson or NB2 law. Work in log space for both tails of the gate.
use super::*;
use crate::{MAX_COUNT_POINT_CUTOFF, nb2::softplus};

#[derive(Debug, Clone, PartialEq)]
pub struct HurdlePrediction {
  pub xb: f64,
  pub positive_probability: f64,
  pub positive_mean: f64,
  pub mean: f64,
  pub variance: f64,
  pub zero_probability: f64,
  log_weight: f64,
  log_f0: f64,
  log_rate: f64,
  alpha: f64,
}

impl HurdlePrediction {
  pub(super) fn new(xb: f64, zg: f64, dispersion: Option<f64>) -> Result<Self, StatsError> {
    let mu = xb.exp();
    let alpha = dispersion.unwrap_or(0.);
    let (log_f0, log_rate) = match dispersion {
      None => (-mu, xb),
      Some(a) if a.is_finite() && a > 0. => {
        let ratio = softplus(xb + a.ln());
        (-ratio / a, xb - ratio)
      }
      _ => return Err(failed("invalid NB2 dispersion")),
    };
    let positive_mass = -log_f0.exp_m1();
    if !xb.is_finite() || !zg.is_finite() || !mu.is_finite() || mu <= 0. || positive_mass <= 0. {
      return Err(failed("unrepresentable positive count normalization"));
    }
    let log_p = -softplus(-zg);
    let log_q = -softplus(zg);
    let positive_probability = log_p.exp();
    let zero_probability = log_q.exp();
    let positive_mean = (mu / positive_mass).max(1.);
    let mean = (log_p + positive_mean.ln()).exp();
    // Var(Y|Y>0)/E(Y|Y>0) = 1 + alpha*mu - mu*f0/(1-f0).
    // Direct subtraction loses the entire variance for very small mu.
    let scale = (1. + alpha) * mu;
    let ratio = if scale < 1e-5 {
      scale * (0.5 - (1. - alpha) * mu / 12.)
    } else {
      1. + alpha * mu - positive_mean * log_f0.exp()
    };
    let variance = mean * (ratio + (log_q + positive_mean.ln()).exp());
    if [positive_mean, mean, variance]
      .iter()
      .any(|v| !v.is_finite() || *v <= 0.)
    {
      return Err(failed("nonpositive or unrepresentable hurdle moments"));
    }
    Ok(Self {
      xb,
      positive_probability,
      positive_mean,
      mean,
      variance,
      zero_probability,
      log_weight: log_p - positive_mass.ln(),
      log_f0,
      log_rate,
      alpha,
    })
  }

  /// Unconditional probability at k and cumulative probability through k.
  /// Sum the positive mass directly to avoid subtracting two almost equal
  /// untruncated CDFs when the underlying zero mass is close to one.
  pub fn probabilities(&self, k: usize) -> Result<(f64, f64), StatsError> {
    if k > MAX_COUNT_POINT_CUTOFF {
      return Err(invalid("count cutoff exceeds 100000"));
    }
    if k == 0 {
      return Ok((self.zero_probability, self.zero_probability));
    }
    let mut log_mass = self.log_f0 + self.log_weight;
    let mut delta = 0.;
    let mut cdf = self.zero_probability;
    let mut correction = 0.;
    let mut pmf = 0.;
    for j in 1..=k {
      let j = j as f64;
      let step = self.log_rate + (self.alpha * (j - 1.)).ln_1p() - j.ln();
      add_compensated(&mut log_mass, &mut delta, step);
      pmf = log_mass.exp();
      add_compensated(&mut cdf, &mut correction, pmf);
    }
    if !pmf.is_finite() || !cdf.is_finite() || cdf > 1. + 1e-8 {
      return Err(failed("invalid hurdle probability"));
    }
    Ok((pmf.min(1.), cdf.min(1.)))
  }
}

/// Predict from both current predictor rows, without intercept columns.
pub fn hurdle_predict_row(
  fit: &TwoPartCountResult,
  x: &[f64],
  z: &[f64],
) -> Result<HurdlePrediction, StatsError> {
  if !fit.is_hurdle() {
    return Err(invalid("requires a hurdle fit"));
  }
  let (xb, zg) = prediction::indexes(fit, x, z)?;
  HurdlePrediction::new(xb, zg, fit.alpha)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn hurdle_tiny_means_preserve_the_positive_mass_and_conditional_variance() {
    for alpha in [None, Some(2.)] {
      let p = HurdlePrediction::new(-50., 100., alpha).unwrap();
      assert_eq!(p.positive_mean, 1.);
      let expected = (-50_f64).exp() * (1. + alpha.unwrap_or(0.)) / 2.;
      assert!((p.variance / expected - 1.).abs() < 1e-10);
      assert!((p.probabilities(1).unwrap().0 - 1.).abs() < 1e-12);
      assert!((p.probabilities(2).unwrap().0 / expected - 1.).abs() < 1e-10);
      assert!(p.probabilities(100_001).is_err());
      for (xb, zg) in [(1000., 0.), (-1000., 0.), (0., -1000.)] {
        assert!(HurdlePrediction::new(xb, zg, alpha).is_err());
      }
    }
  }
}
