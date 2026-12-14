//! Score and auxiliary F tests of constant variance in an OLS design.
use crate::{
  StatsError,
  distributions::chi_square_tail,
  f_distribution_survival_probability,
  matrix::{add_compensated, qr_decompose_with_response, solve_upper_triangular},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HetMethod {
  Normal,
  Iid,
  Fstat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HetTestStatistics {
  pub method: HetMethod,
  pub observation_count: usize,
  pub df_numerator: usize,
  pub df_denominator: Option<usize>,
  pub explained_sum_squares: f64,
  pub auxiliary_r_squared: Option<f64>,
  pub statistic: f64,
  pub p_value: f64,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

fn sum(xs: impl Iterator<Item = f64>) -> f64 {
  let (mut s, mut c) = (0., 0.);
  for x in xs {
    add_compensated(&mut s, &mut c, x);
  }
  s
}

/// Algebraically equivalent to regressing e² / (RSS/n) on a constant
/// and the directions. Center and scale every direction before QR.
/// None uses the fitted values. Otherwise use the supplied row-major X,
/// excluding its constant. The caller enforces the estimation assumptions.
pub fn hettest(
  residuals: &[f64],
  fitted: &[f64],
  rhs: Option<&[Vec<f64>]>,
  method: HetMethod,
) -> Result<HetTestStatistics, StatsError> {
  let n = residuals.len();
  if !(3..=100_000).contains(&n)
    || fitted.len() != n
    || residuals.iter().chain(fitted).any(|x| !x.is_finite())
  {
    return Err(invalid(
      "requires 3 to 100000 finite aligned residuals and fitted values",
    ));
  }
  let q = if let Some(rows) = rhs {
    if rows.len() != n {
      return Err(invalid("predictor rows do not match the fit"));
    }
    let width = rows[0].len();
    if !(1..=64).contains(&width)
      || rows
        .iter()
        .any(|r| r.len() != width || r.iter().any(|x| !x.is_finite()))
    {
      return Err(invalid("requires 1 to 64 aligned finite predictor columns"));
    }
    width
  } else {
    1
  };
  if n <= q + 1 || n * (q + 1) * (q + 1) > 200_000_000 {
    return Err(invalid(
      "insufficient residual degrees of freedom or auxiliary QR work limit exceeded",
    ));
  }
  let scale = residuals.iter().map(|x| x.abs()).fold(0., f64::max);
  let fit_scale = fitted.iter().map(|x| x.abs()).fold(0., f64::max);
  if scale <= 64. * f64::EPSILON * fit_scale {
    return Err(invalid("requires a fit with positive residual variance"));
  }
  // Scaling cancels in the ratio and prevents overflow of individual squares.
  let mut y = residuals
    .iter()
    .map(|x| (x / scale).powi(2))
    .collect::<Vec<_>>();
  let variance = sum(y.iter().copied()) / n as f64;
  for x in &mut y {
    *x = (*x - variance) / variance;
  }
  let mut z = vec![vec![1.; q + 1]; n];
  for j in 0..q {
    let value = |i: usize| rhs.map_or(fitted[i], |x| x[i][j]);
    let max = (0..n).map(|i| value(i).abs()).fold(0., f64::max);
    if max == 0. {
      return Err(invalid("constant auxiliary direction"));
    }
    let mean = sum((0..n).map(|i| value(i) / max)) / n as f64;
    let mut largest = 0.0_f64;
    for (i, row) in z.iter_mut().enumerate() {
      let x = value(i) / max - mean;
      largest = largest.max(x.abs());
      row[j + 1] = x;
    }
    if largest <= 64. * f64::EPSILON {
      return Err(invalid("constant or unresolved auxiliary direction"));
    }
    for row in &mut z {
      row[j + 1] /= largest;
    }
  }
  let qr = qr_decompose_with_response(&z, &y)?;
  // Q's first column spans the constant. The remaining coordinates give
  // the model sum of squares directly, even when R² is close to zero.
  let explained = sum(qr.qty[1..].iter().map(|x| x * x));
  let beta = solve_upper_triangular(&qr.r, &qr.qty)?;
  let residual = sum(z.iter().zip(&y).map(|(row, y)| {
    let fit = sum(row.iter().zip(&beta).map(|(x, b)| x * b));
    (y - fit).powi(2)
  }));
  let total = explained + residual;
  let r2 = (total > 0.).then(|| explained / total);
  let df = n - q - 1;
  let (statistic, denominator) = match method {
    HetMethod::Normal => (0.5 * explained, None),
    HetMethod::Iid => (
      n as f64 * r2.ok_or_else(|| invalid("no variation in squared residuals"))?,
      None,
    ),
    HetMethod::Fstat => {
      if residual <= total * (64. * f64::EPSILON).powi(2) {
        return Err(invalid(
          "the auxiliary F test requires positive unexplained variation",
        ));
      }
      (explained / q as f64 / (residual / df as f64), Some(df))
    }
  };
  let p_value = if denominator.is_some() {
    f_distribution_survival_probability(statistic, q as f64, df as f64)
  } else {
    chi_square_tail(statistic, q)
  };
  if !statistic.is_finite() || !p_value.is_finite() || !total.is_finite() {
    return Err(StatsError::EstimationFailed(
      "nonfinite auxiliary test".into(),
    ));
  }
  Ok(HetTestStatistics {
    method,
    observation_count: n,
    df_numerator: q,
    df_denominator: denominator,
    explained_sum_squares: explained,
    auxiliary_r_squared: r2,
    statistic,
    p_value,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  const E: [f64; 10] = [-2., 1., 3., 5., 7., 0., -7., 6., 3., 10.];
  const FIT: [f64; 10] = [-3., -2., -1., 0., 1., 2., 3., 4., 5., 6.];

  #[test]
  fn hettest_auxiliary_score_and_f_match_r_lm() {
    // lm(I(e^2 / mean(e^2)) ~ Z) and pchisq / pf. Different Householder
    // implementations and tail algorithms, small well-conditioned designs.
    let rows = FIT
      .iter()
      .zip([1., 2., 4., 1., 5., 8., 6., 3., -2., 4.])
      .map(|(&x, z)| vec![x, z])
      .collect::<Vec<_>>();
    for (directions, q, r2, values, p) in [
      (
        None,
        1,
        0.3934775483448051,
        [2.214090505172444, 3.934775483448052, 5.189948662523645],
        [
          0.13675563421906156,
          0.04729745361299513,
          0.05222223714307707,
        ],
      ),
      (
        Some(rows.as_slice()),
        2,
        0.4298854529330083,
        [2.418957075580486, 4.298854529330083, 2.639117161640729],
        [0.2983528185925356, 0.11655089147516699, 0.13991601559038905],
      ),
    ] {
      for (j, method) in [HetMethod::Normal, HetMethod::Iid, HetMethod::Fstat]
        .into_iter()
        .enumerate()
      {
        let result = hettest(&E, &FIT, directions, method).unwrap();
        assert_eq!(result.df_numerator, q);
        assert_eq!(result.df_denominator, (j == 2).then_some(9 - q));
        assert!((result.auxiliary_r_squared.unwrap() - r2).abs() < 1e-14);
        assert!((result.statistic - values[j]).abs() < 1e-13);
        assert!((result.p_value - p[j]).abs() < 2e-13);
      }
    }
  }

  #[test]
  fn hettest_handles_extreme_units_and_equal_squared_errors() {
    for factor in [-1e306, 1e-306] {
      let t = hettest(
        &E.map(|x| x * factor),
        &FIT.map(|x| x * factor),
        None,
        HetMethod::Normal,
      )
      .unwrap();
      assert!((t.statistic - 2.214090505172444).abs() < 1e-13);
    }
    let t = hettest(&[1.; 10], &FIT, None, HetMethod::Normal).unwrap();
    assert_eq!(
      (t.statistic, t.p_value, t.auxiliary_r_squared),
      (0., 1., None)
    );
    for method in [HetMethod::Iid, HetMethod::Fstat] {
      assert!(hettest(&[1.; 10], &FIT, None, method).is_err());
    }
    assert!(hettest(&[0., 1., 0., 1.], &[0., 1., 0., 1.], None, HetMethod::Fstat).is_err());
  }

  #[test]
  fn hettest_rejects_invalid_zero_and_rank_deficient_inputs() {
    for (e, f) in [
      (&[][..], &[][..]),
      (&E[..], &FIT[..9]),
      (&E, &[1.; 10]),
      (&E, &[f64::NAN; 10]),
      (&[f64::INFINITY; 10], &FIT),
      (&[0.; 10], &FIT),
    ] {
      assert!(hettest(e, f, None, HetMethod::Normal).is_err());
    }
    for x in [
      vec![],
      vec![vec![]; 10],
      vec![vec![0.]; 10],
      vec![vec![1.; 10]; 10],
      vec![vec![1.; 65]; 10],
      vec![vec![f64::NAN]; 10],
      FIT.iter().map(|&x| vec![x, x]).collect(),
    ] {
      assert!(hettest(&E, &FIT, Some(&x), HetMethod::Normal).is_err());
    }
  }
}
