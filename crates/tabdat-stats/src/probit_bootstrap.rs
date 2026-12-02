//! Studentized pairs and bias-adjusted intervals for a two-parameter probit fit.

use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};

use crate::{
  EstimationProblem, MAX_BOOTSTRAP_REPLICATIONS, StatsError, bootstrap::draw_index,
  fit_binary_probit, normal_cdf, normal_quantile, student_t_quantile,
};

pub const MAX_PROBIT_BOOTSTRAP_ROWS: usize = 500;
const MAX_REFIT_ROWS: usize = 500_000;
const LOWER_TAIL: f64 = 0.025;
const UPPER_TAIL: f64 = 0.975;

#[derive(Debug)]
pub struct ProbitPairsDraw {
  /// Original sample indices, in draw order.
  pub indices: Vec<usize>,
  /// Intercept, slope, and slope model-based standard error.
  pub estimates: [f64; 3],
  pub pivot: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct ProbitPairsInterval {
  pub estimate: f64,
  pub bootstrap_mean: f64,
  pub bootstrap_se: f64,
  pub bias_correction: f64,
  pub acceleration: f64,
  pub normal: [f64; 2],
  pub percentile: [f64; 2],
  pub bc_probabilities: [f64; 2],
  pub bc: [f64; 2],
  pub bca_probabilities: [f64; 2],
  pub bca: [f64; 2],
}

#[derive(Debug)]
pub struct ProbitPairsBootstrap {
  /// Intercept, slope, and slope model-based standard error.
  pub baseline: [f64; 3],
  pub draws: Vec<ProbitPairsDraw>,
  /// Delete-one refits, in omitted-row order and the baseline parameter order.
  pub jackknife: Vec<[f64; 3]>,
  pub intervals: [ProbitPairsInterval; 3],
  /// 2.5 and 97.5 empirical percentiles of the centered, studentized slope.
  pub pivot_critical: [f64; 2],
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("probit pairs bootstrap: {message}"))
}

fn fit(rows: &[[f64; 2]]) -> Result<[f64; 3], StatsError> {
  let problem = EstimationProblem::new(
    "y",
    vec!["x".into()],
    rows.iter().map(|row| row[0]).collect(),
    rows.iter().map(|row| vec![row[1]]).collect(),
  )?;
  let fitted = fit_binary_probit(&problem)?;
  let estimates = [
    fitted.coefficients[0].value,
    fitted.coefficients[1].value,
    fitted.coefficients[1].standard_error,
  ];
  if estimates[2] <= 0.0 || estimates.iter().any(|value| !value.is_finite()) {
    return Err(invalid(
      "an estimated slope lacks a finite positive standard error",
    ));
  }
  Ok(estimates)
}

fn percentile_type_two(values: &[f64], probability: f64) -> f64 {
  let rank = probability * values.len() as f64;
  let boundary = rank.floor() as usize;
  if boundary == 0 {
    values[0]
  } else if boundary >= values.len() {
    values[values.len() - 1]
  } else if rank.fract() == 0.0 {
    values[boundary - 1].midpoint(values[boundary])
  } else {
    values[boundary]
  }
}

fn adjusted_probability(bias: f64, acceleration: f64, nominal: f64) -> Result<f64, StatsError> {
  let z = bias + normal_quantile(nominal);
  let denominator = 1.0 - acceleration * z;
  if denominator <= 0.0 || !denominator.is_finite() {
    return Err(invalid("BCa probability crosses the acceleration pole"));
  }
  Ok(normal_cdf(bias + z / denominator))
}

fn summarize(
  estimate: f64,
  mut draws: Vec<f64>,
  mut deleted: Vec<f64>,
  critical_t: f64,
) -> Result<ProbitPairsInterval, StatsError> {
  let n = draws.len() as f64;
  let bootstrap_mean = draws.iter().sum::<f64>() / n;
  let bootstrap_se = (draws
    .iter()
    .map(|b| (b - bootstrap_mean).powi(2))
    .sum::<f64>()
    / (n - 1.0))
    .sqrt();
  let below = draws.iter().filter(|&&b| b < estimate).count() as f64 / n;
  let bias_correction = normal_quantile(below);
  let leave_one_mean = deleted.iter().sum::<f64>() / deleted.len() as f64;
  deleted
    .iter_mut()
    .for_each(|value| *value = leave_one_mean - *value);
  let scale = deleted
    .iter()
    .map(|value| value.powi(2))
    .sum::<f64>()
    .sqrt();
  if !bootstrap_se.is_finite()
    || bootstrap_se <= 0.0
    || !bias_correction.is_finite()
    || !scale.is_finite()
    || scale <= 0.0
  {
    return Err(invalid(
      "degenerate bootstrap or leave-one-out distribution",
    ));
  }
  let acceleration = deleted
    .iter()
    .map(|value| (value / scale).powi(3))
    .sum::<f64>()
    / 6.0;
  let bc_probabilities = [
    adjusted_probability(bias_correction, 0.0, LOWER_TAIL)?,
    adjusted_probability(bias_correction, 0.0, UPPER_TAIL)?,
  ];
  let bca_probabilities = [
    adjusted_probability(bias_correction, acceleration, LOWER_TAIL)?,
    adjusted_probability(bias_correction, acceleration, UPPER_TAIL)?,
  ];
  draws.sort_by(f64::total_cmp);
  let quantile = |p| percentile_type_two(&draws, p);
  let width = critical_t * bootstrap_se;
  Ok(ProbitPairsInterval {
    estimate,
    bootstrap_mean,
    bootstrap_se,
    bias_correction,
    acceleration,
    normal: [estimate - width, estimate + width],
    percentile: [LOWER_TAIL, UPPER_TAIL].map(quantile),
    bc_probabilities,
    bc: bc_probabilities.map(quantile),
    bca_probabilities,
    bca: bca_probabilities.map(quantile),
  })
}

