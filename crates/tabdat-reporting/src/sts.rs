use std::fmt::Write;
use tabdat_domain::{StsCurve, StsListResult};

fn show(x: Option<f64>) -> String {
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
