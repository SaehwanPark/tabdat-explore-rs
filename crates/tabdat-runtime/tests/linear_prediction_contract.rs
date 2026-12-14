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
fn selected_weighted_interacted_and_instrumented_indices_match_r() {
  let csv = include_str!("../../tabdat-stats/tests/fixtures/linear_prediction/expected.csv");
  let mut lines = csv.lines();
  let names: Vec<_> = lines.next().unwrap().split(',').collect();
  let reference: Vec<Vec<f64>> = lines
    .map(|l| l.split(',').map(|s| s.parse().unwrap()).collect())
    .collect();
  assert_eq!(reference.len(), 48);
  let mut checks = 0;
  for (key, fit) in [
    ("ols", "regress y w x if id <= 44"),
    ("wls", "regress y w x, wls(precision)"),
    ("gls", "regress y w x, gls(variance) robust"),
    ("cluster", "regress y w x, cluster(g) noconstant"),
    ("factor", "regress y i.site##c.x, robust"),
    ("iv", "ivregress 2sls y w, endog(x) iv(z)"),
    ("ivrobust", "ivregress 2sls y w, endog(x) iv(z) robust"),
    ("ivcluster", "ivregress 2sls y w, endog(x) iv(z) cluster(g)"),
  ] {
    let mut s = sample();
    run(&mut s, "label variable x \"current x\"");
    run(&mut s, fit);
    run(&mut s, "drop g y z variance precision");
    let before = s.state();
    let p = s.active_dataset().unwrap().columns.len();
    run(&mut s, "predict mean_x, xb interval level(90)");
    run(&mut s, "predict uncertainty, stdp");
    run(&mut s, "predict equivalent, xb se");
    run(&mut s, "predict ordinary, xb");
    let start = names.iter().position(|n| *n == key).unwrap();
    let data = rows(&mut s);
    assert_eq!(data.len(), reference.len());
    for (i, (row, expected)) in data.iter().zip(&reference).enumerate() {
      // R reference uses direct matrix formulas with 15-place CSV inputs.
      // Allow QR/normal-equation differences and Student-t tail inversion.
      for (j, k) in [0, 3, 1, 2].iter().enumerate() {
        let a = value(&row[p + k]);
        let b = expected[start + j];
        assert!(
          (a - b).abs() <= 3e-11 * (1. + b.abs()),
          "{key} row {i} field {j}: {a} vs {b}"
        );
        checks += 1;
      }
      assert_eq!(row[p + 3], row[p + 4]);
      assert!((value(&row[p]) - value(&row[p + 5])).abs() < 1e-12);
    }
    assert_eq!(s.state().labels, before.labels);
    assert_eq!(s.state().estimation, before.estimation);
  }
  assert_eq!(checks, 1536);
}

#[test]
fn unseen_levels_missing_cells_and_current_edits_preserve_the_owned_design() {
  let mut s = sample();
  run(&mut s, "regress y i.g##c.x if g < 9, robust");
  run(&mut s, "replace x = NULL if id == 2");
  run(&mut s, "predict a, xb interval");
  run(&mut s, "predict b, stdp");
  let initial = rows(&mut s);
  let p = initial[0].len() - 4;
  for (i, row) in initial.iter().enumerate() {
    let missing = i == 1 || (i + 1) % 9 == 0;
    assert!(row[p..].iter().all(|x| (*x == CellValue::Null) == missing));
  }
  run(&mut s, "replace x = x + 3 if id == 1");
  run(&mut s, "predict changed, xb interval");
  let updated = rows(&mut s);
  assert_ne!(updated[0][p], updated[0][p + 4]);
  assert_eq!(updated[2][p], updated[2][p + 4]);
  run(&mut s, "drop if id > 0");
  run(&mut s, "predict empty_fit, xb interval");
  run(&mut s, "predict empty_se, stdp");
  assert_eq!(s.active_dataset().unwrap().row_count, 0);
}

#[test]
fn conflicts_missing_columns_and_overflow_publish_nothing() {
  let mut s = sample();
  run(&mut s, "label variable x \"current x\"");
  run(&mut s, "generate taken_UPPER = 0");
  assert!(matches!(
    fail(&mut s, "predict p, stdp"),
    RuntimeError::LinearPredictionFailed { .. }
  ));
  run(&mut s, "regress y w x");
  for line in ["predict X, stdp", "predict taken, xb interval"] {
    assert!(matches!(
      fail(&mut s, line),
      RuntimeError::PredictTargetExists { .. }
    ));
  }
  run(
    &mut s,
    r#"sql """SELECT *, CASE WHEN id=48 THEN 1.79e308 ELSE x END AS huge FROM active ORDER BY id""" into current_x"#,
  );
  run(&mut s, "drop x");
  run(&mut s, "rename huge x");
  run(&mut s, "label variable x \"current x\"");
  assert!(matches!(
    fail(&mut s, "predict p, xb interval"),
    RuntimeError::LinearPredictionFailed { .. }
  ));
  run(&mut s, "drop w");
  assert!(matches!(
    fail(&mut s, "predict p, xb se"),
    RuntimeError::PredictUnknownVariable { .. }
  ));
  run(&mut s, "generate event = 0");
  run(&mut s, "replace event = 1 if g <= 4");
  for (model, expected) in [
    ("logit", RuntimeError::PredictLogitUnsupported),
    ("probit", RuntimeError::PredictBinaryUnsupported),
  ] {
    run(&mut s, &format!("{model} event z"));
    for opts in ["xb interval", "xb se", "stdp"] {
      assert_eq!(fail(&mut s, &format!("predict p, {opts}")), expected);
    }
    run(&mut s, &format!("predict p_{model}, pr interval"));
  }
}

#[test]
fn an_active_table_and_numeric_continuous_predictors_are_required() {
  let mut s = Session::new();
  assert_eq!(
    s.execute(parse_command("predict sem, stdp").unwrap())
      .unwrap_err(),
    RuntimeError::NoActiveDataset { command: "predict" }
  );
  let mut s = sample();
  run(&mut s, "regress y i.site##c.x");
  run(
    &mut s,
    r#"sql """SELECT site, CAST(x AS VARCHAR) AS x FROM active ORDER BY id""" into text_x"#,
  );
  assert!(matches!(
    fail(&mut s, "predict fitted, xb interval"),
    RuntimeError::LinearPredictionFailed { .. }
  ));
}
