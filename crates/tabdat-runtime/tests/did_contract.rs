mod panel_support;
use panel_support::{fail, fixture, run};
use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_runtime::{RuntimeError, Session};

const DID: &str = "did wage exposure, treat(treated) post(post)";

fn paired() -> Session {
  let mut s = fixture();
  // The original Python CLI workflow with a fifth, incomplete person.
  run(
    &mut s,
    r#"sql """SELECT (firm+9007199254740992::DECIMAL(38,0)) AS id,*
    FROM (VALUES (1,2020,10.2,0,0,1.1),(1,2021,11.0,0,1,0.8),
      (2,2020,9.8,0,0,1.0),(2,2021,10.7,0,1,1.2),
      (3,2020,10.1,1,0,0.9),(3,2021,12.8,1,1,1.3),
      (4,2020,9.9,1,0,1.0),(4,2021,12.6,1,1,1.1),
      (5,2020,NULL,0,0,1.0),(5,2021,14.1,0,1,1.1))
    q(firm,year,wage,treated,post,exposure)""" into firms"#,
  );
  run(&mut s, "panel id year");
  s
}

#[test]
fn did_and_estat_require_declared_data_and_a_retained_model() {
  let mut s = Session::new();
  assert_eq!(
    fail(&mut s, DID),
    RuntimeError::NoActiveDataset { command: "did" }
  );
  assert!(s.initialized_capabilities().is_empty());
  let mut s = fixture();
  assert!(fail(&mut s, DID).to_string().contains("panel id time"));
  run(&mut s, "regress y x");
  let before = s.state();
  assert!(fail(&mut s, "estat did").to_string().contains("prior did"));
  assert_eq!(s.state(), before);
}

#[test]
fn diagnostics_use_the_fitted_sample_and_prediction_reads_current_inputs() {
  let mut s = paired();
  let ExecutionResult::Did(r) = run(&mut s, &format!("{DID} robust")) else {
    panic!()
  };
  assert_eq!(
    (
      r.group_count,
      r.period_count,
      r.observation_count,
      r.complete_observations
    ),
    (4, 2, 8, 9)
  );
  assert_eq!(r.sample.retained_indices, (0..8).collect::<Vec<_>>());
  assert_eq!(r.df_residual, 1);
  assert_eq!(
    r.covariance.parameter_names,
    ["exposure", "did_interaction"]
  );
  let after = s.state();
  assert_eq!(
    after.estimation.as_ref().unwrap().family(),
    EstimationFamily::Did
  );
  let table = run(&mut s, "estat did");
  let ExecutionResult::Table(report) = &table else {
    panic!()
  };
  assert_eq!(report.rows.len(), 16);
  let CellValue::Float(raw) = report.rows[15][2] else {
    panic!()
  };
  assert!((raw - 1.85).abs() < 1e-10);
  assert!((raw - r.coefficients[1].value).abs() > 1e-4);
  let ExecutionResult::Lincom(linear) = run(&mut s, "lincom did_interaction") else {
    panic!()
  };
  assert_eq!(linear.estimate, r.coefficients[1].value);
  assert_eq!(linear.df_residual, Some(1));
  run(&mut s, "test did_interaction = 0");
  fail(&mut s, "lincom intercept");
  run(&mut s, "replace exposure = 2 if firm == 1");
  run(&mut s, "replace exposure = null if firm == 2");
  run(&mut s, "predict component");
  assert_eq!(run(&mut s, "estat did"), table);
  assert_eq!(s.state().estimation, after.estimation);
  let ExecutionResult::Head(h) = run(&mut s, "head 10") else {
    panic!()
  };
  assert_eq!(
    h.rows[0].last(),
    Some(&CellValue::Float(2. * r.coefficients[0].value))
  );
  assert_eq!(h.rows[2].last(), Some(&CellValue::Null));
  assert_eq!(
    h.rows[8].last(),
    Some(&CellValue::Float(r.coefficients[0].value))
  );
  let state = s.state();
  for line in ["predict component", "predict other, residuals"] {
    fail(&mut s, line);
    assert_eq!(s.state(), state);
  }
  run(&mut s, "panel clear");
  fail(&mut s, "predict wrong");
  assert_eq!(s.state().estimation, after.estimation);
}

#[test]
fn cluster_tracks_panel_identity_and_failure_clears_only_the_current_fit() {
  let mut s = paired();
  run(&mut s, "panel id post");
  let cmd = format!("{DID} cluster(id)");
  for invalid in [
    format!("{DID} cluster(firm)"),
    "did wage firm, treat(treated) post(post)".into(),
    "did wage exposure exposure, treat(treated) post(post)".into(),
    "did wage name, treat(treated) post(post)".into(),
  ] {
    let ExecutionResult::Did(r) = run(&mut s, &cmd) else {
      panic!()
    };
    assert_eq!(r.inference_degrees_of_freedom, 3);
    let ExecutionResult::Lincom(l) = run(&mut s, "lincom did_interaction") else {
      panic!()
    };
    assert_eq!(l.df_residual, Some(3));
    let signature = run(&mut s, "datasignature");
    assert!(matches!(
      fail(&mut s, &invalid),
      RuntimeError::TreatmentFailed { .. }
    ));
    assert!(s.state().estimation.is_none());
    fail(&mut s, "estat did");
    assert_eq!(run(&mut s, "datasignature"), signature);
    assert!(s.state().panel.is_some());
  }
}

#[test]
fn mixed_assignment_staggering_inexact_flags_and_invalid_times_fail() {
  for (expr, message) in [
    (
      "CASE WHEN firm=1 AND post=0 THEN 1 ELSE treated END AS d,post AS p,year AS t",
      "constant",
    ),
    (
      "treated AS d,CASE WHEN firm=1 THEN 1 ELSE post END AS p,year AS t",
      "common",
    ),
    ("treated AS d,1-post AS p,year AS t", "change once"),
    ("treated AS d,post AS p,year+0.5 AS t", "integer"),
    (
      "treated AS d,post::DECIMAL(38,19)+0.0000000000000000001 AS p,year AS t",
      "exactly zero",
    ),
  ] {
    let mut s = paired();
    run(
      &mut s,
      &format!(r#"sql """SELECT *,{expr} FROM active""" into invalid"#),
    );
    run(&mut s, "panel id t");
    let error = fail(&mut s, "did wage, treat(d) post(p)");
    assert!(error.to_string().contains(message), "{expr} {error}");
  }
}
