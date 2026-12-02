//! Four Poisson restrictions and their likelihood-based tests in Chapter 7.

use crate::{
  EstimationProblem, PoissonResult, StatsError,
  distributions::chi_square_tail,
  fit_poisson,
  matrix::{choice_information_inverse, qr_decompose_with_response, xtx_inverse_from_r},
};

pub const MAX_POISSON_LIKELIHOOD_TEST_ROWS: usize = 10_000;

#[derive(Clone, Copy, Debug)]
pub struct PoissonLikelihoodTestValue {
  pub statistic: f64,
  pub p_value: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct PoissonLikelihoodRestrictionTests {
  pub df: usize,
  pub wald: PoissonLikelihoodTestValue,
  pub likelihood_ratio: PoissonLikelihoodTestValue,
  pub score_information: PoissonLikelihoodTestValue,
  pub score_opg: PoissonLikelihoodTestValue,
}

#[derive(Debug)]
pub struct PoissonLikelihoodTestFit {
  /// Intercept, x2, x3, x4 in the full parameterization.
  pub coefficients: [f64; 4],
  pub log_likelihood: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct PoissonLikelihoodScoreRow {
  pub mean: f64,
  /// Per-observation score in the full parameterization.
  pub score: [f64; 4],
}

#[derive(Debug)]
pub struct PoissonLikelihoodTests {
  /// Full, A (x3 excluded), B (x3 and x4 excluded), C (x3=x4).
  pub fits: [PoissonLikelihoodTestFit; 4],
  /// Full-fit model-based covariance in intercept, x2, x3, x4 order.
  pub covariance: [[f64; 4]; 4],
  /// A, B, C, D (coefficient ratio equals one).
  pub tests: [PoissonLikelihoodRestrictionTests; 4],
  /// A, B and C restricted means and scores, each in input order.
  pub restricted_rows: [Vec<PoissonLikelihoodScoreRow>; 3],
}

fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("Poisson likelihood tests: {message}"))
}

fn fit(
  response: &[f64],
  names: &[&str],
  design: Vec<Vec<f64>>,
) -> Result<PoissonResult, StatsError> {
  let problem = EstimationProblem::new(
    "y",
    names.iter().map(|name| (*name).into()).collect(),
    response.to_vec(),
    design,
  )?;
  fit_poisson(&problem, false)
}

fn test_value(statistic: f64, df: usize) -> Result<PoissonLikelihoodTestValue, StatsError> {
  let p_value = chi_square_tail(statistic, df);
  if !statistic.is_finite() || statistic < 0.0 || !p_value.is_finite() {
    return Err(failed(
      "test statistic or chi-square tail is unrepresentable",
    ));
  }
  Ok(PoissonLikelihoodTestValue { statistic, p_value })
}

fn variance(covariance: &[[f64; 4]; 4], j: [f64; 4]) -> f64 {
  (0..4)
    .map(|i| (0..4).map(|k| j[i] * covariance[i][k] * j[k]).sum::<f64>())
    .sum()
}

fn scalar_wald(
  contrast: f64,
  j: [f64; 4],
  covariance: &[[f64; 4]; 4],
) -> Result<PoissonLikelihoodTestValue, StatsError> {
  let variance = variance(covariance, j);
  if variance <= 0.0 || !variance.is_finite() {
    return Err(failed("Wald contrast has no positive finite variance"));
  }
  test_value((contrast / variance.sqrt()).powi(2), 1)
}

fn restricted_tests(
  rows: &[[f64; 4]],
  unrestricted_ll: f64,
  restricted: &PoissonResult,
  wald: PoissonLikelihoodTestValue,
  df: usize,
) -> Result<
  (
    PoissonLikelihoodRestrictionTests,
    Vec<PoissonLikelihoodScoreRow>,
  ),
  StatsError,
