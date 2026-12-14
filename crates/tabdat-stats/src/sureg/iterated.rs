//! Iterated feasible GLS with a joint stationarity check. Scaled residuals
//! and fitted coefficients are retained across solves. Each new whitening
//! uses its own residual RMS, so compare parameters in common units.
use super::*;

const MAX_UPDATES: usize = 100;
const TOLERANCE: f64 = 1e-13;
const MAX_WORK: u64 = 500_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurIteration {
  /// Number of accepted updates, excluding the final stationarity check.
  pub iterations: usize,
  pub tolerance: f64,
  pub max_relative_step: f64,
  pub max_covariance_change: f64,
  pub initial_log_likelihood: f64,
  pub log_likelihood: f64,
  pub residual_covariance: Vec<Vec<f64>>,
  pub residual_correlation: Vec<Vec<f64>>,
}

// At Sigma = E'E / N the concentrated quadratic term equals N times the
// number of equations. Add logs of the diagonal scales to avoid multiplying
// very different response units in the determinant.
fn profile(stages: &[Stage], system: &System, n: usize) -> Result<f64, StatsError> {
  let log_det = 2.
    * sum(
      stages
        .iter()
        .enumerate()
        .map(|(i, stage)| stage.y_scale.ln() + stage.rms.ln() + system.lower[i][i].ln()),
    );
  finite(-0.5 * n as f64 * (log_det + stages.len() as f64 * (1. + std::f64::consts::TAU.ln())))
}

pub(super) fn update(
  stage: &mut Stage,
  rows: &[Vec<f64>],
  next: &[f64],
) -> Result<f64, StatsError> {
  let start = stage.start;
  for (b, g) in stage.coefficients.iter_mut().zip(&next[start..]) {
    *b = finite(g * stage.rms)?;
  }
  for (row, resid) in rows.iter().zip(&mut stage.residual) {
    let prediction = stage.coefficients[0]
      + sum(
        (1..stage.scales.len()).map(|j| row[start + j] / stage.scales[j] * stage.coefficients[j]),
      );
    *resid = finite(row[start] / stage.y_scale - prediction)?;
  }
  let last = stage.rms;
  stage.rms = finite((sum(stage.residual.iter().map(|v| v * v)) / rows.len() as f64).sqrt())?;
  if stage.rms <= 1e-12 {
    return Err(invalid("numerically unresolved iterated residual variance"));
  }
  finite((stage.rms / last - 1.).abs())
}

pub(super) fn solve(
  rows: &[Vec<f64>],
  projected: Option<&[Vec<f64>]>,
  stages: &mut [Stage],
  initial: &System,
  p: usize,
) -> Result<Solution, StatsError> {
  let n = rows.len();
  let tolerance = if projected.is_some() {
    1e-12
  } else {
    TOLERANCE
  };
  let cost = n as u64 * stages.len() as u64 * p as u64 * p as u64;
  let mut system = initial.clone();
  let initial_log_likelihood = profile(stages, &system, n)?;
  let mut log_likelihood = initial_log_likelihood;
  let mut max_covariance_change = f64::INFINITY;
  for iterations in 0..=MAX_UPDATES {
    if (iterations as u64 + 1) * cost > MAX_WORK {
      return Err(invalid(
        "iterated GLS work exceeds 500000000 rows times equations times squared parameters times solves",
      ));
    }
    let (x, y) = whiten(projected.unwrap_or(rows), stages, &system.lower, p);
    let qr = qr_decompose_with_response(&x, &y)?;
    let next = solve_upper_triangular(&qr.r, &qr.qty)?;
    let beta = stages
      .iter()
      .flat_map(|s| s.coefficients.iter().map(|b| b / s.rms))
      .collect::<Vec<_>>();
    let mut max_relative_step = 0_f64;
    for (&new, &old) in next.iter().zip(&beta) {
      max_relative_step = max_relative_step.max(finite((new - old).abs() / (1. + old.abs()))?);
    }
    // Keep the coefficients which produced the current residual matrix.
    // This last solve checks stationarity under exactly the weights entering V.
    if max_relative_step <= tolerance && max_covariance_change <= tolerance {
      return Ok(Solution {
        beta,
        v: xtx_inverse_from_r(&qr.r)?,
        iteration: Some(SurIteration {
          iterations,
          tolerance,
          max_relative_step,
          max_covariance_change,
          initial_log_likelihood,
          log_likelihood,
          residual_covariance: system.covariance,
          residual_correlation: system.correlation,
        }),
      });
    }
    if iterations == MAX_UPDATES {
      break;
    }
    max_covariance_change = 0.;
    for stage in stages.iter_mut() {
      max_covariance_change = max_covariance_change.max(update(stage, rows, &next)?);
    }
    let updated = residual_system(stages, n)?;
    for (&a, &b) in updated
      .correlation
      .iter()
      .flatten()
      .zip(system.correlation.iter().flatten())
    {
      max_covariance_change = max_covariance_change.max((a - b).abs());
    }
    let ll = profile(stages, &updated, n)?;
    // QR, sums of squared residuals and log determinants are rounded.
    // The Gaussian objective applies to SUR only. 3SLS is a moment
    // estimator and has no profile likelihood convergence requirement.
    if projected.is_none()
      && ll < log_likelihood - 1e-11 * (1. + log_likelihood.abs() + n as f64 * stages.len() as f64)
    {
      return Err(invalid("iterated Gaussian log likelihood decreased"));
    }
    system = updated;
    log_likelihood = ll;
  }
  Err(invalid(
    "iterated GLS did not converge after 100 covariance updates",
  ))
}