/// Resample complete independent `[binary outcome, predictor]` rows and fit
/// observed-information probit with an intercept in every draw. A failed draw
/// or delete-one fit aborts the full calculation. The 95% intervals use
/// type-2 empirical quantiles and delete-one BCa acceleration.
pub fn bootstrap_probit_pairs(
  rows: &[[f64; 2]],
  replications: usize,
  seed: u64,
) -> Result<ProbitPairsBootstrap, StatsError> {
  let n = rows.len();
  if !(5..=MAX_PROBIT_BOOTSTRAP_ROWS).contains(&n) {
    return Err(invalid("requires 5 through 500 complete rows"));
  }
  if !(2..=MAX_BOOTSTRAP_REPLICATIONS).contains(&replications)
    || n * (replications + n) > MAX_REFIT_ROWS
  {
    return Err(invalid(
      "requires 2 through 5000 replications and at most 500000 refit rows",
    ));
  }

  let baseline = fit(rows)?;
  let mut stream = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut sample = Vec::with_capacity(n);
  let mut draws = Vec::with_capacity(replications);
  for replication in 1..=replications {
    let indices: Vec<_> = (0..n).map(|_| draw_index(&mut stream, n)).collect();
    sample.clear();
    sample.extend(indices.iter().map(|&i| rows[i]));
    let estimates = fit(&sample).map_err(|error| {
      StatsError::EstimationFailed(format!("probit bootstrap replicate {replication}: {error}"))
    })?;
    let pivot = (estimates[1] - baseline[1]) / estimates[2];
    if !pivot.is_finite() {
      return Err(invalid("nonfinite studentized slope"));
    }
    draws.push(ProbitPairsDraw {
      indices,
      estimates,
      pivot,
    });
  }

  let mut jackknife = Vec::with_capacity(n);
  for omitted in 0..n {
    sample.clear();
    sample.extend_from_slice(&rows[..omitted]);
    sample.extend_from_slice(&rows[omitted + 1..]);
    jackknife.push(fit(&sample).map_err(|error| {
      StatsError::EstimationFailed(format!(
        "probit delete-one fit for row {}: {error}",
        omitted + 1
      ))
    })?);
  }

  let critical_t = student_t_quantile(UPPER_TAIL, (replications - 1) as f64);
  let interval = |i: usize| {
    summarize(
      baseline[i],
      draws.iter().map(|draw| draw.estimates[i]).collect(),
      jackknife.iter().map(|fit| fit[i]).collect(),
      critical_t,
    )
  };
  let intervals = [interval(0)?, interval(1)?, interval(2)?];
  let mut pivots: Vec<_> = draws.iter().map(|draw| draw.pivot).collect();
  pivots.sort_by(f64::total_cmp);
  Ok(ProbitPairsBootstrap {
    baseline,
    draws,
    jackknife,
    intervals,
    pivot_critical: [LOWER_TAIL, UPPER_TAIL].map(|p| percentile_type_two(&pivots, p)),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn probit_bootstrap_symmetric_intervals_have_no_bias_or_acceleration() {
    let estimates = vec![-3.0, -2.0, -1.0, 1.0, 2.0, 3.0];
    let summary = summarize(0.0, estimates.clone(), estimates, 2.0).unwrap();
    assert!(summary.bias_correction.abs() < 1e-15);
    assert!(summary.acceleration.abs() < 1e-15);
    assert_eq!(summary.bc, summary.percentile);
    assert_eq!(summary.bca, summary.percentile);
    assert!((summary.bc_probabilities[0] - LOWER_TAIL).abs() < 1e-15);
    assert!((summary.bc_probabilities[1] - UPPER_TAIL).abs() < 1e-15);
  }

  #[test]
  fn probit_bootstrap_rejects_invalid_and_degenerate_requests() {
    let rows = [[0.0, 1.0]; 5];
    assert!(bootstrap_probit_pairs(&rows, 999, 10105).is_err());
    assert!(bootstrap_probit_pairs(&rows, 1, 10105).is_err());
    assert!(summarize(0.0, vec![-1.0, 1.0], vec![0.0, 0.0], 2.0).is_err());
  }
}