> {
  let mut diagnostic = Vec::with_capacity(rows.len());
  let mut weighted = Vec::with_capacity(rows.len());
  let mut scores = Vec::with_capacity(rows.len());
  let mut total_score = [0.0; 4];
  for (&[y, x2, x3, x4], &mean) in rows.iter().zip(&restricted.fitted_means) {
    let design = [1.0, x2, x3, x4];
    let score = design.map(|x| (y - mean) * x);
    weighted.push(design.map(|x| mean.sqrt() * x).to_vec());
    scores.push(score.to_vec());
    for (sum, value) in total_score.iter_mut().zip(score) {
      *sum += value;
    }
    diagnostic.push(PoissonLikelihoodScoreRow { mean, score });
  }

  // Take the inverse information from QR of sqrt(mu) X, without forming X'WX.
  let information_qr = qr_decompose_with_response(&weighted, &vec![0.0; rows.len()])?;
  let information_inverse = xtx_inverse_from_r(&information_qr.r)?;
  let information_score = (0..4)
    .map(|i| {
      (0..4)
        .map(|j| total_score[i] * information_inverse[i][j] * total_score[j])
        .sum::<f64>()
    })
    .sum();
  // The squared projection of 1 onto the score columns is N times uncentered R².
  let opg_qr = qr_decompose_with_response(&scores, &vec![1.0; rows.len()])?;
  let opg_score = opg_qr.qty.iter().map(|score| score * score).sum();
  let lr = 2.0 * (unrestricted_ll - restricted.log_likelihood);
  if lr < -1e-10 * (1.0 + unrestricted_ll.abs()) {
    return Err(failed("restricted likelihood exceeds the full likelihood"));
  }
  Ok((
    PoissonLikelihoodRestrictionTests {
      df,
      wald,
      likelihood_ratio: test_value(lr.max(0.0), df)?,
      score_information: test_value(information_score, df)?,
      score_opg: test_value(opg_score, df)?,
    },
    diagnostic,
  ))
}

