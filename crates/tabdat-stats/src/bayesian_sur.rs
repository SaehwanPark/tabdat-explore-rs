//! Two normal SUR equations with one distinct predictor and an intercept each.

use crate::{
  StatsError,
  gaussian_imputation::{Variates, cholesky},
};

pub const BAYESIAN_SUR_PRIOR_PRECISION_DF: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct BayesianSurRow {
  pub x1: f64,
  pub x2: f64,
  pub y1: f64,
  pub y2: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct BayesianSurOptions {
  /// Marginal variance of every coefficient under the independent zero-mean normal prior.
  pub prior_variance: f64,
  pub burn: usize,
  pub retained: usize,
  /// Base seed for the separated coefficient and precision innovation streams.
  pub seed: u64,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("Bayesian SUR: {message}"))
}

fn gram(rows: &[BayesianSurRow]) -> [[f64; 5]; 5] {
  let mut gram = [[0.0; 5]; 5];
  for row in rows {
    let data = [1.0, row.x1, row.x2, row.y1, row.y2];
    for (i, left) in data.into_iter().enumerate() {
      for (right, entry) in data[..=i].iter().zip(&mut gram[i]) {
        *entry += left * right;
      }
    }
  }
  std::array::from_fn(|i| std::array::from_fn(|j| gram[i.max(j)][i.min(j)]))
}

fn draw_coefficients(
  cross: &[[f64; 5]; 5],
  precision: &[[f64; 2]; 2],
  prior_precision: f64,
  noise: [f64; 4],
) -> Result<[f64; 4], StatsError> {
  let regressors = [0, 1, 0, 2];
  let information: [[f64; 4]; 4] = std::array::from_fn(|i| {
    std::array::from_fn(|j| {
      let data = precision[i / 2][j / 2] * cross[regressors[i]][regressors[j]];
      if i == j { data + prior_precision } else { data }
    })
  });
  let rhs: [f64; 4] = std::array::from_fn(|i| {
    precision[i / 2][0] * cross[regressors[i]][3] + precision[i / 2][1] * cross[regressors[i]][4]
  });
  let lower = cholesky(&information)
    .map_err(|_| invalid("coefficient conditional precision could not be factored"))?;
  // If Q = L L', solve L u = rhs, then L' beta = u + z.
  let mut forward = [0.0; 4];
  for (i, coefficients) in lower.iter().enumerate() {
    forward[i] = (rhs[i]
      - coefficients[..i]
        .iter()
        .zip(&forward[..i])
        .map(|(a, b)| a * b)
        .sum::<f64>())
      / coefficients[i];
  }
  let mut beta = [0.0; 4];
  for i in (0..4).rev() {
    let correction: f64 = lower[i + 1..]
      .iter()
      .zip(&beta[i + 1..])
      .map(|(row, value)| row[i] * value)
      .sum();
    beta[i] = (forward[i] + noise[i] - correction) / lower[i][i];
  }
  if beta.iter().any(|value| !value.is_finite()) {
    return Err(invalid("nonfinite coefficient draw"));
  }
  Ok(beta)
}

// For Z = [1, x1, x2, y1, y2] and any draw, E = Z A(beta). Orthogonal
// rotations preserve E'E. Reduce Z once to five rows and form residuals
// from those rows to avoid subtracting large, nearly equal sums of squares.
// Use incremental Givens rotations so short or rank-deficient samples are
// valid under a proper prior. A zero pivot requires no division or jitter.
fn residual_factor(rows: &[BayesianSurRow]) -> [[f64; 5]; 5] {
  let mut r = [[0.0_f64; 5]; 5];
  for row in rows {
    let mut next = [1., row.x1, row.x2, row.y1, row.y2];
    for (j, target) in r.iter_mut().enumerate() {
      if next[j] == 0. {
        continue;
      }
      let norm = target[j].hypot(next[j]);
      let (c, s) = (target[j] / norm, next[j] / norm);
      target[j] = norm;
      for (x, y) in target[j + 1..].iter_mut().zip(&mut next[j + 1..]) {
        (*x, *y) = (c * *x + s * *y, c * *y - s * *x);
      }
    }
  }
  r
}

fn posterior_scale(
  factor: &[[f64; 5]; 5],
  [intercept1, slope1, intercept2, slope2]: [f64; 4],
) -> [f64; 3] {
  let mut scale = [1.0, 0.0, 1.0];
  for &[one, x1, x2, y1, y2] in factor {
    let e1 = y1 - (intercept1 * one + slope1 * x1);
    let e2 = y2 - (intercept2 * one + slope2 * x2);
    scale[0] += e1 * e1;
    scale[1] += e1 * e2;
    scale[2] += e2 * e2;
  }
  scale
}

