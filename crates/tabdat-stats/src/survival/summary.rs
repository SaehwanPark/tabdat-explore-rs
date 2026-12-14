//! Incidence denominators and right-censored quantiles. A histogram of
//! exit dates would treat censoring as failure and gives different answers.
use super::{ExitKind, SurvivalInterval, invalid, survival_table};
use crate::{MAX_COX_OBSERVATIONS, StatsError, matrix::add_compensated};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurvivalTimeSummary {
  pub time_at_risk: f64,
  pub failures: usize,
  pub incidence_rate: f64,
  pub p25: Option<f64>,
  pub p50: Option<f64>,
  pub p75: Option<f64>,
}

fn total(values: impl Iterator<Item = f64>) -> Result<f64, StatsError> {
  let (mut v, mut correction) = (0., 0.);
  for x in values {
    add_compensated(&mut v, &mut correction, x);
  }
  if !v.is_finite() {
    return Err(invalid("total time is not representable"));
  }
  Ok(v)
}

pub fn survival_time_summary(
  intervals: &[SurvivalInterval],
) -> Result<SurvivalTimeSummary, StatsError> {
  let table = survival_table(intervals, 95.)?;
  let time_at_risk = total(intervals.iter().map(|r| r.exit - r.entry))?;
  let failures = table.iter().map(|r| r.failures).sum::<usize>();
  let incidence_rate = failures as f64 / time_at_risk;
  if !incidence_rate.is_finite() {
    return Err(invalid("incidence rate is not representable"));
  }
  // A product represented via log1p, compensated sums and exp can land
  // a few ULPs above an exact threshold. Use the first crossing (no
  // interpolation or midpoint on a plateau), allowing only roundoff.
  let quantile = |bound: f64| {
    table
      .iter()
      .find(|p| p.failures > 0 && p.survival.value <= bound * (1. + 8. * f64::EPSILON))
      .map(|p| p.time)
  };
  Ok(SurvivalTimeSummary {
    time_at_risk,
    failures,
    incidence_rate,
    p25: quantile(0.75),
    p50: quantile(0.5),
    p75: quantile(0.25),
  })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectDistribution {
  pub mean: f64,
  pub minimum: f64,
  pub median: f64,
  pub maximum: f64,
}

fn describe(mut v: Vec<f64>) -> SubjectDistribution {
  v.sort_by(f64::total_cmp);
  let n = v.len();
  let maximum = v[n - 1];
  // Scaling avoids overflow for large absolute entry/exit times.
  let mean = if maximum == 0. {
    0.
  } else {
    let (mut sum, mut correction) = (0., 0.);
    for &x in &v {
      add_compensated(&mut sum, &mut correction, x / maximum);
    }
    (sum / n as f64) * maximum
  };
  SubjectDistribution {
    mean,
    minimum: v[0],
    median: v[(n - 1) / 2].midpoint(v[n / 2]),
    maximum,
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurvivalDescription {
  pub records: SubjectDistribution,
  pub first_entry: SubjectDistribution,
  pub final_exit: SubjectDistribution,
  pub subjects_with_gaps: usize,
  pub total_gap_time: f64,
  pub gap_time_if_gap: Option<SubjectDistribution>,
  pub time_at_risk: SubjectDistribution,
  pub failures: SubjectDistribution,
}

/// Each nonempty subject history is an entry-ordered slice of indices.
/// With no identifier, pass an empty history list for one subject per row.
pub fn describe_survival(
  intervals: &[SurvivalInterval],
  subjects: &[Vec<usize>],
) -> Result<SurvivalDescription, StatsError> {
  let n = intervals.len();
  if n == 0 || n > MAX_COX_OBSERVATIONS {
    return Err(invalid("need 1 to 10000 risk intervals"));
  }
  let (mut records, mut first, mut last, mut gaps, mut risk, mut failures) =
    (vec![], vec![], vec![], vec![], vec![], vec![]);
  let mut used = vec![false; n];
  let mut record = |indices: &[usize]| -> Result<(), StatsError> {
    if indices.is_empty() {
      return Err(invalid("empty subject history"));
    }
    let (mut gap, mut gap_c, mut duration, mut duration_c, mut events, mut previous) =
      (0., 0., 0., 0., 0., 0.);
    for (i, &index) in indices.iter().enumerate() {
      if index >= n || std::mem::replace(&mut used[index], true) {
        return Err(invalid("invalid or duplicate interval index"));
      }
      let x = intervals[index];
      if !x.entry.is_finite() || !x.exit.is_finite() || x.entry < previous || x.entry >= x.exit {
        return Err(invalid("invalid or overlapping subject intervals"));
      }
      if i == 0 {
        first.push(x.entry);
      } else {
        add_compensated(&mut gap, &mut gap_c, x.entry - previous);
      }
      if x.kind == ExitKind::Failure {
        events += 1.;
      }
      add_compensated(&mut duration, &mut duration_c, x.exit - x.entry);
      previous = x.exit;
    }
    if !duration.is_finite() || !gap.is_finite() {
      return Err(invalid("unrepresentable time within subject"));
    }
    records.push(indices.len() as f64);
    last.push(previous);
    if gap > 0. {
      gaps.push(gap);
    }
    risk.push(duration);
    failures.push(events);
    Ok(())
  };
  if subjects.is_empty() {
    for i in 0..n {
      record(&[i])?;
    }
  } else {
    for indices in subjects {
      record(indices)?;
    }
  }
  if used.contains(&false) {
    return Err(invalid("incomplete subject histories"));
  }
  Ok(SurvivalDescription {
    records: describe(records),
    first_entry: describe(first),
    final_exit: describe(last),
    subjects_with_gaps: gaps.len(),
    total_gap_time: total(gaps.iter().copied())?,
    gap_time_if_gap: (!gaps.is_empty()).then(|| describe(gaps)),
    time_at_risk: describe(risk),
    failures: describe(failures),
  })
}
