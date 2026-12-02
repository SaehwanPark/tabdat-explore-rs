//! Chapter 8 conditional-moment tests for Poisson counts.

use crate::matrix::qr_decompose_with_response;
use crate::{
  CountProbabilityLaw, EstimationProblem, PoissonResult, StatsError, count_bin_probabilities,
  distributions::chi_square_tail, fit_poisson,
};

pub const MAX_POISSON_MOMENT_ROWS: usize = 10_000;

#[derive(Debug)]
pub struct PoissonMomentRow {
  pub mean: f64,
  pub scores: [f64; 2],
  /// Mean, two variance-mean, three variance-outcome and three cell moments.
  pub moments: [f64; 9],
}

#[derive(Debug)]
pub struct PoissonMomentTest {
  pub df: usize,
  pub with_scores: f64,
  pub with_scores_p: f64,
  pub without_scores: f64,
  pub without_scores_p: f64,
}

#[derive(Debug)]
pub struct PoissonMomentTests {
  pub fit: PoissonResult,
  pub score_sum: [f64; 2],
  pub rows: Vec<PoissonMomentRow>,
  /// A (mean), B and C (variance), D (information), E (grouped counts).
  pub tests: Vec<PoissonMomentTest>,
  pub observed: [usize; 4],
  pub expected: [f64; 4],
  pub pearson_contributions: [f64; 4],
  pub author_observed_tail: f64,
  pub author_expected_tail: f64,
  pub author_pearson: Option<(f64, f64)>,
}

fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("Poisson conditional moments: {message}"))
}

fn projection(
  rows: &[PoissonMomentRow],
  moments: &[usize],
  include_scores: bool,
) -> Result<f64, StatsError> {
  let design: Vec<_> = rows
    .iter()
    .map(|row| {
      let mut columns: Vec<_> = moments.iter().map(|&i| row.moments[i]).collect();
      if include_scores {
        columns.extend(row.scores);
      }
      columns
    })
    .collect();
  let qr = qr_decompose_with_response(&design, &vec![1.0; rows.len()])?;
  let statistic = qr.qty.iter().map(|value| value * value).sum::<f64>();
  if !statistic.is_finite() {
    return Err(failed("auxiliary projection is nonfinite"));
  }
  Ok(statistic)
}

/// Fit y on x with an intercept, then calculate Table 8.1 with and without
/// the estimated scores. Observations are complete independent `[y, x]` rows.
pub fn fit_poisson_moment_tests(source: &[[f64; 2]]) -> Result<PoissonMomentTests, StatsError> {
  if !(6..=MAX_POISSON_MOMENT_ROWS).contains(&source.len()) {
    return Err(StatsError::InvalidEstimation(
      "Poisson conditional moments require 6 through 10000 rows".into(),
    ));
  }
  let problem = EstimationProblem::new(
    "y",
    vec!["x2".into()],
    source.iter().map(|row| row[0]).collect(),
    source.iter().map(|row| vec![row[1]]).collect(),
  )?;
  let fit = fit_poisson(&problem, false)?;
  let mut rows = Vec::with_capacity(source.len());
  let mut score_sum = [0.0; 2];
  let mut observed = [0; 4];
  let mut expected = [0.0; 4];
  for (&[y, x], &mean) in source.iter().zip(&fit.fitted_means) {
    let probability = count_bin_probabilities(CountProbabilityLaw::Poisson, mean, 3)?;
    let cell = y.min(3.0) as usize;
    observed[cell] += 1;
    for (sum, p) in expected.iter_mut().zip(&probability) {
      *sum += p;
    }
    let residual = y - mean;
    let variance_mean = residual.powi(2) - mean;
    let variance_y = residual.powi(2) - y;
    let scores = [residual, residual * x];
    for (sum, value) in score_sum.iter_mut().zip(scores) {
      *sum += value;
    }
    let moments = [
      residual * x * x,
      variance_mean,
      variance_mean * x,
      variance_y,
      variance_y * x,
      variance_y * x * x,
      f64::from(cell == 0) - probability[0],
      f64::from(cell == 1) - probability[1],
      f64::from(cell == 2) - probability[2],
    ];
    if scores
      .iter()
      .chain(&moments)
      .any(|value| !value.is_finite())
    {
      return Err(failed("a row has a nonfinite score or moment"));
    }
    rows.push(PoissonMomentRow {
      mean,
      scores,
      moments,
    });
  }

  let mut tests = Vec::new();
  for selected in [&[0][..], &[1, 2], &[3, 4], &[3, 4, 5], &[6, 7, 8]] {
    let df = selected.len();
    let with_scores = projection(&rows, selected, true)?;
    let without_scores = projection(&rows, selected, false)?;
    tests.push(PoissonMomentTest {
      df,
      with_scores,
      with_scores_p: chi_square_tail(with_scores, df),
      without_scores,
      without_scores_p: chi_square_tail(without_scores, df),
    });
  }

  if expected.iter().any(|&n| n <= 0.0 || !n.is_finite()) {
    return Err(failed(
      "a grouped cell has no positive finite expected count",
    ));
  }
  let pearson_contributions =
    std::array::from_fn(|i| (observed[i] as f64 - expected[i]).powi(2) / expected[i]);
  if pearson_contributions.iter().any(|n| !n.is_finite()) {
    return Err(failed("a grouped cell contribution is not representable"));
  }
  let author_observed_tail = 1.0 - observed[..3].iter().sum::<usize>() as f64;
  let author_expected_tail = 1.0 - expected[..3].iter().sum::<f64>();
  let author_stat = pearson_contributions[..3].iter().sum::<f64>()
    + (author_observed_tail - author_expected_tail).powi(2) / author_expected_tail;
  let author_pearson = (author_stat >= 0.0 && author_stat.is_finite())
    .then(|| (author_stat, chi_square_tail(author_stat, 3)));
  Ok(PoissonMomentTests {
    fit,
    score_sum,
    rows,
    tests,
    observed,
    expected,
    pearson_contributions,
    author_observed_tail,
    author_expected_tail,
    author_pearson,
  })
}