struct CovarianceDraw {
  precision: [[f64; 2]; 2],
  covariance: [f64; 3],
}

fn draw_covariance(
  [s11, s12, s22]: [f64; 3],
  [a11, a21, a22]: [f64; 3],
) -> Result<CovarianceDraw, StatsError> {
  // Reverse elimination gives the lower Cholesky factor of S^-1 directly.
  let root22 = s22.sqrt();
  let scaled12 = s12 / root22;
  let schur = s11 - scaled12 * scaled12;
  if !schur.is_finite() || schur <= 64.0 * f64::EPSILON * s11.abs() || !root22.is_finite() {
    return Err(invalid("residual posterior scale has unresolved precision"));
  }
  let c11 = 1.0 / schur.sqrt();
  let c21 = -(scaled12 / root22) * c11;
  let c22 = 1.0 / root22;
  // Precision = T T' where T = chol(S^-1)_lower times the Bartlett factor.
  let t11 = c11 * a11;
  let t21 = c21 * a11 + c22 * a21;
  let t22 = c22 * a22;
  let precision11 = t11 * t11;
  let precision12 = t11 * t21;
  let precision22 = t21 * t21 + t22 * t22;
  let inv11 = 1.0 / t11;
  let inv22 = 1.0 / t22;
  let inv21 = -(t21 * inv11) * inv22;
  let covariance = [inv11 * inv11 + inv21 * inv21, inv21 * inv22, inv22 * inv22];
  let precision = [[precision11, precision12], [precision12, precision22]];
  let [s11, s12, s22] = covariance;
  if cholesky(&precision).is_err() || cholesky(&[[s11, s12], [s12, s22]]).is_err() {
    return Err(invalid("nonrepresentable covariance draw"));
  }
  Ok(CovarianceDraw {
    precision,
    covariance,
  })
}

