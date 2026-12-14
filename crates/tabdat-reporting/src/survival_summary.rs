use std::fmt::Write;
use tabdat_domain::{StdescribeResult, StsumResult};
use tabdat_stats::SubjectDistribution;

fn number(x: f64) -> String {
  if x.fract() == 0. && x.abs() < 1e9 {
    x.to_string()
  } else if !(1e-5..1e6).contains(&x.abs()) {
    format!("{x:.5e}")
  } else {
    format!("{x:.7}")
      .trim_end_matches('0')
      .trim_end_matches('.')
      .to_string()
  }
}
fn maybe(x: Option<f64>) -> String {
  x.map(number).unwrap_or_else(|| "NA".into())
}

pub(super) fn summary(r: &StsumResult) -> String {
  let mut out = String::from("Survival time   Kaplan-Meier quartiles\n");
  let label = r
    .by
    .as_deref()
    .unwrap_or("Sample")
    .escape_debug()
    .to_string();
  writeln!(
    out,
    "{label:<11} {:>8} {:>8} {:>11} {:>11} {:>8} {:>8} {:>8}",
    "Subjects", "Failures", "Time at risk", "Rate", "25%", "50%", "75%"
  )
  .unwrap();
  for row in r.groups.iter().chain(std::iter::once(&r.total)) {
    let v = &row.statistics;
    let name = row
      .group
      .as_ref()
      .map_or_else(|| "Total".to_owned(), |s| format!("{s:?}"));
    writeln!(
      out,
      "{name:<11} {:>8} {:>8} {:>12} {:>11} {:>8} {:>8} {:>8}",
      row.subjects,
      v.failures,
      number(v.time_at_risk),
      number(v.incidence_rate),
      maybe(v.p25),
      maybe(v.p50),
      maybe(v.p75)
    )
    .unwrap();
  }
  out.push_str(
    "Rate is failures per unit of time at risk. NA means the curve did not reach that quartile.\n",
  );
  out
}

pub(super) fn description(r: &StdescribeResult) -> String {
  let a = &r.summary;
  let b = &r.per_subject;
  let mut out = format!(
    "{} subjects   {} records   {} subjects with gaps   {} excluded rows\n",
    a.subject_count, a.observation_count, b.subjects_with_gaps, a.sample.dropped_observations
  );
  writeln!(
    out,
    "{:<18} {:>12} {:>12} {:>10} {:>10} {:>10}",
    "Per subject", "Total", "Mean", "Min", "Median", "Max"
  )
  .unwrap();
  let mut section = |label: &str, total: Option<f64>, item: Option<&SubjectDistribution>| {
    let total = total.map(number).unwrap_or_default();
    writeln!(
      out,
      "{label:<18} {total:>12} {:>12} {:>10} {:>10} {:>10}",
      maybe(item.map(|v| v.mean)),
      maybe(item.map(|v| v.minimum)),
      maybe(item.map(|v| v.median)),
      maybe(item.map(|v| v.maximum))
    )
    .unwrap();
  };
  section(
    "Records",
    Some(a.observation_count as f64),
    Some(&b.records),
  );
  section("First entry", None, Some(&b.first_entry));
  section("Final exit", None, Some(&b.final_exit));
  section(
    "Gap time if gap",
    Some(b.total_gap_time),
    b.gap_time_if_gap.as_ref(),
  );
  section("Time at risk", Some(a.time_at_risk), Some(&b.time_at_risk));
  section("Failures", Some(a.failure_count as f64), Some(&b.failures));
  out
}
