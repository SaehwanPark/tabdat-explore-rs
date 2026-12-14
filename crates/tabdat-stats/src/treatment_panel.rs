//! Input common to difference-in-differences analyses on a declared panel.
//! Binary values must be checked on the exact source cells by the caller.
use crate::StatsError;
use std::collections::{BTreeMap, BTreeSet};

pub const TREATMENT_PANEL_MAX_ROWS: usize = 100_000;
pub const TREATMENT_PANEL_MAX_CONTROLS: usize = 32;

#[derive(Debug, Clone)]
pub struct TreatmentObservation {
  pub unit: String,
  pub period: i128,
  pub treated: Option<bool>,
  pub post: Option<bool>,
  pub outcome: Option<f64>,
  pub controls: Vec<Option<f64>>,
}

#[derive(Debug, Clone)]
pub struct TreatmentPanel {
  pub id_variable: String,
  pub time_variable: String,
  pub outcome: String,
  pub controls: Vec<String>,
  pub treatment_variable: String,
  pub post_variable: String,
  pub rows: Vec<TreatmentObservation>,
}

pub(crate) fn invalid(reason: &str) -> StatsError {
  StatsError::InvalidEstimation(reason.into())
}

impl TreatmentPanel {
  /// Validate group assignment and the common adoption date before
  /// exclusions. Missing flags cannot hide a contradictory observed flag.
  pub(crate) fn validate(&self) -> Result<usize, StatsError> {
    if self.rows.is_empty() {
      return Err(StatsError::EmptySample);
    }
    if self.rows.len() > TREATMENT_PANEL_MAX_ROWS
      || self.controls.len() > TREATMENT_PANEL_MAX_CONTROLS
    {
      return Err(invalid("requires at most 100000 rows and 32 controls"));
    }
    let names = self
      .controls
      .iter()
      .chain([&self.outcome, &self.treatment_variable, &self.post_variable])
      .collect::<BTreeSet<_>>();
    if self.id_variable.trim().is_empty()
      || self.time_variable.trim().is_empty()
      || self.id_variable == self.time_variable
      || names.len() != self.controls.len() + 3
      || names.iter().any(|s| s.trim().is_empty())
    {
      return Err(invalid(
        "outcome, treatment, post and controls must be named and distinct",
      ));
    }
    // A 0/1 time key can itself serve as post. Other aliases can
    // inadvertently turn unit identifiers or calendar values into outcomes.
    if names.contains(&self.id_variable)
      || (names.contains(&self.time_variable) && self.time_variable != self.post_variable)
    {
      return Err(invalid("only post may also be a panel key, as binary time"));
    }
    let mut periods = BTreeMap::new();
    let mut units = BTreeMap::new();
    let mut keys = BTreeSet::new();
    for r in &self.rows {
      if self.time_variable == self.post_variable
        && !matches!((r.period, r.post), (0, Some(false)) | (1, Some(true)))
      {
        return Err(invalid("the post time key must be 0 or 1"));
      }
      if !keys.insert((&r.unit, r.period)) {
        return Err(invalid("duplicate unit and time key"));
      }
      if r.controls.len() != self.controls.len()
        || r
          .controls
          .iter()
          .chain([&r.outcome])
          .flatten()
          .any(|x| !x.is_finite())
      {
        return Err(invalid("invalid outcome or control row"));
      }
      let status = units.entry(&r.unit).or_insert(None);
      if let Some(d) = r.treated
        && status.replace(d).is_some_and(|old| old != d)
      {
        return Err(invalid("treatment group must be constant within each unit"));
      }
      if let Some(post) = r.post
        && periods
          .insert(r.period, post)
          .is_some_and(|old| old != post)
      {
        return Err(invalid("post must be common to all units at a given time"));
      }
    }
    if periods.values().copied().is_sorted()
      && periods.values().any(|v| *v)
      && periods.values().any(|v| !*v)
    {
      Ok(units.len())
    } else {
      Err(invalid(
        "post must change once from zero to one over ordered periods",
      ))
    }
  }
}
