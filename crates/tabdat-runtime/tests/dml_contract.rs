mod panel_support;
use panel_support::{fail, fixture, run};
use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_runtime::{RuntimeError, Session};

const DML: &str = "dml linear y x1 x2 x3, treat(d) folds(5) alpha(0.04) seed(19751)";

fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/dml/input.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}

#[test]
fn dml_requires_data_and_estat_requires_the_matching_fit() {
  let mut s = Session::new();
  assert_eq!(
    fail(&mut s, DML),
    RuntimeError::NoActiveDataset { command: "dml" }
  );
  assert!(s.initialized_capabilities().is_empty());
  let mut s = fixture();
  run(&mut s, "regress y x");
  let before = s.state();
  assert!(fail(&mut s, "estat dml").to_string().contains("prior dml"));
  assert_eq!(s.state(), before);
}

#[test]
fn diagnostics_and_inference_are_bound_to_the_complete_sample() {
  let mut s = sample();
  // The omitted rows include an off-domain treatment with missing outcome.
  run(
    &mut s,
    r#"sql """SELECT * FROM active UNION ALL
  SELECT NULL,3,0,0,1 UNION ALL SELECT -1,NULL,1,1,1
  UNION ALL SELECT 2,0,NULL,1,1 UNION ALL SELECT 3,1,1,'Inf'::DOUBLE,0""" into cases"#,
  );
  let signature = run(&mut s, "datasignature");
  let ExecutionResult::Dml(r) = run(&mut s, &format!("{DML} robust")) else {
    panic!()
  };
  assert_eq!(
    r.sample.as_ref().unwrap().retained_indices,
    (0..137).collect::<Vec<_>>()
  );
  assert_eq!(r.sample.as_ref().unwrap().dropped_observations, 4);
  assert_eq!(r.df_residual, 136);
  assert!((r.coefficients[0].value - 1.5629494980034169).abs() < 1e-9);
  assert!((r.coefficients[0].standard_error.unwrap() - 0.376243949779805).abs() < 1e-9);
  assert_eq!(run(&mut s, "datasignature"), signature);
  let before = s.state();
  assert_eq!(
    before.estimation.as_ref().unwrap().family(),
    EstimationFamily::Dml
  );
  let table = run(&mut s, "estat dml");
  let ExecutionResult::Table(t) = &table else {
    panic!()
  };
  assert_eq!(t.headers, ["Diagnostic Metric", "Value"]);
  assert_eq!(t.rows.len(), 18);
  for (i, value) in [
    (0, "PARTIAL_LINEAR_DML"),
    (1, "5"),
    (2, "0.040000"),
    (5, "137"),
    (7, "1.000000"),
    (10, "19751"),
    (14, "1.199768"),
    (16, "4"),
  ] {
    assert_eq!(t.rows[i][1], CellValue::Text(value.into()));
  }
  for cmd in [
    "lincom ATE",
    "test ATE = 0",
    "predict wrong",
    "estat drdid",
    "estimates store wrong",
  ] {
    fail(&mut s, cmd);
    assert_eq!(s.state(), before);
  }
  run(&mut s, "replace x1 = 0");
  assert_eq!(run(&mut s, "estat dml"), table);
}

#[test]
fn bad_design_domain_and_seed_clear_a_fit_without_touching_data() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, d::DECIMAL(38,19)+0.0000000000000000001 AS bad,
    'abc' AS word, 0 AS constant_d FROM active""" into invalid"#,
  );
  let signature = run(&mut s, "datasignature");
  for (command, message) in [
    ("dml linear y x1, treat(bad)", "exactly zero or one"),
    ("dml linear y x1, treat(constant_d)", "both 0 and 1"),
    ("dml linear y word, treat(d)", "numeric"),
    ("dml linear y absent, treat(d)", "unknown variable"),
    ("dml linear y x1 x1, treat(d)", "distinct"),
    ("dml linear y x1, treat(d) seed(4294967296)", "4294967295"),
    ("dml linear y x1, treat(d) folds(138)", "folds"),
  ] {
    run(&mut s, DML);
    let err = fail(&mut s, command);
    assert!(err.to_string().contains(message), "{err}");
    assert!(s.state().estimation.is_none());
    fail(&mut s, "estat dml");
    assert_eq!(run(&mut s, "datasignature"), signature);
  }
}

#[test]
fn default_seed_is_reproducible_and_the_maximum_seed_is_supported() {
  let mut s = sample();
  let a = run(&mut s, "dml linear y x1 x2, treat(d)");
  assert_eq!(a, run(&mut s, "dml linear y x1 x2, treat(d) seed(0)"));
  let ExecutionResult::Dml(r) = run(
    &mut s,
    "dml linear y x1 x2 x3, treat(d) folds(3) seed(4294967295) noconstant alpha(0.1)",
  ) else {
    panic!()
  };
  assert!(!r.include_intercept);
  assert!((r.coefficients[0].value - 4.015658652277608).abs() < 1e-9);
}
