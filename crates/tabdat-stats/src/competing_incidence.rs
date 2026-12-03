use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::StatsError;

/// One cause's step estimate and infinitesimal-jackknife standard error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CauseIncidence {
  pub events: usize,
  pub probability: f64,
  pub standard_error: f64,
}

/// Risk set and right-continuous state probabilities at one observed exit time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompetingIncidenceStep {
  pub time: f64,
  pub at_risk: usize,
  pub censored: usize,
  pub survival: f64,
  pub survival_standard_error: f64,
  /// Corresponds to `CompetingIncidence::causes`.
  pub incidence: Vec<CauseIncidence>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompetingIncidence {
  pub causes: Vec<i64>,
  pub steps: Vec<CompetingIncidenceStep>,
}

#[derive(Default)]
struct CauseState {
  probability: f64,
  risk_derivative: f64,
  exit_variance: f64,
  exit_covariance_with_survival: f64,
}

/// Aalen–Johansen estimates for independent subjects entering the risk set at
/// time zero, each with one exit. Cause zero denotes right censoring.
pub fn competing_incidence(observations: &[(f64, i64)]) -> Result<CompetingIncidence, StatsError> {
  if observations.is_empty() {
    return Err(StatsError::EmptySample);
  }
  if observations
    .iter()
    .any(|&(time, code)| !time.is_finite() || time < 0.0 || code < 0)
  {
    return Err(StatsError::InvalidParameterName(
      "competing incidence requires finite nonnegative times and nonnegative cause codes".into(),
    ));
  }
  let causes = observations
    .iter()
    .filter_map(|&(_, code)| (code != 0).then_some(code))
    .collect::<BTreeSet<_>>()
    .into_iter()
    .collect::<Vec<_>>();
  let index = causes
    .iter()
    .enumerate()
    .map(|(index, &code)| (code, index))
    .collect::<BTreeMap<_, _>>();
  let mut observations = observations.to_vec();
  // Canonicalize signed zero before sorting to produce a single time-zero step.
  for (time, _) in &mut observations {
    *time += 0.0;
  }
  observations.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
  let mut cause_states = (0..causes.len())
    .map(|_| CauseState::default())
    .collect::<Vec<_>>();
  let mut steps = Vec::new();
  let mut at_risk = observations.len();
  let mut survival = 1.0;
  let mut survival_risk_derivative = 0.0;
  let mut survival_exit_variance = 0.0;

  for exits in observations.chunk_by(|a, b| a.0 == b.0) {
    let mut censored = 0;
    let mut events = vec![0; causes.len()];
    for &(_, code) in exits {
      if code == 0 {
        censored += 1;
      } else {
        events[index[&code]] += 1;
      }
    }
    let failures = exits.len() - censored;
    let next_at_risk = at_risk - exits.len();
    let total_hazard = failures as f64 / at_risk as f64;
    let survival_factor = 1.0 - total_hazard;
    let jump_derivative = survival / at_risk as f64;
    let next_survival_derivative =
      survival_factor * survival_risk_derivative + jump_derivative * total_hazard;
    let failure_survival_derivative = next_survival_derivative - jump_derivative;

    // Every subject still at risk has the same influence history. Previously
    // exited subjects receive only the derivative of the state transition.
    // Their survival variance, cause variance and survival–cause covariance
    // therefore suffice to propagate pointwise variance without a row-by-time matrix.
    let incidence = cause_states
      .iter_mut()
      .zip(events)
      .map(|(state, count)| {
        let hazard = count as f64 / at_risk as f64;
        let other_failures = (failures - count) as f64;
        let raw_count = count as f64;
        let risk_derivative =
          state.risk_derivative + hazard * (survival_risk_derivative - jump_derivative);
        let event_derivative = risk_derivative + jump_derivative;
        state.exit_variance += hazard
          * (2.0 * state.exit_covariance_with_survival + hazard * survival_exit_variance)
          + (exits.len() - count) as f64 * risk_derivative.powi(2)
          + raw_count * event_derivative.powi(2);
        state.exit_covariance_with_survival = survival_factor
          * (state.exit_covariance_with_survival + hazard * survival_exit_variance)
          + censored as f64 * next_survival_derivative * risk_derivative
          + failure_survival_derivative
            * (other_failures * risk_derivative + raw_count * event_derivative);
        state.risk_derivative = risk_derivative;
        state.probability += survival * hazard;
        let variance = state.exit_variance + next_at_risk as f64 * risk_derivative.powi(2);
        CauseIncidence {
          events: count,
          probability: state.probability,
          standard_error: variance.max(0.0).sqrt(),
        }
      })
      .collect();

    survival_exit_variance = survival_factor.powi(2) * survival_exit_variance
      + censored as f64 * next_survival_derivative.powi(2)
      + failures as f64 * failure_survival_derivative.powi(2);
    survival_risk_derivative = next_survival_derivative;
    survival *= survival_factor;
    steps.push(CompetingIncidenceStep {
      time: exits[0].0,
      at_risk,
      censored,
      survival,
      survival_standard_error: (survival_exit_variance
        + next_at_risk as f64 * survival_risk_derivative.powi(2))
      .sqrt(),
      incidence,
    });
    at_risk = next_at_risk;
  }
  Ok(CompetingIncidence { causes, steps })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn competing_incidence_matches_multistate_survfit_with_tied_censoring() {
    let fit = competing_incidence(&[(3.0, 0), (1.0, 1), (1.0, 2), (1.0, 0), (2.0, 1)]).unwrap();
    assert_eq!(fit.causes, [1, 2]);
    assert_eq!(fit.steps.len(), 3);
    let expected = [
      (1.0, 5, 1, [1, 1], [0.6, 0.2, 0.2], [0.048, 0.032, 0.032]),
      (2.0, 2, 0, [1, 0], [0.3, 0.5, 0.2], [0.057, 0.065, 0.032]),
      (3.0, 1, 1, [0, 0], [0.3, 0.5, 0.2], [0.057, 0.065, 0.032]),
    ];
    for (step, (time, risk, censored, counts, states, variances)) in fit.steps.iter().zip(expected)
    {
      assert_eq!(
        (step.time, step.at_risk, step.censored),
        (time, risk, censored)
      );
      assert!((step.survival - states[0]).abs() < 1e-14);
      assert!((step.survival_standard_error.powi(2) - variances[0]).abs() < 1e-14);
      for (index, incidence) in step.incidence.iter().enumerate() {
        assert_eq!(incidence.events, counts[index]);
        assert!((incidence.probability - states[index + 1]).abs() < 1e-14);
        assert!((incidence.standard_error.powi(2) - variances[index + 1]).abs() < 1e-14);
      }
    }
  }

  #[test]
  fn competing_incidence_handles_zero_time_all_censored_and_complete_exits() {
    let fit = competing_incidence(&[(-0.0, 3), (0.0, 3), (0.0, 3)]).unwrap();
    assert_eq!(fit.steps.len(), 1);
    assert_eq!(fit.steps[0].time.to_bits(), 0);
    assert_eq!(fit.steps[0].survival, 0.0);
    assert_eq!(fit.steps[0].incidence[0].probability, 1.0);
    assert_eq!(fit.steps[0].incidence[0].standard_error, 0.0);
    let censored = competing_incidence(&[(0.0, 0), (1.0, 0)]).unwrap();
    assert!(censored.causes.is_empty());
    assert!(
      censored
        .steps
        .iter()
        .all(|step| step.survival == 1.0 && step.survival_standard_error == 0.0)
    );
    assert!(competing_incidence(&[(1.0, -1)]).is_err());
  }
}
