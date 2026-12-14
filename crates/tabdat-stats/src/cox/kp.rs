use serde::{Deserialize, Serialize};

use super::{failed, log_add, survival};
use crate::StatsError;

/// A Kalbfleisch–Prentice step at a failure time, evaluated at the fit reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxKpBaselineStep {
  pub time: f64,
  /// Log of the local negative-log survival increment, retained for
  /// conditional start-stop predictions. None at all-failure knots.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub log_hazard_increment: Option<f64>,
  /// Absent at a terminal all-failure risk set, where survival is exactly zero.
  pub log_negative_log_survival: Option<f64>,
  pub survival: f64,
}

fn log_single_failure_solution(log_ratio: f64) -> f64 {
  if log_ratio < -36.0 {
    0.0
  } else if log_ratio > 36.0 {
    log_ratio.ln() - log_ratio
  } else {
    log_ratio.exp().ln_1p().ln() - log_ratio
  }
}

fn log_expm1_ratio(log_argument: f64) -> f64 {
  if log_argument < -36.0 {
    return 0.0;
  }
  let argument = log_argument.exp();
  if argument > 40.0 {
    log_argument - argument
  } else {
    (argument / argument.exp_m1()).ln()
  }
}

fn log_increment(event_indices: &[f64], log_nonfailure_mass: f64) -> Result<f64, StatsError> {
  let ratios = event_indices
    .iter()
    .map(|index| index - log_nonfailure_mass)
    .collect::<Vec<_>>();
  if ratios.iter().any(|ratio| !ratio.is_finite()) {
    return Err(failed("unrepresentable Kalbfleisch–Prentice relative risk"));
  }
  // With V the nonfailure risk mass, solve for s = V * (-log(alpha)).
  // Each failure contributes (w_i/V)/expm1((w_i/V)*s). The equation sets
  // their sum to one. At any s the smallest rate gives the largest term.
  // Its roots for contributions 1 and 1/d bound the answer, and the upper
  // bound is at most d times the lower bound by concavity of log(1+x).
  let smallest = ratios.iter().copied().fold(f64::INFINITY, f64::min);
  let log_count = (ratios.len() as f64).ln();
  let mut lower = log_single_failure_solution(smallest);
  let mut upper = (log_count + log_single_failure_solution(smallest + log_count)).max(lower);
  let log_s = if ratios.len() == 1 {
    lower
  } else {
    for _ in 0..128 {
      let middle = lower.midpoint(upper);
      if middle <= lower || middle >= upper {
        break;
      }
      let log_sum = ratios.iter().fold(f64::NEG_INFINITY, |sum, ratio| {
        log_add(sum, log_expm1_ratio(ratio + middle))
      });
      if log_sum > middle {
        lower = middle;
      } else {
        upper = middle;
      }
    }
    lower.midpoint(upper)
  };
  let increment = log_s - log_nonfailure_mass;
  if !increment.is_finite() {
    return Err(failed("unrepresentable Kalbfleisch–Prentice log step"));
  }
  Ok(increment)
}

pub(super) fn baseline(
  time: &[f64],
  events: &[f64],
  eta: &[f64],
  order: &[usize],
  entry: Option<&[f64]>,
) -> Result<Vec<CoxKpBaselineStep>, StatsError> {
  let delayed = entry.filter(|a| order.iter().any(|&i| a[i] > 0.));
  let mut increments = Vec::new();
  let mut log_risk_mass = f64::NEG_INFINITY;
  let mut failures = Vec::new();
  let mut end = order.len();
  while end > 0 {
    let exit_time = time[order[end - 1]];
    let mut start = end - 1;
    while start > 0 && time[order[start - 1]] == exit_time {
      start -= 1;
    }
    failures.clear();
    if delayed.is_some() {
      log_risk_mass = f64::NEG_INFINITY;
    }
    for &row in &order[start..end] {
      if events[row] == 1.0 {
        failures.push(eta[row]);
      } else {
        log_risk_mass = log_add(log_risk_mass, eta[row]);
      }
    }
    if !failures.is_empty() {
      if let Some(entry) = delayed {
        for &i in &order[end..] {
          if entry[i] < exit_time {
            log_risk_mass = log_add(log_risk_mass, eta[i]);
          }
        }
      }
      let increment = if log_risk_mass == f64::NEG_INFINITY {
        None
      } else {
        Some(log_increment(&failures, log_risk_mass)?)
      };
      increments.push((exit_time, increment));
      for &index in &failures {
        log_risk_mass = log_add(log_risk_mass, index);
      }
    }
    end = start;
  }

  // With delayed entry a depleted risk set can be followed by new
  // subjects. Origin survival stays zero. Local factors remain usable.
  let mut depleted = false;
  let mut cumulative = f64::NEG_INFINITY;
  increments
    .into_iter()
    .rev()
    .map(|(time, increment)| {
      let log_negative_log_survival = if let Some(increment) = increment
        && !depleted
      {
        cumulative = log_add(cumulative, increment);
        if !cumulative.is_finite() {
          return Err(failed(
            "unrepresentable cumulative Kalbfleisch–Prentice step",
          ));
        }
        Some(cumulative)
      } else {
        depleted = true;
        None
      };
      Ok(CoxKpBaselineStep {
        time,
        log_hazard_increment: entry.and(increment),
        log_negative_log_survival,
        survival: log_negative_log_survival.map_or(0.0, survival),
      })
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn log_steps_handle_relative_risks_outside_normal_exponential_range() {
    let single = log_increment(&[1000.0], 0.0).unwrap();
    assert!((single - (1000.0_f64.ln() - 1000.0)).abs() < 1e-12);
    let tied = log_increment(&[-1000.0, 1000.0], 0.0).unwrap();
    assert!(tied.abs() < 1e-14);
    let translated = log_increment(&[0.0, 2000.0], 1000.0).unwrap();
    assert!((translated + 1000.0).abs() < 1e-12);
  }
}
