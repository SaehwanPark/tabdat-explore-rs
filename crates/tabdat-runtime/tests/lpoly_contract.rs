use tabdat_domain::{CellValue, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/linear_prediction/design.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
fn fail(s: &mut Session, line: &str) -> RuntimeError {
  let before = s.state();
  let signature = run(s, "datasignature");
  let error = s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(s.state(), before);
  assert_eq!(run(s, "datasignature"), signature);
  error
}
fn rows(s: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(h) = run(s, "head 50") else {
    panic!()
  };
  h.rows
}
fn value(cell: &CellValue) -> f64 {
  let CellValue::Float(x) = cell else {
    panic!("expected DOUBLE, received {cell:?}")
  };
  *x
}

#[test]
fn training_and_grid_are_independent_and_observation_order_is_preserved() {
  let mut s = sample();
  run(&mut s, "regress y x");
  run(
    &mut s,
    r#"sql """
    SELECT i,x,y,loc FROM (VALUES
      (1,1.,3.,2.), (2,2.,5.,NULL), (3,1.,1.,10.),
      (4,3.,7.,1.), (5,4.,NULL,2.), (6,NULL,14.,3.),
      (7,CAST('inf' AS DOUBLE),8.,CAST('-inf' AS DOUBLE)),
      (8,13.,CAST('NaN' AS DOUBLE),1.)) AS inputs(i,x,y,loc)
    ORDER BY i""" into local_data"#,
  );
  run(&mut s, "label variable i \"original\"");
  let before = s.state();
  let ExecutionResult::Lpoly(r) = run(
    &mut s,
    "lpoly y x, bwidth(2) kernel(epan2) at(loc) degree(1) generate(fit) se(s) slope(d) slopese(ds) neighbors(n)",
  ) else {
    panic!()
  };
  assert_eq!(r.sample.retained_indices, [0, 1, 2, 3]);
  assert_eq!(r.sample.total_observations, 8);
  assert_eq!(r.sample.dropped_observations, 4);
  assert_eq!((r.evaluation_rows, r.fitted_rows, r.se_rows), (6, 5, 4));
  assert_eq!((r.empty_windows, r.singular_windows), (1, 0));
  assert_eq!((r.min_neighbors, r.max_neighbors), (0, 4));
  assert_eq!(s.state().labels, before.labels);
  assert!(before.estimation.is_some());
  assert_eq!(s.state().estimation, before.estimation);
  let data = rows(&mut s);
  assert_eq!(data.len(), 8);
  for (i, r) in data.iter().enumerate() {
    assert_eq!(r[0], CellValue::SignedInteger((i + 1) as i128));
  }
  for i in [1, 6] {
    assert_eq!(data[i][4..], vec![CellValue::Null; 5]);
  }
  assert_eq!(&data[0][4..], &data[4][4..]);
  assert_eq!(&data[3][4..], &data[7][4..]);
  assert_eq!(value(&data[0][8]), 4.);
  assert_eq!(data[2][4..8], vec![CellValue::Null; 4]);
  assert_eq!(value(&data[2][8]), 0.);
  assert!((value(&data[3][4]) - 2.).abs() < 1e-12);
  assert!((value(&data[3][6]) - 3.).abs() < 1e-12);
  assert!((value(&data[5][4]) - 7.).abs() < 1e-12);
  assert!((value(&data[5][6]) - 2.).abs() < 1e-12);
  assert_eq!(data[5][5], CellValue::Null);
  assert_eq!(data[5][7], CellValue::Null);
  assert_eq!(value(&data[5][8]), 2.);
  run(&mut s, r#"sql """SELECT i FROM active""" into just_keys"#);
  run(&mut s, "use local_data");
  let restored = rows(&mut s);
  for (a, b) in restored.iter().zip(data) {
    assert_eq!(a[4..], b[4..]);
  }
}

#[test]
fn default_evaluation_scores_missing_outcomes_and_never_replaces_a_singular_line_with_a_mean() {
  let mut s = sample();
  run(&mut s, "panel g id");
  run(&mut s, "replace y = NULL if id == 4");
  let before = s.state();
  let ExecutionResult::Lpoly(c) = run(
    &mut s,
    "lpoly y g, bwidth(1) kernel(epan2) gen(mu) neighbors(c)",
  ) else {
    panic!()
  };
  let ExecutionResult::Lpoly(l) = run(
    &mut s,
    "lpoly y g, bwidth(1) kernel(epan2) gen(b) degree(1) slope(d) neighbors(support)",
  ) else {
    panic!()
  };
  assert_eq!(s.state().panel, before.panel);
  assert_eq!(c.fitted_rows, 48);
  assert_eq!(c.sample.retained_indices.len(), 47);
  assert_eq!(
    (l.fitted_rows, l.singular_windows, l.empty_windows),
    (0, 48, 0)
  );
  let data = rows(&mut s);
  assert_eq!(data[3][9], data[12][9]);
  assert_eq!(value(&data[3][10]), 4.);
  for r in data {
    assert_eq!(r[11], CellValue::Null);
    assert_eq!(r[12], CellValue::Null);
    assert_eq!(r[10], r[13]);
  }
}

#[test]
fn failures_do_not_change_data_labels_panel_or_retained_fit() {
  let mut s = sample();
  run(&mut s, "label variable x \"predictor\"");
  run(&mut s, "panel g id");
  run(&mut s, "regress y w");
  for cmd in [
    "lpoly y site, bwidth(1) kernel(epan2) gen(m)",
    "lpoly y x, bwidth(1) kernel(epan2) gen(m) at(absent)",
    "lpoly y x, bwidth(1) kernel(epan2) gen(m) se(s) neighbors(ID)",
  ] {
    assert!(matches!(fail(&mut s, cmd), RuntimeError::LpolyFailed(_)));
  }
  let line = "lpoly y x, bwidth(2) kernel(epan2) gen(m) se(s)";
  let mut invalid = parse_command(line).unwrap();
  let tabdat_domain::Command::Lpoly { ref mut command } = invalid else {
    panic!()
  };
  command.degree = 2;
  let before = s.state();
  assert!(matches!(
    s.execute(invalid),
    Err(RuntimeError::LpolyFailed(_))
  ));
  assert_eq!(s.state(), before);
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES (0.0::DOUBLE,-1.),(1e-310,1.)) t(x,y)""" into tiny"#,
  );
  assert!(matches!(
    fail(&mut s, &format!("{line} degree(1) slope(d)")),
    RuntimeError::LpolyFailed(_)
  ));
  run(&mut s, "replace y = NULL");
  assert!(matches!(fail(&mut s, line), RuntimeError::LpolyFailed(_)));
  run(&mut s, "drop if x >= 0");
  assert!(matches!(fail(&mut s, line), RuntimeError::LpolyFailed(_)));
}

#[test]
fn limit_work_on_distinct_evaluations_allow_duplicate_locations() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT i, i%5 AS location FROM range(5001) r(i)""" into many"#,
  );
  let line = "lpoly i i, bwidth(3) kernel(epan2) generate(fit)";
  assert!(matches!(fail(&mut s, line), RuntimeError::LpolyFailed(_)));
  let ExecutionResult::Lpoly(r) = run(&mut s, &format!("{line} at(location)")) else {
    panic!()
  };
  assert_eq!(r.fitted_rows, 5001);
}
