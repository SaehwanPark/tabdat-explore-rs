use crate::*;
use tabdat_stats::{SurvivalInterval, describe_survival, survival_time_summary};

fn invalid(e: impl ToString) -> RuntimeError {
  RuntimeError::StsumFailed(e.to_string())
}
fn row(
  label: Option<String>,
  intervals: &[SurvivalInterval],
  subjects: usize,
) -> Result<StsumRow, RuntimeError> {
  let statistics = survival_time_summary(intervals).map_err(invalid)?;
  Ok(StsumRow {
    group: label,
    subjects,
    intervals: intervals.len(),
    statistics,
  })
}

impl Session {
  pub(crate) fn execute_stdescribe(&self) -> Result<ExecutionResult, RuntimeError> {
    if self.active_dataset.is_none() {
      return Err(RuntimeError::NoActiveDataset {
        command: "stdescribe",
      });
    }
    let declaration = self
      .active_survival()
      .ok_or_else(|| {
        RuntimeError::StdescribeFailed("declare survival times with stset first".into())
      })?
      .clone();
    let h = self.histories(&declaration)?;
    let per_subject = describe_survival(&h.intervals, &h.subjects)
      .map_err(|e| RuntimeError::StdescribeFailed(e.to_string()))?;
    Ok(ExecutionResult::Stdescribe(Box::new(StdescribeResult {
      declaration,
      summary: h.summary,
      per_subject,
    })))
  }
  pub(crate) fn execute_stsum(&self, by: Option<String>) -> Result<ExecutionResult, RuntimeError> {
    if self.active_dataset.is_none() {
      return Err(RuntimeError::NoActiveDataset { command: "stsum" });
    }
    if by.as_ref().is_some_and(|name| name.trim().is_empty()) {
      return Err(invalid("use a nonempty group variable"));
    }
    let c = self
      .survival_cohort(by.as_deref(), None)
      .map_err(|e| match e {
        RuntimeError::StsFailed(s) => invalid(s),
        other => other,
      })?;
    let mut groups = Vec::new();
    // Recompute the pooled curve over all subjects. A weighted average of
    // the group quantiles or of their survival estimates need not agree.
    let mut indexed = Vec::with_capacity(c.summary.observation_count);
    for g in c.groups {
      if by.is_some() {
        groups.push(row(g.label, &g.intervals, g.subjects)?);
      }
      indexed.extend(g.rows.into_iter().zip(g.intervals));
    }
    // Preserve the original summation order for the exposure denominator.
    indexed.sort_unstable_by_key(|r| r.0);
    let intervals = indexed.into_iter().map(|r| r.1).collect::<Vec<_>>();
    let total = row(None, &intervals, c.summary.subject_count)?;
    Ok(ExecutionResult::Stsum(Box::new(StsumResult {
      declaration: c.declaration,
      summary: c.summary,
      by,
      total,
      groups,
    })))
  }
}
