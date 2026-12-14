use std::fmt::Write;
use tabdat_domain::{StsCurve, StsListResult};

pub(super) fn show(x: Option<f64>) -> String {
  match x {
    None => "NA".into(),
    Some(n) if n != 0. && !(1e-4..1e4).contains(&n.abs()) => format!("{n:.4e}"),
    Some(n) => format!("{n:.6}"),
  }
}

pub(super) fn render(r: &StsListResult) -> String {
  let method = if r.curve == StsCurve::CumulativeHazard {
    "Aalen SE, log limits"
  } else {
    "Greenwood SE, log-log limits"
  };
  let mut out = format!(
    "{}   {}% pointwise CI\n{method}   {} intervals   {} failures   {} excluded\n",
    r.curve.label(),
    r.level,
    r.summary.observation_count,
    r.summary.failure_count,
    r.summary.sample.dropped_observations
  );
  let split = r.summary.multiple_record_subjects > 0;
  for group in &r.tables {
    if let (Some(by), Some(label)) = (&r.by, &group.group) {
      writeln!(
        out,
        "\n{} = {}   {} intervals",
        by.escape_debug(),
        label.escape_debug(),
        group.intervals
      )
      .unwrap();
    }
    let split_label = if split { " Split" } else { "" };
    writeln!(
      out,
      "{:>9} {:>6} {:>5} {:>5}{} {:>10} {:>10} {:>10} {:>10}",
      "Time", "Risk", "Fail", "Cens", split_label, "Estimate", "Std. err.", "Lower", "Upper"
    )
    .unwrap();
    for p in &group.rows {
      let cont = if split {
        format!(" {:>5}", p.continued)
      } else {
        String::new()
      };
      let a = p.estimate;
      writeln!(
        out,
        "{:>9} {:>6} {:>5} {:>5}{} {:>10} {:>10} {:>10} {:>10}",
        p.time,
        p.at_risk,
        p.failures,
        p.censored,
        cont,
        show(Some(a.value)),
        show(a.standard_error),
        show(a.lower),
        show(a.upper)
      )
      .unwrap();
    }
  }
  if split {
    out.push_str("Split counts intervals continuing immediately on the same subject.\n");
  }
  out
}

pub(super) fn test(r: &tabdat_domain::StsTestResult) -> String {
  let s = &r.statistics;
  let mut out = format!(
    "{} test of equal survivor functions by {}\n{} subjects   {} failures   {} excluded\n",
    s.method.label(),
    r.by.escape_debug(),
    r.summary.subject_count,
    r.summary.failure_count,
    r.summary.sample.dropped_observations
  );
  if let Some(key) = &r.strata {
    writeln!(
      out,
      "Strata {}   {} levels",
      key.escape_debug(),
      s.strata_count
    )
    .unwrap();
  }
  writeln!(
    out,
    "{} informative of {} failure times across strata",
    s.informative_times, s.failure_times
  )
  .unwrap();
  writeln!(
    out,
    "{:<14} {:>8} {:>8} {:>12} {:>13}",
    "Group", "Subjects", "Observed", "Expected", "Score"
  )
  .unwrap();
  for (i, g) in r.groups.iter().enumerate() {
    let label = if g.label.trim().is_empty() || g.label.trim() != g.label {
      format!("{:?}", g.label)
    } else {
      g.label.escape_debug().to_string()
    };
    writeln!(
      out,
      "{:<14} {:>8} {:>8} {:>12.4} {:>13}",
      label,
      g.subjects,
      s.observed[i],
      s.expected[i],
      show(Some(s.score[i]))
    )
    .unwrap();
  }
  writeln!(
    out,
    "chi2({}) = {:.6}   Pr > chi2 = {}",
    s.df,
    s.chi_square,
    show(Some(s.p_value))
  )
  .unwrap();
  out.push_str("Observed and expected are event counts. Scores use the selected weights.\n");
  out
}
