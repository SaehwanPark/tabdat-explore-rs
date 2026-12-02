//! Fixed-draw simulated likelihood and moments for the Chapter 12 location model.

use crate::{StatsError, gaussian_imputation::Variates, normal_quantile};

pub const MAX_SIMULATED_LOCATION_ROWS: usize = 1_000;
const MAX_CENTERS: usize = 100_000;
const MAX_CENTER_EVALUATIONS: usize = 160_000_000;
const MAX_EVALUATIONS: usize = 8_192;
const OBJECTIVE_TOLERANCE: f64 = 1e-9;
const SCORE_TOLERANCE: f64 = 1e-9;
const LOG_SQRT_TAU: f64 = 0.918_938_533_204_672_7;

#[derive(Clone, Copy, Debug)]
pub struct SimulatedLocationRow {
  pub msl_log_density: f64,
  pub msl_score: f64,
  pub msm_gumbel_mean: f64,
  pub msm_normal_mean: f64,
  pub msm_moment: f64,
}

#[derive(Debug)]
pub struct SimulatedLocationFit {
  pub msl_theta: f64,
  pub msl_log_likelihood: f64,
  pub msl_score: f64,
  pub msl_information: f64,
  pub msl_se: f64,
  /// Gap to the numerical upper bound for the fixed-draw likelihood.
  pub msl_objective_gap: f64,
  pub msm_theta: f64,
  /// Across-row sample standard deviation divided by sqrt(N).
  pub msm_row_se: f64,
  /// The companion program's approximation, using sqrt(S) as the divisor.
  pub msm_author_se: f64,
  pub rows: Vec<SimulatedLocationRow>,
}

#[derive(Clone, Copy, Default)]
struct Likelihood {
  value: f64,
  score: f64,
  curvature: f64,
}

fn row_likelihood(centers: &[f64], theta: f64) -> Likelihood {
  let anchor = centers
    .iter()
    .map(|center| (center - theta).abs())
    .fold(f64::INFINITY, f64::min);
  let mut mass = 0.0;
  let mut first = 0.0;
  let mut second = 0.0;
  for &center in centers {
    let residual = center - theta;
    let absolute = residual.abs();
    let weight = (-0.5 * (absolute - anchor) * (absolute + anchor)).exp();
    mass += weight;
    let centered = center - centers[0];
    first += weight * centered;
    second += weight * centered * centered;
  }
  let weighted_center = first / mass;
  Likelihood {
    value: -0.5 * anchor * anchor + (mass / centers.len() as f64).ln() - LOG_SQRT_TAU,
    score: (centers[0] - theta) + weighted_center,
    curvature: second / mass - weighted_center * weighted_center - 1.0,
  }
}

fn likelihood(centers: &[Vec<f64>], theta: f64) -> Likelihood {
  let mut total = Likelihood::default();
  for row in centers {
    let term = row_likelihood(row, theta);
    total.value += term.value;
    total.score += term.score;
    total.curvature += term.curvature;
  }
  total
}

fn estimation_failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("simulated location: {message}"))
}

