use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};

use tabdat_domain::{EstimationFamily, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

static NEXT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct PanelRow {
  id: String,
  year: i64,
  y: Option<f64>,
  x: f64,
}

struct Fixture(PathBuf);

impl Fixture {
  fn new(csv: &str) -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-difference-gmm-runtime-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    fs::write(path.join("panel.csv"), csv).unwrap();
    Self(path)
  }

  fn load(&self) -> Session {
    let mut session = Session::new();
    run(
      &mut session,
      &format!("use \"{}\"", self.0.join("panel.csv").display()),
    );
    session
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session.execute(parse_command(text).unwrap()).unwrap()
}

fn fail(session: &mut Session, text: &str) -> RuntimeError {
  session.execute(parse_command(text).unwrap()).unwrap_err()
}

fn close(actual: f64, expected: f64) {
  assert!(
    (actual - expected).abs() <= 1e-10 + 1e-9 * expected.abs(),
    "{actual:.17e} != {expected:.17e}"
  );
}

fn panel_rows() -> Vec<PanelRow> {
  let mut rows = Vec::new();
  for (unit, id) in ["A", "B", "C", "D", "E", "F"].into_iter().enumerate() {
    for step in 0..12 {
      if id == "B" && step == 4 {
        continue;
      }
      let y = 2.0
        + 0.7 * unit as f64
        + 0.9 * step as f64
        + 0.2 * ((unit * 5 + step * step * 3 + step * 7) % 13) as f64;
      let x = -1.0
        + 0.4 * unit as f64
        + 0.3 * step as f64
        + 0.15 * ((unit * 11 + step * 7 + step * step * 2) % 17) as f64;
      rows.push(PanelRow {
        id: id.to_string(),
        year: 2000 + step as i64,
        y: (id != "B" || step != 8).then_some(y),
        x,
      });
    }
  }
  rows
}

fn panel_csv(mut rows: Vec<PanelRow>) -> String {
  rows.reverse();
  let mut csv = String::from("id,year,y,x\n");
  for row in rows {
    csv.push_str(&format!(
      "{},{},{},{}\n",
      row.id,
      row.year,
      row.y.map_or_else(String::new, |value| value.to_string()),
      row.x
    ));
  }
  csv
}

fn source_rows() -> Vec<PanelRow> {
  let mut rows = panel_rows();
  rows.reverse();
  rows
}

fn value(rows: &[PanelRow], id: &str, year: i64, y: bool) -> Option<f64> {
  rows
    .iter()
    .find(|row| row.id == id && row.year == year)
    .and_then(|row| if y { row.y } else { Some(row.x) })
}

fn fit_command(options: &str) -> String {
  format!("xtabond y x, id(id) time(year) {options}")
}

#[test]
fn collapsed_robust_difference_gmm_keeps_exact_periods_instruments_and_source_order() {
  let rows = source_rows();
  let fixture = Fixture::new(&panel_csv(panel_rows()));
  let mut session = fixture.load();
  let before = session.state();
  let signature = run(&mut session, "datasignature");

  let ExecutionResult::DifferenceGmm(report) =
    run(&mut session, &fit_command("maxlag=4 collapse robust"))
  else {
    panic!("expected difference-GMM report")
  };

  assert_eq!(report.outcome, "y");
  assert_eq!(report.id_variable, "id");
  assert_eq!(report.time_variable, "year");
  assert_eq!(report.candidate_rows, rows.len());
  assert_eq!(report.retained_units, 6);
  assert!(!report.two_step);
  assert_eq!(report.covariance_method, "one_step_unit_robust");
  assert_eq!(
    report
      .coefficients
      .iter()
      .map(|coefficient| coefficient.name.as_str())
      .collect::<Vec<_>>(),
    ["L1.y", "x"]
  );
  assert_eq!(report.instrument_names, ["L2.y", "L3.y", "L4.y", "D.x"]);
  assert_eq!(report.covariance.len(), 2);
  assert!(report.covariance.iter().all(|row| row.len() == 2));
  assert!(report.overidentification.is_none());
  assert!(report.equations.len() > 20);
  assert!(
    report
      .equations
      .windows(2)
      .all(|pair| pair[0].source_row < pair[1].source_row)
  );

  let coefficients: Vec<_> = report
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .collect();
  for equation in &report.equations {
    let fitted = equation
      .design
      .iter()
      .zip(&coefficients)
      .map(|(x, beta)| x * beta)
      .sum::<f64>();
    close(equation.fitted_difference, fitted);
    close(
      equation.response_difference - equation.fitted_difference,
      equation.residual,
    );
    assert_eq!(equation.instruments.len(), report.instrument_names.len());
  }

  let b2007 = report
    .equations
    .iter()
    .find(|equation| equation.unit == "B" && equation.time == 2007)
    .expect("gap-surviving B/2007 equation");
  let y2007 = value(&rows, "B", 2007, true).unwrap();
  let y2006 = value(&rows, "B", 2006, true).unwrap();
  let y2005 = value(&rows, "B", 2005, true).unwrap();
  let y2003 = value(&rows, "B", 2003, true).unwrap();
  let dx2007 = value(&rows, "B", 2007, false).unwrap() - value(&rows, "B", 2006, false).unwrap();
  close(b2007.response_difference, y2007 - y2006);
  close(b2007.design[0], y2006 - y2005);
  close(b2007.design[1], dx2007);
  assert_eq!(b2007.instruments.len(), 4);
  close(b2007.instruments[0], y2005);
  assert_eq!(b2007.instruments[1], 0.0);
  close(b2007.instruments[2], y2003);
  close(b2007.instruments[3], dx2007);
  assert_eq!(
    b2007.source_row,
    rows
      .iter()
      .position(|row| row.id == "B" && row.year == 2007)
      .unwrap()
      + 1
  );

  for time in [2005, 2006, 2008, 2009, 2010] {
    assert!(
      !report
        .equations
        .iter()
        .any(|equation| equation.unit == "B" && equation.time == time),
      "unexpected B equation times: {:?}",
      report
        .equations
        .iter()
        .filter(|equation| equation.unit == "B")
        .map(|equation| equation.time)
        .collect::<Vec<_>>()
    );
  }
  assert!(
    report
      .equations
      .iter()
      .any(|equation| equation.unit == "B" && equation.time == 2011)
  );
  assert_eq!(
    session.state().estimation.as_ref().unwrap().family(),
    EstimationFamily::DynamicPanel
  );
  assert_eq!(session.state().active_dataset, before.active_dataset);
  assert_eq!(run(&mut session, "datasignature"), signature);
  assert_eq!(report.serial_correlation.len(), 2);
  for (order, test) in (1..=2).zip(&report.serial_correlation) {
    let pairs = report
      .equations
      .iter()
      .filter(|row| {
        report
          .equations
          .iter()
          .any(|previous| previous.unit == row.unit && previous.time + order as i64 == row.time)
      })
      .count();
    assert_eq!(test.order, order);
    assert_eq!(test.pairs, pairs);
    assert!(test.statistic.unwrap().is_finite());
  }
  let before_diagnostics = session.state();
  let ExecutionResult::DifferenceGmmSerialCorrelation(tests) = run(&mut session, "estat abond")
  else {
    panic!("expected retained panel diagnostics");
  };
  assert_eq!(tests.tests, report.serial_correlation);
  assert_eq!(session.state(), before_diagnostics);
}

#[test]
fn serial_diagnostics_report_unavailable_when_each_unit_has_one_equation() {
  let rows = panel_rows()
    .into_iter()
    .filter(|row| row.year <= 2002)
    .collect();
  let fixture = Fixture::new(&panel_csv(rows));
  let mut session = fixture.load();
  assert_eq!(
    fail(&mut session, "estat abond"),
    RuntimeError::EstatAbondRequiresPriorFit
  );
  let ExecutionResult::DifferenceGmm(report) =
    run(&mut session, "xtabond y, id(id) time(year) collapse robust")
  else {
    panic!("expected a valid difference-GMM fit");
  };
  assert_eq!(report.equations.len(), report.retained_units);
  assert_eq!(report.serial_correlation.len(), 2);
  assert!(
    report
      .serial_correlation
      .iter()
      .all(|test| { test.pairs == 0 && test.statistic.is_none() && test.p_value.is_none() })
  );
}

#[test]
fn timed_covariate_instruments_use_exact_prior_levels() {
  let source = source_rows();
  let fixture = Fixture::new(&panel_csv(panel_rows()));
  let mut session = fixture.load();
  for (role, first_lag) in [("predetermined", 1), ("endogenous", 2)] {
    let ExecutionResult::DifferenceGmm(report) = run(
      &mut session,
      &fit_command(&format!("maxlag(4) collapse {role}(x) robust")),
    ) else {
      panic!("expected a fit with declared timing");
    };
    let names = ["L2.y", "L3.y", "L4.y"]
      .into_iter()
      .map(str::to_owned)
      .chain((first_lag..=4).map(|lag| format!("L{lag}.x")))
      .collect::<Vec<_>>();
    assert_eq!(report.instrument_names, names);
    let equation = report
      .equations
      .iter()
      .find(|row| row.unit == "B" && row.time == 2007)
      .expect("B/2007 remains in the sample");
    for (lag, &actual) in (first_lag..=4).zip(&equation.instruments[3..]) {
      close(
        actual,
        value(&source, "B", 2007 - lag, false).unwrap_or(0.0),
      );
    }
  }
}

#[test]
fn system_gmm_preserves_exact_level_history_and_disjoint_instruments() {
  let source = source_rows();
  let fixture = Fixture::new(&panel_csv(panel_rows()));
  let mut session = fixture.load();
  let signature = run(&mut session, "datasignature");
  let ExecutionResult::DifferenceGmm(report) = run(
    &mut session,
    &fit_command("maxlag(3) collapse system predetermined(x) timeeffects"),
  ) else {
    panic!("expected system GMM");
  };
  assert!(report.system);
  assert_eq!(report.covariance_method, "one_step_unit_robust");
  assert!(report.overidentification.is_none());
  assert!(report.level_equations.len() > report.equations.len());
  assert_eq!(
    report.time_effect_periods,
    (2001..=2011).collect::<Vec<_>>()
  );
  assert_eq!(
    &report.instrument_names[..7],
    [
      "L2.y",
      "L3.y",
      "L1.x",
      "L2.x",
      "L3.x",
      "level:L1.D.y",
      "level:L1.D.x"
    ]
  );
  for pair in report.level_equations.windows(2) {
    assert!(pair[0].source_row < pair[1].source_row);
  }
  for row in &report.level_equations {
    let raw = &source[row.source_row - 1];
    assert_eq!((&raw.id, raw.year), (&row.unit, row.time));
    close(row.response_level, raw.y.unwrap());
    close(
      row.design[0],
      value(&source, &row.unit, row.time - 1, true).unwrap(),
    );
    close(row.design[1], raw.x);
    assert_eq!(row.instruments[..5], [0.0; 5]);
    for (column, outcome) in [(5, true), (6, false)] {
      let start = value(&source, &row.unit, row.time - 2, outcome);
      let end = value(&source, &row.unit, row.time - 1, outcome);
      close(
        row.instruments[column],
        end.zip(start).map_or(0.0, |(a, b)| a - b),
      );
    }
    assert_eq!(row.instruments[7..], row.design[2..]);
  }
  for row in &report.equations {
    assert!(row.instruments[5..].iter().all(|&z| z == 0.0));
    for (&period, &indicator) in report.time_effect_periods.iter().zip(&row.design[2..]) {
      assert_eq!(
        indicator,
        f64::from(i32::from(period == row.time) - i32::from(period == row.time - 1))
      );
    }
  }
  let earliest = &report
    .level_equations
    .iter()
    .find(|row| row.unit == "B" && row.time == 2001)
    .unwrap();
  assert_eq!(earliest.instruments[5..7], [0.0, 0.0]);
  assert!(
    report
      .level_equations
      .iter()
      .all(|row| row.unit != "B" || ![2004, 2005, 2008, 2009].contains(&row.time))
  );
  assert_eq!(signature, run(&mut session, "datasignature"));
}

#[test]
fn period_effect_predictions_use_only_retained_periods() {
  let fixture = Fixture::new(&panel_csv(panel_rows()));
  let mut session = fixture.load();
  let ExecutionResult::DifferenceGmm(report) = run(
    &mut session,
    &fit_command("maxlag(2) collapse timeeffects robust"),
  ) else {
    panic!("expected a fit with period effects");
  };
  assert_eq!(
    report.time_effect_periods,
    (2002..=2011).collect::<Vec<_>>()
  );
  for row in &report.equations {
    let flags = report
      .time_effect_periods
      .iter()
      .map(|&year| f64::from(u8::from(year == row.time)))
      .collect::<Vec<_>>();
    assert_eq!(&row.design[2..], &flags);
    assert_eq!(&row.instruments[2..], &flags);
  }
  run(&mut session, "replace year = year + 100");
  run(&mut session, "predict future, xb");
  let ExecutionResult::Table(table) = run(
    &mut session,
    "sql \"\"\"SELECT count(future) FROM active\"\"\"",
  ) else {
    panic!("expected a prediction count");
  };
  assert_eq!(
    table.rows,
    vec![vec![tabdat_domain::CellValue::SignedInteger(0)]]
  );
}

#[test]
fn uncollapsed_second_lag_uses_period_specific_instruments() {
  let fixture = Fixture::new(&panel_csv(panel_rows()));
  let mut session = fixture.load();

  let ExecutionResult::DifferenceGmm(report) = run(
    &mut session,
    &fit_command("lags=2 instlag=3 maxlag=4 robust"),
  ) else {
    panic!("expected difference-GMM report")
  };

  assert_eq!(
    report
      .coefficients
      .iter()
      .map(|coefficient| coefficient.name.as_str())
      .collect::<Vec<_>>(),
    ["L1.y", "L2.y", "x"]
  );
  assert!(!report.instrument_names.is_empty());
  assert!(report.instrument_names.iter().any(|name| name == "D.x"));
  assert!(
    report
      .instrument_names
      .iter()
      .any(|name| name == "2007:L3.y")
  );
  assert!(
    report
      .instrument_names
      .iter()
      .all(|name| name == "D.x" || name.contains(":L"))
  );
  assert!(
    report
      .instrument_names
      .iter()
      .filter(|name| name.as_str() != "D.x")
      .all(|name| name.contains(":L3.y") || name.contains(":L4.y"))
  );
  assert!(report.equations.iter().all(|equation| {
    equation.design.len() == 3 && equation.instruments.len() == report.instrument_names.len()
  }));
}

#[test]
fn duplicate_rank_and_unknown_schema_failures_clear_fit_without_changing_data() {
  let valid = Fixture::new(&panel_csv(panel_rows()));
  let mut fitted = valid.load();
  run(&mut fitted, &fit_command("maxlag=4 collapse robust"));
  let before = fitted.state();
  let signature = run(&mut fitted, "datasignature");
  let error = fail(
    &mut fitted,
    "xtabond y missing, id(id) time(year) maxlag=4 collapse robust",
  )
  .to_string();
  assert!(error.contains("unknown variable"), "{error}");
  assert!(fitted.state().estimation.is_none());
  assert_eq!(fitted.state().active_dataset, before.active_dataset);
  assert_eq!(run(&mut fitted, "datasignature"), signature);

  let mut duplicate_csv = panel_csv(panel_rows());
  duplicate_csv.push_str("A,2000,999,999\n");
  let duplicate = Fixture::new(&duplicate_csv);
  let mut duplicate_session = duplicate.load();
  let error = fail(
    &mut duplicate_session,
    &fit_command("maxlag=4 collapse robust"),
  )
  .to_string();
  assert!(error.contains("duplicate panel key"), "{error}");
  assert!(duplicate_session.state().estimation.is_none());

  let mut rank_rows = panel_rows();
  for row in &mut rank_rows {
    row.x = 1.0;
  }
  let rank = Fixture::new(&panel_csv(rank_rows));
  let mut rank_session = rank.load();
  let before = rank_session.state();
  let error = fail(&mut rank_session, &fit_command("maxlag=4 collapse robust")).to_string();
  assert!(
    error.contains("singular") || error.contains("rank") || error.contains("positive"),
    "{error}"
  );
  assert!(rank_session.state().estimation.is_none());
  assert_eq!(rank_session.state().active_dataset, before.active_dataset);
}

#[test]
fn panel_defaults_supply_both_dynamic_keys_without_overriding_partial_options() {
  let fixture = Fixture::new(&panel_csv(panel_rows()));
  let mut s = fixture.load();
  let expected = run(&mut s, &fit_command("maxlag=4 collapse robust"));
  run(&mut s, "panel id year");
  let declared = run(&mut s, "xtabond y x, maxlag=4 collapse robust");
  assert_eq!(declared, expected);
  fail(&mut s, "xtabond y x, id(id) maxlag=4 collapse robust");
  assert!(s.state().estimation.is_none());
  assert!(s.state().panel.is_some());
}
