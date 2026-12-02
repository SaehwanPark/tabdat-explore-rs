//! For uncensored durations, the exponential rate likelihood can use the Poisson
//! likelihood for one event per row and the duration as exposure.

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};

use crate::{EstimationProblem, StatsError, bootstrap::draw_index, fit_poisson_with_exposure};

pub const MAX_EXPONENTIAL_BOOTSTRAP_ROWS: usize = 1_000;
const MAX_REPLICATIONS: usize = 2_000;
const MAX_DRAW_ROWS: usize = 500_000;

#[derive(Debug)]
pub struct ExponentialExpectedTimeFit {
  /// Log expected-time coefficients in x, z, intercept order.
  pub coefficients: [f64; 3],
  pub standard_errors: [f64; 3],
  pub normalized_log_likelihood: f64,
  pub duration_log_likelihood: f64,
}

#[derive(Debug)]
pub struct ExponentialBootstrapDraw {
  /// Indices into the original rows, in draw order.
  pub indices: Vec<usize>,
  pub coefficients: [f64; 2],
  pub standard_errors: [f64; 2],
  pub pivots: [f64; 2],
}

#[derive(Debug)]
pub struct ExponentialExpectedTimeBootstrap {
  pub fitted: ExponentialExpectedTimeFit,
  pub draws: Vec<ExponentialBootstrapDraw>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("exponential pairs bootstrap: {message}"))
}

fn fit(rows: &[[f64; 3]]) -> Result<ExponentialExpectedTimeFit, StatsError> {
  let durations: Vec<_> = rows.iter().map(|row| row[0]).collect();
  let design = rows.iter().map(|row| vec![row[1], row[2]]).collect();
  let problem = EstimationProblem::new(
    "events",
    vec!["x".into(), "z".into()],
    vec![1.0; rows.len()],
    design,
  )?;
  let result = fit_poisson_with_exposure(&problem, &durations, "duration", false, None)?;
  let order = [1, 2, 0];
  let coefficients = order.map(|i| -result.coefficients[i].value);
  let standard_errors = order.map(|i| result.coefficients[i].standard_error);
  if standard_errors
    .iter()
    .any(|&error| !error.is_finite() || error <= 0.0)
  {
    return Err(invalid(
      "a coefficient has no positive model-based standard error",
    ));
  }
  Ok(ExponentialExpectedTimeFit {
    coefficients,
    standard_errors,
    normalized_log_likelihood: result.log_likelihood,
    duration_log_likelihood: result.log_likelihood - durations.iter().map(|v| v.ln()).sum::<f64>(),
  })
}

/// Fit log mean duration with an intercept and two covariates, then resample
/// complete independent rows. Each row is `[positive duration, x, z]` and has
/// one observed event at its endpoint. Any failed replicate aborts the run.
pub fn bootstrap_exponential_expected_time(
  rows: &[[f64; 3]],
  replications: usize,
  seed: u64,
) -> Result<ExponentialExpectedTimeBootstrap, StatsError> {
  if !(4..=MAX_EXPONENTIAL_BOOTSTRAP_ROWS).contains(&rows.len()) {
    return Err(invalid("requires 4 through 1000 complete rows"));
  }
  if !(2..=MAX_REPLICATIONS.min(MAX_DRAW_ROWS / rows.len())).contains(&replications) {
    return Err(invalid(
      "requires 2 through 2000 replications and at most 500000 sampled rows",
    ));
  }
  if rows
    .iter()
    .any(|row| row.iter().any(|x| !x.is_finite()) || row[0] <= 0.0)
  {
    return Err(invalid("durations must be positive and all inputs finite"));
  }

  let fitted = fit(rows)?;
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut draws = Vec::with_capacity(replications);
  let mut sample = Vec::with_capacity(rows.len());
  for replication in 1..=replications {
    let indices: Vec<_> = (0..rows.len())
      .map(|_| draw_index(&mut rng, rows.len()))
      .collect();
    sample.clear();
    sample.extend(indices.iter().map(|&i| rows[i]));
    let replicate = fit(&sample).map_err(|error| {
      StatsError::EstimationFailed(format!(
        "exponential pairs bootstrap replicate {replication}: {error}"
      ))
    })?;
    let pivots = std::array::from_fn(|i| {
      (replicate.coefficients[i] - fitted.coefficients[i]) / replicate.standard_errors[i]
    });
    if pivots.iter().any(|value| !value.is_finite()) {
      return Err(invalid("a studentized replicate is not finite"));
    }
    draws.push(ExponentialBootstrapDraw {
      indices,
      coefficients: [replicate.coefficients[0], replicate.coefficients[1]],
      standard_errors: [replicate.standard_errors[0], replicate.standard_errors[1]],
      pivots,
    });
  }
  Ok(ExponentialExpectedTimeBootstrap { fitted, draws })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn exponential_bootstrap_reuses_rates_and_preserves_time_units() {
    let rows: Vec<_> = (0..40)
      .map(|i| {
        let x = f64::from(i % 7);
        let z = f64::from(i % 13);
        [
          (-0.1 * x + 0.2 * z).exp() * (1.0 + f64::from(i % 17) / 10.0),
          x,
          z,
        ]
      })
      .collect();
    let changed: Vec<_> = rows.iter().map(|[y, x, z]| [y * 10.0, *x, *z]).collect();
    let a = bootstrap_exponential_expected_time(&rows, 11, 7).unwrap();
    let b = bootstrap_exponential_expected_time(&changed, 11, 7).unwrap();
    assert!((a.fitted.coefficients[2] + 10.0_f64.ln() - b.fitted.coefficients[2]).abs() < 1e-9);
    assert!((a.fitted.normalized_log_likelihood - b.fitted.normalized_log_likelihood).abs() < 1e-9);
    for (left, right) in a.draws.iter().zip(b.draws) {
      assert_eq!(left.indices, right.indices);
      for i in 0..2 {
        assert!((left.pivots[i] - right.pivots[i]).abs() < 1e-9);
      }
    }
  }

  #[test]
  fn exponential_bootstrap_aborts_at_rank_failure_without_retrying() {
    let rows = [
      [1.0, 0.0, 0.0],
      [2.0, 1.0, 0.0],
      [3.0, 0.0, 1.0],
      [4.0, 2.0, 2.0],
    ];
    let error = bootstrap_exponential_expected_time(&rows, 999, 20001).unwrap_err();
    assert!(
      error
        .to_string()
        .contains("exponential pairs bootstrap replicate")
    );
    assert!(bootstrap_exponential_expected_time(&rows, 0, 20001).is_err());
    let mut invalid = rows;
    invalid[0][0] = 0.0;
    assert!(bootstrap_exponential_expected_time(&invalid, 2, 20001).is_err());
  }
}