/// Gibbs draws with a normal coefficient prior independent of covariance and
/// a Wishart(5, I) prior on precision. The initial precision is I.
/// Every row is a complete pair of observations. Nonfinite entries fail.
/// Output order is the two intercept/slope pairs, followed by Sigma11, Sigma12, Sigma22.
pub fn sample_bayesian_sur(
  rows: &[BayesianSurRow],
  options: BayesianSurOptions,
) -> Result<Vec<[f64; 7]>, StatsError> {
  if rows.is_empty()
    || rows.len() > 10_000
    || options.burn > 10_000
    || !(20..=100_000).contains(&options.retained)
  {
    return Err(invalid(
      "requires 1–10,000 rows, at most 10,000 burn-in sweeps and 20–100,000 retained draws",
    ));
  }
  let prior_precision = 1.0 / options.prior_variance;
  if !options.prior_variance.is_finite() || !prior_precision.is_finite() || prior_precision <= 0.0 {
    return Err(invalid(
      "prior variance must be positive with representable precision",
    ));
  }
  if rows.iter().any(|row| {
    [row.x1, row.x2, row.y1, row.y2]
      .iter()
      .any(|value| !value.is_finite())
  }) {
    return Err(invalid("requires complete finite rows"));
  }
  let cross = gram(rows);
  if cross.iter().flatten().any(|value| !value.is_finite()) {
    return Err(invalid("nonrepresentable cross-products"));
  }
  let factor = residual_factor(rows);
  let stream = |role| Variates::new(options.seed.wrapping_add(role));
  let mut coefficients = stream(30_000);
  let mut first_diagonal = stream(40_000);
  let mut off_diagonal = stream(50_000);
  let mut second_diagonal = stream(60_000);
  let df = rows.len() + BAYESIAN_SUR_PRIOR_PRECISION_DF;
  let mut precision = [[1.0, 0.0], [0.0, 1.0]];
  let mut draws = Vec::with_capacity(options.retained);

  let chi_square_failure = |_| invalid("chi-square sampler exhausted its rejection bound");
  for sweep in 0..options.burn + options.retained {
    let beta = draw_coefficients(
      &cross,
      &precision,
      prior_precision,
      std::array::from_fn(|_| coefficients.normal()),
    )?;
    let bartlett = [
      first_diagonal
        .chi_square(df)
        .map_err(chi_square_failure)?
        .sqrt(),
      off_diagonal.normal(),
      second_diagonal
        .chi_square(df - 1)
        .map_err(chi_square_failure)?
        .sqrt(),
    ];
    let covariance = draw_covariance(posterior_scale(&factor, beta), bartlett)?;
    precision = covariance.precision;
    if sweep >= options.burn {
      let [s11, s12, s22] = covariance.covariance;
      draws.push([beta[0], beta[1], beta[2], beta[3], s11, s12, s22]);
    }
  }
  Ok(draws)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn data(size: usize) -> Vec<BayesianSurRow> {
    (0..size)
      .map(|i| {
        let x1 = (i % 13) as f64 / 4. - 1.;
        let x2 = (i % 7) as f64 / 3. + 0.5;
        let u = (i % 17) as f64 / 5. - 1.5;
        BayesianSurRow {
          x1,
          x2,
          y1: 2. + 1.5 * x1 + u,
          y2: -1. - 0.5 * x2 - 0.75 * u + (i % 5) as f64 / 4.,
        }
      })
      .collect()
  }

  #[test]
  fn bayesian_sur_factor_preserves_raw_residual_products_for_each_equation() {
    let data = data(10_000);
    for n in [1, 2, 3, 4, 5, 17, 1000, 10_000] {
      let rows = &data[..n];
      let factor = residual_factor(rows);
      for beta in [[0.; 4], [2., 1.5, -1., -0.5], [-1.5, 3., 0.5, 1.]] {
        let [a, b, c, d] = beta;
        let mut expected = [1., 0., 1.];
        for row in rows {
          let x = row.y1 - (a + b * row.x1);
          let y = row.y2 - (c + d * row.x2);
          expected[0] += x * x;
          expected[1] += x * y;
          expected[2] += y * y;
        }
        let scale = posterior_scale(&factor, beta);
        for (x, y) in scale.into_iter().zip(expected) {
          // Ten thousand rotations versus direct row-order summation.
          assert!((x - y).abs() < 2e-12 * (1. + y.abs()), "n={n}: {x} vs {y}");
        }
      }
    }
  }

  #[test]
  fn bayesian_sur_nearly_exact_fit_keeps_the_unit_prior_scale() {
    let mut rows = data(1000);
    let beta = [1e6, 1e5, -1e7, 5e5];
    for row in &mut rows {
      row.y1 = beta[0] + beta[1] * row.x1;
      row.y2 = beta[2] + beta[3] * row.x2;
    }
    let actual = posterior_scale(&residual_factor(&rows), beta);
    for (x, y) in actual.into_iter().zip([1., 0., 1.]) {
      // The direct residuals vanish. Factorization roundoff enters squared.
      assert!((x - y).abs() < 1e-10, "{x} vs {y}");
    }
  }

  #[test]
  fn bayesian_sur_longer_chain_preserves_prefix_and_burn_in() {
    let rows = data(100);
    let options = BayesianSurOptions {
      burn: 5,
      retained: 25,
      prior_variance: 0.1,
      seed: 10101,
    };
    let draws = sample_bayesian_sur(&rows, options).unwrap();
    let longer = sample_bayesian_sur(
      &rows,
      BayesianSurOptions {
        burn: 0,
        retained: 50,
        ..options
      },
    )
    .unwrap();
    assert_eq!(draws, &longer[5..30]);
    let other = sample_bayesian_sur(
      &rows,
      BayesianSurOptions {
        prior_variance: 1.,
        ..options
      },
    )
    .unwrap();
    assert_ne!(draws, other);
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
      assert!(
        sample_bayesian_sur(
          &rows,
          BayesianSurOptions {
            prior_variance: bad,
            ..options
          }
        )
        .is_err()
      );
    }
  }

  #[test]
  fn bayesian_sur_retains_the_lower_bartlett_orientation() {
    let result = draw_covariance([1.0, 0.0, 1.0], [2.0, 1.0, 3.0]).unwrap();
    assert_eq!(result.precision, [[4.0, 2.0], [2.0, 10.0]]);
    let expected = [10.0 / 36.0, -2.0 / 36.0, 4.0 / 36.0];
    for (value, reference) in result.covariance.into_iter().zip(expected) {
      assert!((value - reference).abs() <= f64::EPSILON);
    }
  }

  #[test]
  fn bayesian_sur_accepts_proper_prior_for_constant_predictors() {
    let row = BayesianSurRow {
      x1: 1.0,
      x2: 1.0,
      y1: 1.0,
      y2: 2.0,
    };
    let options = BayesianSurOptions {
      prior_variance: 10.0,
      burn: 0,
      retained: 20,
      seed: 0,
    };
    let draws = sample_bayesian_sur(&[row], options).unwrap();
    assert_eq!(draws.len(), options.retained);
    assert!(draws.iter().all(|draw| draw[4] * draw[6] > draw[5].powi(2)));
    assert!(
      sample_bayesian_sur(
        &[BayesianSurRow {
          x1: f64::NAN,
          ..row
        }],
        options
      )
      .is_err()
    );
  }
}