/// Test exclusion, joint exclusion, equality and the equivalent ratio null
/// in a Poisson regression with an intercept and three numerical predictors.
///
/// Rows are `[count, x2, x3, x4]`. Cases use a common complete IID sample, model-
/// based covariance and chi-square reference degrees of freedom 1, 2, 1, 1.
pub fn fit_poisson_likelihood_tests(
  rows: &[[f64; 4]],
) -> Result<PoissonLikelihoodTests, StatsError> {
  if !(5..=MAX_POISSON_LIKELIHOOD_TEST_ROWS).contains(&rows.len()) {
    return Err(StatsError::InvalidEstimation(
      "Poisson likelihood tests require 5 through 10000 complete rows".into(),
    ));
  }
  let response: Vec<_> = rows.iter().map(|row| row[0]).collect();
  let full = fit(
    &response,
    &["x2", "x3", "x4"],
    rows.iter().map(|r| r[1..].to_vec()).collect(),
  )?;
  let a = fit(
    &response,
    &["x2", "x4"],
    rows.iter().map(|r| vec![r[1], r[3]]).collect(),
  )?;
  let b = fit(
    &response,
    &["x2"],
    rows.iter().map(|r| vec![r[1]]).collect(),
  )?;
  let c = fit(
    &response,
    &["x2", "x3_plus_x4"],
    rows.iter().map(|r| vec![r[1], r[2] + r[3]]).collect(),
  )?;

  let coefficients = std::array::from_fn(|i| full.coefficients[i].value);
  let covariance = std::array::from_fn(|i| std::array::from_fn(|j| full.covariance[i][j]));
  let [_, _, b3, b4] = coefficients;
  let scale = 1.0_f64.max(b3.abs()).max(b4.abs());
  if b4.abs() <= 1e-12 * scale || c.coefficients[2].value.abs() <= 1e-12 * scale {
    return Err(failed(
      "the ratio restriction requires an identified nonzero denominator in both fits",
    ));
  }

  let a_wald = scalar_wald(b3, [0.0, 0.0, 1.0, 0.0], &covariance)?;
  let v = &covariance;
  let variance_scale = v[2][2].max(v[3][3]);
  let restricted_covariance = vec![
    vec![v[2][2] / variance_scale, v[2][3] / variance_scale],
    vec![v[3][2] / variance_scale, v[3][3] / variance_scale],
  ];
  let inverse = choice_information_inverse(&restricted_covariance)?;
  let h = [b3 / variance_scale.sqrt(), b4 / variance_scale.sqrt()];
  let b_stat = (0..2)
    .map(|i| (0..2).map(|j| h[i] * inverse[i][j] * h[j]).sum::<f64>())
    .sum();
  let b_wald = test_value(b_stat, 2)?;
  let c_wald = scalar_wald(b3 - b4, [0.0, 0.0, 1.0, -1.0], &covariance)?;
  // Multiply both the ratio contrast and its derivative by b4 before forming
  // the Wald statistic. The common factor cancels from the quadratic form.
  let d_wald = scalar_wald(b3 - b4, [0.0, 0.0, 1.0, -b3 / b4], &covariance)?;

  let (a_tests, a_rows) = restricted_tests(rows, full.log_likelihood, &a, a_wald, 1)?;
  let (b_tests, b_rows) = restricted_tests(rows, full.log_likelihood, &b, b_wald, 2)?;
  let (c_tests, c_rows) = restricted_tests(rows, full.log_likelihood, &c, c_wald, 1)?;
  let d_tests = PoissonLikelihoodRestrictionTests {
    wald: d_wald,
    ..c_tests
  };

  let av = &a.coefficients;
  let bv = &b.coefficients;
  let cv = &c.coefficients;
  let fits = [
    PoissonLikelihoodTestFit {
      coefficients,
      log_likelihood: full.log_likelihood,
    },
    PoissonLikelihoodTestFit {
      coefficients: [av[0].value, av[1].value, 0.0, av[2].value],
      log_likelihood: a.log_likelihood,
    },
    PoissonLikelihoodTestFit {
      coefficients: [bv[0].value, bv[1].value, 0.0, 0.0],
      log_likelihood: b.log_likelihood,
    },
    PoissonLikelihoodTestFit {
      coefficients: [cv[0].value, cv[1].value, cv[2].value, cv[2].value],
      log_likelihood: c.log_likelihood,
    },
  ];
  Ok(PoissonLikelihoodTests {
    fits,
    covariance,
    tests: [a_tests, b_tests, c_tests, d_tests],
    restricted_rows: [a_rows, b_rows, c_rows],
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn poisson_likelihood_tests_preserve_all_tests_under_common_regressor_scaling() {
    let data: Vec<_> = (0..48)
      .map(|i| {
        [
          f64::from(1 + (i * 7 + i / 6) % 8),
          f64::from(i) / 12.0,
          f64::from(i % 6) / 5.0,
          f64::from(i % 7) / 6.0,
        ]
      })
      .collect();
    let scaled: Vec<_> = data
      .iter()
      .map(|&[y, x2, x3, x4]| [y, x2, 2.0 * x3, 2.0 * x4])
      .collect();
    let left = fit_poisson_likelihood_tests(&data).unwrap();
    let right = fit_poisson_likelihood_tests(&scaled).unwrap();
    for (a, b) in left.tests.iter().zip(right.tests) {
      assert_eq!(a.df, b.df);
      assert!((a.wald.statistic - b.wald.statistic).abs() < 1e-9);
      assert!((a.likelihood_ratio.statistic - b.likelihood_ratio.statistic).abs() < 1e-9);
      assert!((a.score_information.statistic - b.score_information.statistic).abs() < 1e-9);
      assert!((a.score_opg.statistic - b.score_opg.statistic).abs() < 1e-9);
    }
    assert_ne!(left.tests[2].wald.statistic, left.tests[3].wald.statistic);
    assert_eq!(
      left.tests[2].likelihood_ratio.statistic,
      left.tests[3].likelihood_ratio.statistic
    );
  }

  #[test]
  fn poisson_likelihood_tests_reject_unidentified_ratio() {
    let data: Vec<_> = (0..16)
      .map(|i| {
        [
          1.0,
          f64::from(i % 2),
          f64::from((i / 2) % 2),
          f64::from((i / 4) % 2),
        ]
      })
      .collect();
    let error = fit_poisson_likelihood_tests(&data).unwrap_err();
    assert!(error.to_string().contains("nonzero denominator"), "{error}");
  }
}
