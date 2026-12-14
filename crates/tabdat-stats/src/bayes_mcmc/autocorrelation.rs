use super::*;

/// Chain-centered lag products divided by the common lag-zero sum of
/// squares. Preserve the reference convention [1, 0, ...] for a constant
/// chain. Callers must not treat this as evidence of good mixing.
pub fn posterior_chain_acf(draws: &[f64]) -> Result<Vec<f64>, StatsError> {
  if !(2..=100_000).contains(&draws.len()) || draws.iter().any(|v| !v.is_finite()) {
    return Err(invalid("requires 2..100000 finite draws per chain"));
  }
  let last = 30.min(draws.len() - 1);
  let mut acf = vec![0.; last + 1];
  acf[0] = 1.;
  // Remove a common offset before averaging. Summing an identical decimal
  // repeatedly can otherwise leave all residuals equal and nonzero.
  let origin = draws[0];
  let mut z = draws.iter().map(|v| v - origin).collect::<Vec<_>>();
  let scale = z.iter().map(|v| v.abs()).fold(0., f64::max);
  if scale == 0. {
    return Ok(acf);
  }
  if scale.is_finite() {
    for v in &mut z {
      *v /= scale;
    }
  } else {
    // Opposite-sign finite extremes may not have a representable difference.
    let bound = draws.iter().map(|v| v.abs()).fold(0., f64::max);
    for (v, draw) in z.iter_mut().zip(draws) {
      *v = draw / bound;
    }
  }
  let center = mean(&z);
  for v in &mut z {
    *v -= center;
  }
  let denom = dot(&z, &z);
  for (lag, value) in acf.iter_mut().enumerate().skip(1) {
    *value = dot(&z[..z.len() - lag], &z[lag..]) / denom;
  }
  Ok(acf)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn posterior_autocorrelations_are_chain_centered_and_scale_invariant() {
    // Centering [1, 3, 3, 1] gives [-1,1,1,-1] with lag sums 4,-1,-2,1.
    for scale in [1., 1e-180, 1e180] {
      let x = [1., 3., 3., 1.].map(|v| v * scale);
      let result = posterior_chain_acf(&x).unwrap();
      for (v, t) in result.into_iter().zip([1., -0.25, -0.5, 0.25]) {
        assert!((v - t).abs() < 1e-14);
      }
    }
    assert_eq!(posterior_chain_acf(&[1., 1., 1.]).unwrap(), [1., 0., 0.]);
    assert_eq!(posterior_chain_acf(&[0.1; 3]).unwrap(), [1., 0., 0.]);
    assert_eq!(
      posterior_chain_acf(&[-f64::MAX, f64::MAX]).unwrap(),
      [1., -0.5]
    );
    assert_eq!(posterior_chain_acf(&[0.; 100]).unwrap().len(), 31);
    assert!(posterior_chain_acf(&[1.]).is_err());
    assert!(posterior_chain_acf(&[0., f64::NAN]).is_err());
  }
}
