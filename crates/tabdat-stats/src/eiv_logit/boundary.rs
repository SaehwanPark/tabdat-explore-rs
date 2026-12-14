//! At infinite slope, conditional success becomes a threshold probability
//! for the latent regressor. Check both orientations before claiming a
//! finite interior fit. Thresholds outside (0,1) imply a constant outcome.
use super::{StatsError, failed};
use crate::distributions::log_normal_upper;

fn log_mass(left: f64, right: f64) -> f64 {
  // Reflect the interval to subtract two upper tails on the smaller side.
  let (a, b) = if left + right < 0. {
    (-right, -left)
  } else {
    (left, right)
  };
  let x = log_normal_upper(a);
  x + (-(log_normal_upper(b) - x).exp_m1()).ln()
}

pub(super) fn threshold_limit(w: &[f64], y: &[f64], sd: f64) -> Result<f64, StatsError> {
  // The Gaussian mass on either side of a moving threshold, within
  // fixed truncation limits, is log concave in that threshold. Golden
  // section search therefore suffices for each orientation.
  let normalizers = w
    .iter()
    .map(|a| log_mass(-a / sd, (1. - a) / sd))
    .collect::<Vec<_>>();
  let mut best = f64::NEG_INFINITY;
  for j in 0..2 {
    let (mut l, mut h) = (0., 1.);
    let eval = |t: f64| -> Result<f64, StatsError> {
      let mut ll = 0.;
      for ((&v, &event), &norm) in w.iter().zip(y).zip(&normalizers) {
        let c = (t - v) / sd;
        let mass = if (event == 1.) == (j == 0) {
          log_mass(c, (1. - v) / sd)
        } else {
          log_mass(-v / sd, c)
        };
        ll += mass - norm;
      }
      if !ll.is_finite() {
        return Err(failed("cannot resolve the infinite-slope likelihood"));
      }
      Ok(ll)
    };
    let golden = 0.5 * (5_f64.sqrt() - 1.);
    let (mut a, mut b) = (1. - golden, golden);
    let (mut fa, mut fb) = (eval(a)?, eval(b)?);
    for _ in 0..45 {
      if fa < fb {
        l = a;
        (a, fa) = (b, fb);
        b = l + golden * (h - l);
        fb = eval(b)?;
      } else {
        h = b;
        (b, fb) = (a, fa);
        a = h - golden * (h - l);
        fa = eval(a)?;
      }
    }
    best = best.max(fa).max(fb);
  }
  Ok(best)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn symmetric_threshold_equals_independent_coin_tosses() {
    for s in [0.002, 0.1, 3.] {
      let limit = threshold_limit(&[0.5; 4], &[0., 1., 1., 0.], s).unwrap();
      assert!((limit + 4. * 2_f64.ln()).abs() < 1e-10);
    }
    assert!(log_mass(44., 44.1).is_finite());
    assert_eq!(log_mass(44., 44.1), log_mass(-44.1, -44.));
  }
}