fn maximize(centers: &[Vec<f64>]) -> Result<(f64, Likelihood, f64), StatsError> {
  let mut lower = f64::INFINITY;
  let mut upper = f64::NEG_INFINITY;
  let mut max_curvature = 0.0;
  for row in centers {
    let lo = row.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = row.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    lower = lower.min(lo);
    upper = upper.max(hi);
    // Each row curvature is the weighted variance of its centers minus one.
    max_curvature += ((hi - lo) * 0.5).powi(2) - 1.0;
  }
  max_curvature = max_curvature.max(0.0);
  let limit = MAX_EVALUATIONS.min(MAX_CENTER_EVALUATIONS / (centers.len() * centers[0].len()));
  let mut theta = lower.midpoint(upper);
  let mut best = Likelihood {
    value: f64::NEG_INFINITY,
    ..Likelihood::default()
  };
  let mut evaluations = 0;
  let mut certified_upper = f64::NEG_INFINITY;
  let mut pending = vec![(lower, upper)];
  // The score points inward outside the range of all component centers.
  while let Some((lo, hi)) = pending.pop() {
    if evaluations == limit {
      return Err(estimation_failed(
        "likelihood search exhausted its evaluation bound",
      ));
    }
    evaluations += 1;
    let mid = lo.midpoint(hi);
    let at_mid = likelihood(centers, mid);
    if at_mid.value > best.value {
      theta = mid;
      best = at_mid;
    }
    let radius = (mid - lo).max(hi - mid);
    let correction = at_mid.score.abs() * radius + 0.5 * max_curvature * radius * radius;
    let roundoff = 64.0 * f64::EPSILON * (at_mid.value.abs() + correction + 1.0);
    let bound = at_mid.value + correction + roundoff;
    if bound <= best.value + OBJECTIVE_TOLERANCE {
      certified_upper = certified_upper.max(bound);
      continue;
    }
    if mid == lo || mid == hi {
      return Err(estimation_failed(
        "likelihood gap exceeds numerical resolution",
      ));
    }
    // Visit the half towards which the midpoint score increases the objective.
    if at_mid.score > 0.0 {
      pending.extend([(lo, mid), (mid, hi)]);
    } else {
      pending.extend([(mid, hi), (lo, mid)]);
    }
  }
  // Refine the certified numerical maximizer to obtain an accurate score.
  for _ in 0..16 {
    if best.score.abs() <= SCORE_TOLERANCE || best.curvature >= 0.0 {
      break;
    }
    let candidate = (theta - best.score / best.curvature).clamp(lower, upper);
    let refined = likelihood(centers, candidate);
    let roundoff = 64.0 * f64::EPSILON * (best.value.abs() + 1.0);
    if refined.score.abs() >= best.score.abs() || refined.value < best.value - roundoff {
      break;
    }
    theta = candidate;
    best = refined;
  }
  let gap = (certified_upper - best.value).max(0.0);
  if best.score.abs() > SCORE_TOLERANCE || best.curvature >= 0.0 || gap > OBJECTIVE_TOLERANCE {
    return Err(estimation_failed(
      "could not certify a stationary likelihood maximum",
    ));
  }
  Ok((theta, best, gap))
}

fn gumbel(stream: &mut Variates) -> f64 {
  -(-stream.uniform().ln()).ln()
}

