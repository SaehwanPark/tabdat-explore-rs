//! Marginal skewness and kurtosis tests with the optional Royston adjustment.
//! See Stata [R] sktest, Methods and formulas, for the transformations.
use crate::{
  StatsError,
  distributions::{log_normal_upper, normal_cdf},
  matrix::add_compensated,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkTestStatistics {
  pub observation_count: usize,
  pub skewness: f64,
  pub kurtosis: f64,
  pub skewness_z: f64,
  pub kurtosis_z: f64,
  pub skewness_p: f64,
  pub kurtosis_p: f64,
  pub raw_chi_squared: f64,
  pub chi_squared: f64,
  pub p_value: f64,
  pub log_p_value: f64,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

// A symmetric origin keeps opposite extrema finite without subtracting
// the full range. Normalize before accumulating any powers.
fn moments(xs: &[f64]) -> Result<(f64, f64), StatsError> {
  let low = xs.iter().copied().fold(f64::INFINITY, f64::min);
  let high = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
  let origin = low.midpoint(high);
  let diff = |x: f64| x - origin;
  let scale = xs.iter().map(|&x| diff(x).abs()).fold(0., f64::max);
  if scale == 0. {
    return Err(invalid("requires a nonconstant sample"));
  }
  let n = xs.len() as f64;
  let (mut sum, mut correction) = (0., 0.);
  for &x in xs {
    add_compensated(&mut sum, &mut correction, diff(x) / scale);
  }
  let mean = sum / n;
  let (mut sums, mut errors) = ([0.; 3], [0.; 3]);
  for &x in xs {
    let d = diff(x) / scale - mean;
    let square = d * d;
    for (j, power) in [square, square * d, square * square]
      .into_iter()
      .enumerate()
    {
      add_compensated(&mut sums[j], &mut errors[j], power);
    }
  }
  let [m2, m3, m4] = sums.map(|x| x / n);
  Ok((m3 / (m2 * m2.sqrt()), m4 / (m2 * m2)))
}

fn royston(raw: f64, n: f64) -> f64 {
  // zc satisfies Pr(Z >= zc) = exp(-K²/2). Invert in logs to avoid
  // cancellation near zero and underflow in the far tail.
  let target = -raw / 2.;
  if target > log_normal_upper(-1.) {
    return raw;
  }
  let (mut low, mut high) = (-1., raw.sqrt());
  for _ in 0..80 {
    let mid = (low + high) / 2.;
    if mid == low || mid == high {
      break;
    }
    if log_normal_upper(mid) > target {
      low = mid;
    } else {
      high = mid;
    }
  }
  let zc = (low + high) / 2.;
  let t = 0.55 * n.powf(0.2) - 0.21;
  let l = n.ln();
  let a = (-5. + 3.46 * l) * (-1.37 * l).exp();
  let b = 1. + (0.854 - 0.148 * l) * (-0.55 * l).exp();
  let adjustment = 2.13 / (1. - 2.37 * l) * (zc - t).max(0.);
  -2. * log_normal_upper(a + b * zc + adjustment)
}

/// D'Agostino skewness and Anscombe–Glynn kurtosis transformations.
/// Moments use divisor n. Kurtosis includes the normal baseline of 3.
pub fn sktest(xs: &[f64], adjust: bool) -> Result<SkTestStatistics, StatsError> {
  if !(8..=100_000).contains(&xs.len()) || xs.iter().any(|x| !x.is_finite()) {
    return Err(invalid(
      "requires 8 to 100000 finite observations for each variable",
    ));
  }
  let n = xs.len() as f64;
  let (skewness, kurtosis) = moments(xs)?;
  let y = skewness * ((n + 1.) * (n + 3.) / (6. * (n - 2.))).sqrt();
  let beta = 3. * (n * n + 27. * n - 70.) * (n + 1.) * (n + 3.)
    / ((n - 2.) * (n + 5.) * (n + 7.) * (n + 9.));
  let w2 = (2. * (beta - 1.)).sqrt() - 1.;
  let skewness_z = (y * ((w2 - 1.) / 2.).sqrt()).asinh() / (0.5 * w2.ln()).sqrt();

  let expected = 3. * (n - 1.) / (n + 1.);
  let variance = 24. * n * (n - 2.) * (n - 3.) / ((n + 1.).powi(2) * (n + 3.) * (n + 5.));
  let x = (kurtosis - expected) / variance.sqrt();
  let root = 6. * (n * n - 5. * n + 2.) / ((n + 7.) * (n + 9.))
    * (6. * (n + 3.) * (n + 5.) / (n * (n - 2.) * (n - 3.))).sqrt();
  let a = 6. + 8. / root * (2. / root + (1. + 4. / root.powi(2)).sqrt());
  let denominator = 1. + x * (2. / (a - 4.)).sqrt();
  if denominator.abs() <= 64. * f64::EPSILON {
    return Err(invalid("unresolved kurtosis transformation"));
  }
  let v = 2. / (9. * a);
  let kurtosis_z = (1. - v - ((1. - 2. / a) / denominator).cbrt()) / v.sqrt();
  let raw_chi_squared = skewness_z.powi(2) + kurtosis_z.powi(2);
  let chi_squared = if adjust {
    royston(raw_chi_squared, n)
  } else {
    raw_chi_squared
  };
  let log_p_value = -chi_squared / 2.;
  let skewness_p = 2. * normal_cdf(-skewness_z.abs());
  let kurtosis_p = 2. * normal_cdf(-kurtosis_z.abs());
  if ![raw_chi_squared, chi_squared, skewness_p, kurtosis_p]
    .iter()
    .all(|x| x.is_finite())
  {
    return Err(StatsError::EstimationFailed(
      "normality test is not finite".into(),
    ));
  }
  Ok(SkTestStatistics {
    observation_count: xs.len(),
    skewness,
    kurtosis,
    skewness_z,
    kurtosis_z,
    skewness_p,
    kurtosis_p,
    raw_chi_squared,
    chi_squared,
    p_value: log_p_value.exp(),
    log_p_value,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  const X: [f64; 10] = [-2., 1., 3., 5., 7., 0., -7., 6., 3., 10.];
  #[test]
  fn sktest_matches_r_component_and_joint_probabilities() {
    let r = sktest(&X, true).unwrap();
    assert!((r.skewness_z + 0.822804910779111).abs() < 1e-13);
    assert!((r.kurtosis_z - 0.5566727882728754).abs() < 1e-13);
    assert!((r.chi_squared - 1.099_174_170_018_444).abs() < 1e-13);
    assert!((r.p_value - 0.5771880907975119).abs() < 1e-13);
    let raw = sktest(&X, false).unwrap();
    assert_eq!(r.raw_chi_squared, raw.chi_squared);
    assert!((raw.chi_squared - 0.9868925144057183).abs() < 1e-13);
    assert_eq!(raw.skewness_p, r.skewness_p);
    assert_eq!(raw.kurtosis_p, r.kurtosis_p);
    assert_eq!(royston(0.01, 10.), 0.01);
  }

  #[test]
  fn sktest_preserves_symmetric_samples_sign_and_opposite_extremes() {
    let r = sktest(&[1., 2., 3., 4., 5., 6., 7., 8.], true).unwrap();
    assert_eq!(r.skewness_p, 1.);
    assert!((r.chi_squared - 0.7075127940001807).abs() < 1e-13);
    let mut wide = vec![f64::MAX; 100];
    wide.extend(vec![-f64::MAX; 100]);
    let r = sktest(&wide, true).unwrap();
    assert_eq!(r.kurtosis, 1.);
    assert!((r.kurtosis_z - 32.83579315794398).abs() < 2e-12);
    let reversed = sktest(&X.map(|x| -x * 1e-306), true).unwrap();
    assert!((reversed.skewness_z - 0.822804910779111).abs() < 1e-13);
  }

  #[test]
  fn sktest_log_probability_survives_joint_underflow() {
    let mut x = vec![0.; 2001];
    x[9] = 1.;
    let r = sktest(&x, true).unwrap();
    // R qnorm and pnorm with log.p=TRUE. Use a relative bound here
    // because a few ulps in W² propagate through the small log W.
    assert!(
      (r.log_p_value / (-2347.463415604658) - 1.).abs() < 5e-12,
      "{r:?}"
    );
    assert_eq!(r.p_value, 0.);
  }

  #[test]
  fn sktest_rejects_nonfinite_short_constant_and_oversized_samples() {
    for xs in [
      vec![0.; 7],
      vec![1.; 8],
      vec![f64::NAN; 10],
      vec![0.; 100001],
    ] {
      assert!(sktest(&xs, true).is_err());
    }
  }
}
