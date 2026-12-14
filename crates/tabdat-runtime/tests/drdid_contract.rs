mod panel_support;
use panel_support::{fail, fixture, run};
use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_runtime::{RuntimeError, Session};

const DR: &str = "drdid y x w, treat(treated) post(post)";

fn sample() -> Session {
  let mut s = Session::new();
  let csv = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/drdid/pairs.csv"
  );
  run(&mut s, &format!("use \"{csv}\""));
  run(
    &mut s,
    r#"sql """SELECT id+9007199254740992::DECIMAL(38,0) AS person,
    p AS post,treated,CASE WHEN p=0 THEN y0 ELSE y1 END AS y,
    CASE WHEN p=0 THEN x END AS x, CASE WHEN p=0 THEN w END AS w
    FROM active CROSS JOIN range(2) t(p) ORDER BY p DESC, id""" into paired"#,
  );
  run(&mut s, "panel person post");
  s
}

#[test]
fn needs_data_panel_and_retained_drdid_state() {
  let mut s = Session::new();
  assert_eq!(
    fail(&mut s, DR),
    RuntimeError::NoActiveDataset { command: "drdid" }
  );
  assert!(s.initialized_capabilities().is_empty());
  let mut s = fixture();
  assert!(fail(&mut s, DR).to_string().contains("panel id time"));
  run(&mut s, "regress y x");
  let before = s.state();
  assert!(
    fail(&mut s, "estat drdid")
      .to_string()
      .contains("prior drdid")
  );
  assert_eq!(s.state(), before);
}

#[test]
fn fitted_sample_and_diagnostics_persist_without_mutating_data() {
  let mut s = sample();
  let signature = run(&mut s, "datasignature");
  let ExecutionResult::DrDid(fit) = run(&mut s, DR) else {
    panic!()
  };
  assert_eq!(fit.group_count, 144);
  assert!((fit.coefficients[0].value - 1.53028064986502).abs() < 1e-8);
  let after = s.state();
  assert_eq!(
    after.estimation.as_ref().unwrap().family(),
    EstimationFamily::DrDid
  );
  let ExecutionResult::Table(t) = run(&mut s, "estat drdid") else {
    panic!()
  };
  assert_eq!(t.headers, ["Diagnostic Metric", "Value"]);
  assert_eq!(t.rows.len(), 11);
  for (index, value) in [
    (0, "AIPW"),
    (1, "69 / 69"),
    (2, "75 / 75"),
    (3, "0.054108"),
    (6, "Yes"),
    (8, "34.377796"),
  ] {
    assert_eq!(t.rows[index][1], CellValue::Text(value.into()));
  }
  for line in [
    "estat did",
    "lincom ATT",
    "test ATT = 0",
    "predict wrong",
    "estimates store unhandled",
  ] {
    fail(&mut s, line);
    assert_eq!(s.state(), after);
  }
  assert_eq!(run(&mut s, "datasignature"), signature);
  let ExecutionResult::DrDid(fit) = run(&mut s, &format!("{DR} method(or) robust")) else {
    panic!()
  };
  assert!(fit.robust && fit.overlap.is_none());
  let ExecutionResult::Table(t) = run(&mut s, "estat drdid") else {
    panic!()
  };
  assert_eq!(t.rows.len(), 3);
  assert_eq!(t.rows[0][1], CellValue::Text("OR".into()));
}

#[test]
fn paired_refits_keep_their_seed_and_failure_clears_only_the_fit() {
  let mut s = sample();
  let first = run(
    &mut s,
    &format!("{DR} method(ipw) bootstrap(49) seed(1821)"),
  );
  assert_eq!(
    first,
    run(
      &mut s,
      &format!("{DR} method(ipw) bootstrap(49) seed(1821)")
    )
  );
  let ExecutionResult::DrDid(r) = first else {
    panic!()
  };
  assert!((r.coefficients[0].standard_error - 0.121961793908338).abs() < 1e-8);
  let signature = run(&mut s, "datasignature");
  for bad in [
    format!("{DR} bootstrap(1)"),
    format!("{DR} bootstrap(5001)"),
    "drdid y x x, treat(treated) post(post)".into(),
    "drdid y person, treat(treated) post(post)".into(),
  ] {
    run(&mut s, DR);
    assert!(matches!(
      fail(&mut s, &bad),
      RuntimeError::TreatmentFailed { .. }
    ));
    assert!(s.state().estimation.is_none());
    assert!(s.state().panel.is_some());
    fail(&mut s, "estat drdid");
    assert_eq!(run(&mut s, "datasignature"), signature);
  }
}

#[test]
fn raw_binary_validation_precedes_missing_pair_removal() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT person,post,x,w,
  CASE WHEN person=9007199254740993 THEN NULL ELSE y END AS y,
  CASE WHEN person=9007199254740993 THEN 1.0000000000000000001
    ELSE treated::DECIMAL(38,19) END AS treated FROM active""" into bad"#,
  );
  run(&mut s, "panel person post");
  assert!(fail(&mut s, DR).to_string().contains("exactly zero or one"));
}