/// Fit y = theta + Gumbel(0,1) + N(0,1) to complete, finite independent rows.
///
/// Likelihood integration fixes a separate Gumbel grid per row, with draws in
/// replication-major order. The moment calculation restarts the seed, skips
/// two sample-length blocks for the companion program's data generation, then
/// alternates complete Gumbel and inverse-normal blocks. All stream uniforms
/// use the interior 52-bit grid of Xoshiro256++.
pub fn fit_simulated_location(
  responses: &[f64],
  simulations: usize,
  seed: u64,
) -> Result<SimulatedLocationFit, StatsError> {
  let n = responses.len();
  if !(2..=MAX_SIMULATED_LOCATION_ROWS).contains(&n) {
    return Err(StatsError::InvalidEstimation(format!(
      "simulated location requires 2 through {MAX_SIMULATED_LOCATION_ROWS} complete rows"
    )));
  }
  if !(1..=MAX_CENTERS / n).contains(&simulations) {
    return Err(StatsError::InvalidEstimation(format!(
      "simulated location requires at least one simulation and at most {MAX_CENTERS} row-draw pairs"
    )));
  }
  if responses
    .iter()
    .any(|value| !value.is_finite() || value.abs() > 10_000.0)
  {
    return Err(StatsError::InvalidEstimation(
      "simulated location requires finite responses within ±10000".into(),
    ));
  }

  let mut stream = Variates::new(seed);
  let mut centers: Vec<_> = responses
    .iter()
    .map(|_| Vec::with_capacity(simulations))
    .collect();
  for _ in 0..simulations {
    for (&response, row) in responses.iter().zip(&mut centers) {
      row.push(response - gumbel(&mut stream));
    }
  }
  let (theta, likelihood, gap) = maximize(&centers)?;

  let mut stream = Variates::new(seed);
  for _ in 0..2 * n {
    stream.uniform();
  }
  let mut moments = vec![[0.0; 2]; n];
  for _ in 0..simulations {
    for row in &mut moments {
      row[0] += gumbel(&mut stream);
    }
    for row in &mut moments {
      row[1] += normal_quantile(stream.uniform());
    }
  }

  let rows: Vec<_> = responses
    .iter()
    .zip(centers)
    .zip(moments)
    .map(|((&response, centers), [gumbel_sum, normal_sum])| {
      let term = row_likelihood(&centers, theta);
      let msm_gumbel_mean = gumbel_sum / simulations as f64;
      let msm_normal_mean = normal_sum / simulations as f64;
      SimulatedLocationRow {
        msl_log_density: term.value,
        msl_score: term.score,
        msm_gumbel_mean,
        msm_normal_mean,
        msm_moment: response - msm_gumbel_mean - msm_normal_mean,
      }
    })
    .collect();
  let msm_theta = rows.iter().map(|row| row.msm_moment).sum::<f64>() / n as f64;
  let msm_sd = (rows
    .iter()
    .map(|row| (row.msm_moment - msm_theta).powi(2))
    .sum::<f64>()
    / (n - 1) as f64)
    .sqrt();
  let msl_information = -likelihood.curvature;
  Ok(SimulatedLocationFit {
    msl_theta: theta,
    msl_log_likelihood: likelihood.value,
    msl_score: likelihood.score,
    msl_information,
    msl_se: msl_information.sqrt().recip(),
    msl_objective_gap: gap,
    msm_theta,
    msm_row_se: msm_sd / (n as f64).sqrt(),
    msm_author_se: msm_sd / (simulations as f64).sqrt(),
    rows,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn simulated_location_global_search_does_not_select_the_nearer_local_mode() {
    let centers: Vec<Vec<_>> = [19, 5, 5]
      .into_iter()
      .map(|high_count| {
        let mut row = vec![0.0; 20 - high_count];
        row.extend(std::iter::repeat_n(10.0, high_count));
        row
      })
      .collect();
    assert!(likelihood(&centers, 5.0).score < 0.0);
    let (theta, result, gap) = maximize(&centers).unwrap();
    assert!((theta - 10.0).abs() < 1e-9);
    let reference = (0.95 * 0.25 * 0.25_f64).ln() - 3.0 * LOG_SQRT_TAU;
    assert!((result.value - reference).abs() < 1e-12);
    assert!(result.score.abs() < SCORE_TOLERANCE);
    assert!(gap <= OBJECTIVE_TOLERANCE);
  }

  #[test]
  fn simulated_location_single_draw_is_gaussian_and_shift_equivariant() {
    let fit = fit_simulated_location(&[2.0, 4.0, 6.0], 1, 10101).unwrap();
    let shifted = fit_simulated_location(&[3.0, 5.0, 7.0], 1, 10101).unwrap();
    assert!((fit.msl_information - 3.0).abs() < 1e-12);
    assert!((fit.msl_se - 3.0_f64.sqrt().recip()).abs() < 1e-12);
    assert!((shifted.msl_theta - fit.msl_theta - 1.0).abs() < 1e-12);
    assert!((shifted.msm_theta - fit.msm_theta - 1.0).abs() < 1e-12);
    assert!((fit.msm_author_se - fit.msm_row_se * 3.0_f64.sqrt()).abs() < 1e-12);
  }

  #[test]
  fn simulated_location_rejects_incomplete_and_overbudget_samples() {
    assert!(fit_simulated_location(&[1.0], 1, 10101).is_err());
    assert!(fit_simulated_location(&[1.0, f64::NAN], 1, 10101).is_err());
    assert!(fit_simulated_location(&[1.0, 2.0], 0, 10101).is_err());
    assert!(fit_simulated_location(&[1.0, 2.0], 50_001, 10101).is_err());
  }
}
