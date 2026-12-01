use serde::{Deserialize, Serialize};

use crate::{
  MAX_GAUSSIAN_IMPUTATIONS, StatsError,
  gaussian_imputation::{cholesky, mean_and_scatter},
  matrix::add_compensated,
};

type Matrix = [[f64; 3]; 3];

pub struct ImputationFitMoments {
  pub estimates: [f64; 3],
  pub covariance: Matrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImputationD1Reference {
  FLargeCompleteDf,
  #[serde(rename = "chi_square_2_infinite_df")]
  ChiSquareTwoInfiniteDf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImputationD1Test {
  /// D1 on the F scale. Its chi-square limit is twice this value.
  pub statistic: f64,
  pub numerator_df: usize,
  pub denominator_df: Option<f64>,
  pub relative_increase: f64,
  pub p_value: f64,
  pub reference: ImputationD1Reference,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PooledImputationMoments {
  pub pooled_estimates: [f64; 3],
  pub within_covariance: Matrix,
  pub between_covariance: Matrix,
  pub total_covariance: Matrix,
  pub d1: ImputationD1Test,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("joint imputation pooling: {message}"))
}

fn whitened_slope_norm_squared(slopes: [f64; 2], lower: &[[f64; 2]; 2]) -> f64 {
  let first = slopes[0] / lower[0][0];
  let second = (slopes[1] - lower[1][0] * first) / lower[1][1];
  first * first + second * second
}

/// Pool intercept and two slopes in that order. D1 tests both slopes at zero
/// with the large-complete-data reference of Li, Raghunathan and Rubin (1991).
pub fn pool_imputation_moments(
  fits: &[ImputationFitMoments],
) -> Result<PooledImputationMoments, StatsError> {
  if !(2..=MAX_GAUSSIAN_IMPUTATIONS).contains(&fits.len()) {
    return Err(invalid("requires 2 through 100 complete-data fits"));
  }
  let m = fits.len() as f64;
  let mut within = [[0.0; 3]; 3];
  let mut correction = [[0.0; 3]; 3];
  let mut estimates = Vec::with_capacity(fits.len());
  for fit in fits {
    if fit
      .estimates
      .iter()
      .chain(fit.covariance.iter().flatten())
      .any(|x| !x.is_finite())
    {
      return Err(invalid("complete-data moments must be finite"));
    }
    for (i, row) in fit.covariance.iter().enumerate() {
      for (j, value) in row.iter().enumerate().take(i + 1) {
        let mirror = fit.covariance[j][i];
        let scale = value.abs().max(mirror.abs());
        if (value - mirror).abs() > 64.0 * f64::EPSILON * scale {
          return Err(invalid("complete-data covariance must be symmetric"));
        }
        add_compensated(&mut within[i][j], &mut correction[i][j], value / m);
      }
    }
    cholesky(&fit.covariance)
      .map_err(|_| invalid("complete-data covariance must be positive definite"))?;
    estimates.push(fit.estimates);
  }
  let (pooled_estimates, scatter) = mean_and_scatter(&estimates);
  let within_covariance =
    std::array::from_fn(|i| std::array::from_fn(|j| within[i.max(j)][i.min(j)]));
  let between_covariance = scatter.map(|row| row.map(|value| value / (m - 1.0)));
  let inflation = 1.0 + 1.0 / m;
  let total_covariance = std::array::from_fn(|i| {
    std::array::from_fn(|j| within_covariance[i][j] + inflation * between_covariance[i][j])
  });
  cholesky(&total_covariance).map_err(|_| invalid("total covariance is unresolved"))?;
  let lower = cholesky(&[
    [within_covariance[1][1], within_covariance[1][2]],
    [within_covariance[2][1], within_covariance[2][2]],
  ])
  .map_err(|_| invalid("within-imputation slope covariance is unresolved"))?;

  // The trace of B times inverse within covariance is the mean squared norm
  // of whitened centered slopes, retaining nonnegativity by construction.
  let trace: f64 = estimates
    .iter()
    .map(|point| {
      whitened_slope_norm_squared(
        [
          point[1] - pooled_estimates[1],
          point[2] - pooled_estimates[2],
        ],
        &lower,
      ) / (m - 1.0)
    })
    .sum();
  let relative_increase = inflation * (trace / 2.0);
  let statistic = (whitened_slope_norm_squared([pooled_estimates[1], pooled_estimates[2]], &lower)
    / 2.0)
    / (1.0 + relative_increase);
  if !statistic.is_finite() || !relative_increase.is_finite() {
    return Err(invalid("D1 statistic or relative increase is nonfinite"));
  }

  let a = 2.0 * (m - 1.0);
  // Evaluate inverse DF so the zero-between limit does not divide by r.
  let inverse_df = if a > 4.0 {
    let fraction = relative_increase / (relative_increase + (1.0 - 2.0 / a));
    let square = fraction * fraction;
    square / (a - 4.0 + 4.0 * square)
  } else {
    let fraction = relative_increase / (1.0 + relative_increase);
    fraction * fraction / (0.75 * a)
  };
  let df = 1.0 / inverse_df;
  let denominator_df = df.is_finite().then_some(df);
  // With numerator DF 2 the F upper tail has a closed form. log1p keeps
  // precision as the denominator DF grows and the tail tends to exp(-D1).
  let quotient = statistic * (2.0 * inverse_df);
  let p_value = if !df.is_finite() || quotient == 0.0 {
    (-statistic).exp()
  } else {
    (-statistic * (quotient.ln_1p() / quotient)).exp()
  };
  let reference = if denominator_df.is_some() {
    ImputationD1Reference::FLargeCompleteDf
  } else {
    ImputationD1Reference::ChiSquareTwoInfiniteDf
  };
  Ok(PooledImputationMoments {
    pooled_estimates,
    within_covariance,
    between_covariance,
    total_covariance,
    d1: ImputationD1Test {
      statistic,
      numerator_df: 2,
      denominator_df,
      relative_increase,
      p_value,
      reference,
    },
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  const COVARIANCE: Matrix = [[1.0, 0.1, -0.2], [0.1, 2.0, 0.5], [-0.2, 0.5, 3.0]];

  fn fit(estimates: [f64; 3]) -> ImputationFitMoments {
    ImputationFitMoments {
      estimates,
      covariance: COVARIANCE,
    }
  }

  #[test]
  fn two_imputation_reference_agrees_with_r() {
    let pooled = pool_imputation_moments(&[fit([1.0, 1.0, 2.0]), fit([2.0, 3.0, 4.0])]).unwrap();
    assert_eq!(pooled.pooled_estimates, [1.5, 2.0, 3.0]);
    assert_eq!(pooled.within_covariance, COVARIANCE);
    assert_eq!(
      pooled.between_covariance,
      [[0.5, 1.0, 1.0], [1.0, 2.0, 2.0], [1.0, 2.0, 2.0]]
    );
    let expected_total = [[1.75, 1.6, 1.3], [1.6, 5.0, 3.5], [1.3, 3.5, 6.0]];
    for (actual, expected) in pooled
      .total_covariance
      .iter()
      .flatten()
      .zip(expected_total.iter().flatten())
    {
      assert!((actual - expected).abs() < 1e-13);
    }
    let d1 = pooled.d1;
    assert_eq!(d1.reference, ImputationD1Reference::FLargeCompleteDf);
    for (actual, expected) in [
      (d1.relative_increase, 1.0434782608695652),
      (d1.statistic, 1.0212765957446808),
      (d1.denominator_df.unwrap(), 5.752604166666668),
      (d1.p_value, 0.4172939043435066),
    ] {
      assert!((actual - expected).abs() < 1e-13, "{actual} vs {expected}");
    }
  }

  #[test]
  fn slope_test_uses_chi_square_limit_when_only_intercepts_vary() {
    let pooled = pool_imputation_moments(&[fit([1.0, 1.0, 2.0]), fit([2.0, 1.0, 2.0])]).unwrap();
    let d1 = pooled.d1;
    assert_eq!(d1.reference, ImputationD1Reference::ChiSquareTwoInfiniteDf);
    assert_eq!(d1.relative_increase, 0.0);
    assert_eq!(d1.denominator_df, None);
    assert_eq!(pooled.between_covariance[0][0], 0.5);
    // The slopes' complete-data quadratic form is 36/23.
    assert!((d1.statistic - 18.0 / 23.0).abs() < 1e-13);
    assert!((d1.p_value - (-18.0_f64 / 23.0).exp()).abs() < 1e-13);
  }

  #[test]
  fn unresolved_complete_data_covariance_fails() {
    let mut fit_with_invalid_covariance = fit([2.0, 3.0, 4.0]);
    fit_with_invalid_covariance.covariance[2][2] = 0.0;
    let error =
      pool_imputation_moments(&[fit([1.0, 1.0, 2.0]), fit_with_invalid_covariance]).unwrap_err();
    assert!(error.to_string().contains("positive definite"));
  }
}
