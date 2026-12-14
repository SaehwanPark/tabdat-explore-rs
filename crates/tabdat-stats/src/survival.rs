//! Nonparametric survival at every observed exit, including ties, splits
//! and censor-only times. The caller supplies one group at a time.
mod rank;
mod summary;
use crate::matrix::add_compensated;
use crate::{CoxBaselineEstimate, MAX_COX_OBSERVATIONS, StatsError, normal_quantile};
pub use rank::{
  MAX_SURVIVAL_TEST_GROUPS, RankInterval, SurvivalTest, SurvivalTestMethod, survival_test,
};
use serde::{Deserialize, Serialize};
pub use summary::{
  SubjectDistribution, SurvivalDescription, SurvivalTimeSummary, describe_survival,
  survival_time_summary,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitKind {
  Failure,
  Censor,
  /// An adjacent interval on this same subject starts at this exit.
  Continue,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurvivalInterval {
  pub entry: f64,
  pub exit: f64,
  pub kind: ExitKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurvivalStep {
  pub time: f64,
  pub at_risk: usize,
  pub failures: usize,
  pub censored: usize,
  pub continued: usize,
  pub hazard_increment: f64,
  pub survival: CoxBaselineEstimate,
  pub cumulative_hazard: CoxBaselineEstimate,
}

impl SurvivalStep {
  pub fn failure_probability(&self) -> CoxBaselineEstimate {
    let s = self.survival;
    CoxBaselineEstimate {
      value: 1. - s.value,
      standard_error: s.standard_error,
      lower: s.upper.map(|x| 1. - x),
      upper: s.lower.map(|x| 1. - x),
    }
  }
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.to_string())
}

/// Count entries strictly before t, then remove only exits strictly before t.
/// A subject split at t thus contributes once even with a failure tied at t.
/// The estimate is right-continuous and never resets after a depleted risk set.
pub fn survival_table(
  intervals: &[SurvivalInterval],
  level: f64,
) -> Result<Vec<SurvivalStep>, StatsError> {
  let n = intervals.len();
  if n == 0 || n > MAX_COX_OBSERVATIONS {
    return Err(invalid("need 1 to 10000 risk intervals"));
  }
  if !(0. < level && level < 100.) {
    return Err(invalid("confidence level must be between 0 and 100"));
  }
  let tail = (100. - level) / 200.;
  let z = -normal_quantile(tail);
  if tail >= 0.5 || !z.is_finite() || z <= 0. {
    return Err(invalid("confidence level is too close to a boundary"));
  }
  let mut entries = Vec::with_capacity(n);
  for x in intervals {
    if !x.entry.is_finite() || !x.exit.is_finite() || x.entry < 0. || x.entry >= x.exit {
      return Err(invalid("require finite 0 <= entry < exit"));
    }
    entries.push(x.entry);
  }
  entries.sort_by(f64::total_cmp);
  let mut exits = intervals.to_vec();
  exits.sort_by(|a, b| a.exit.total_cmp(&b.exit));
  let mut steps = Vec::new();
  let (mut entered, mut i) = (0, 0);
  let (mut h, mut variance, mut log_loss, mut greenwood) = (0., 0., 0., 0.);
  let mut correction = [0.; 4];
  let mut depleted = false;
  while i < n {
    let time = exits[i].exit;
    while entered < n && entries[entered] < time {
      entered += 1;
    }
    let at_risk = entered - i;
    let (mut failures, mut censored, mut continued) = (0, 0, 0);
    while i < n && exits[i].exit == time {
      match exits[i].kind {
        ExitKind::Failure => failures += 1,
        ExitKind::Censor => censored += 1,
        ExitKind::Continue => continued += 1,
      }
      i += 1;
    }
    let (r, d) = (at_risk as f64, failures as f64);
    let hazard_increment = d / r;
    if failures > 0 {
      add_compensated(&mut h, &mut correction[0], hazard_increment);
      add_compensated(&mut variance, &mut correction[1], d / (r * r));
      if failures == at_risk {
        depleted = true;
      }
      if !depleted {
        add_compensated(
          &mut log_loss,
          &mut correction[2],
          -(-hazard_increment).ln_1p(),
        );
        add_compensated(&mut greenwood, &mut correction[3], d / (r * (r - d)));
      }
    }
    let survival = if depleted {
      CoxBaselineEstimate {
        value: 0.,
        standard_error: None,
        lower: None,
        upper: None,
      }
    } else {
      CoxBaselineEstimate::from_hazard(log_loss, greenwood, z, false)?
    };
    steps.push(SurvivalStep {
      time,
      at_risk,
      failures,
      censored,
      continued,
      hazard_increment,
      survival,
      cumulative_hazard: CoxBaselineEstimate::from_hazard(h, variance, z, true)?,
    });
  }
  Ok(steps)
}
