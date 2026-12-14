mod panel_support;
use panel_support::{fail, fixture, run};
use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_language::{Command, XtLogitCommand, parse_command};
use tabdat_runtime::{RuntimeError, Session};

fn pairs() -> Session {
  let mut s = fixture();
  run(
    &mut s,
    r#"sql """SELECT (9007199254740992::DECIMAL(38,0)+i) AS id,*
    FROM (VALUES (0,1,0,0.),(1,1,0,0.),(2,1,1,0.),(0,2,1,1.),(1,2,1,1.),(2,2,0,1.),
    (3,1,1,2.),(3,2,1,3.),(4,1,0,2.),(4,2,0,4.),(5,1,NULL,1.),(5,2,4,NULL))
    q(i,t,y,x)""" into pairs"#,
  );
  run(&mut s, "panel id t");
  s
}

#[test]
fn xtlogit_preserves_parser_and_requires_declared_panel() {
  assert_eq!(
    parse_command("xtlogit y x w, fe robust").unwrap(),
    Command::XtLogit {
      command: XtLogitCommand {
        outcome: "y".into(),
        predictors: vec!["x".into(), "w".into()],
        robust: true
      },
    }
  );
  let mut s = Session::new();
  assert_eq!(
    fail(&mut s, "xtlogit y x, fe"),
    RuntimeError::NoActiveDataset { command: "xtlogit" }
  );
  assert!(s.initialized_capabilities().is_empty());
  let mut s = fixture();
  assert!(
    fail(&mut s, "xtlogit y x, fe")
      .to_string()
      .contains("panel id time")
  );
}

#[test]
fn wide_ids_partial_rows_and_constant_outcomes_keep_positions_and_metadata() {
  let mut s = pairs();
  let ExecutionResult::PanelLogit(fit) = run(&mut s, "xtlogit y x, fe robust") else {
    panic!()
  };
  assert_eq!(fit.complete_observations, 10);
  assert_eq!(fit.sample.retained_indices, (0..6).collect::<Vec<_>>());
  assert_eq!(
    (
      fit.complete_groups,
      fit.group_count,
      fit.all_zero_groups,
      fit.all_one_groups
    ),
    (5, 3, 1, 1)
  );
  assert!((fit.coefficients[0].value - 2_f64.ln()).abs() < 1e-10);
  let original = s.state();
  assert_eq!(
    original.estimation.as_ref().unwrap().family(),
    EstimationFamily::PanelLogit
  );
  for line in [
    "predict index",
    "predict probability, pr",
    "predict diff, residuals",
  ] {
    run(&mut s, line);
  }
  assert_eq!(s.state().estimation, original.estimation);
  assert_eq!(s.state().panel, original.panel);
  let ExecutionResult::Head(report) = run(&mut s, "head 12") else {
    panic!()
  };
  let rows = report.rows;
  for (i, row) in rows.iter().enumerate() {
    if i >= 10 {
      assert_eq!(row[5] == CellValue::Null, i == 11);
      assert_eq!(&row[6..], &[CellValue::Null, CellValue::Null]);
    } else {
      let CellValue::Float(pr) = row[6] else {
        panic!()
      };
      let CellValue::Float(residual) = row[7] else {
        panic!()
      };
      let expected = [
        1. / 3.,
        1. / 3.,
        1. / 3.,
        2. / 3.,
        2. / 3.,
        2. / 3.,
        1.,
        1.,
        0.,
        0.,
      ][i];
      assert!((pr - expected).abs() < 1e-10);
      assert!((residual + pr - [0., 0., 1., 1., 1., 0., 1., 1., 0., 0.][i]).abs() < 1e-10);
    }
  }
}

#[test]
fn current_outcomes_recondition_and_failed_predictions_never_publish() {
  let mut s = pairs();
  run(&mut s, "xtlogit y x, fe");
  run(&mut s, "replace y = 0 if i == 0");
  run(&mut s, "predict post, pr");
  let ExecutionResult::Head(report) = run(&mut s, "head 4") else {
    panic!()
  };
  for i in [0, 3] {
    assert_eq!(report.rows[i].last(), Some(&CellValue::Float(0.)));
  }
  run(&mut s, "replace y = 2 if i == 0");
  for line in [
    "predict invalid, pr",
    "predict x, xb",
    "predict invalid, pr se",
    "predict invalid, class",
  ] {
    let before = s.state();
    let signature = run(&mut s, "datasignature");
    fail(&mut s, line);
    assert_eq!(s.state(), before);
    assert_eq!(run(&mut s, "datasignature"), signature);
  }
  run(&mut s, "panel clear");
  fail(&mut s, "predict invalid, residuals");
  run(&mut s, "predict score, xb");
  run(&mut s, "panel i t");
  assert!(
    fail(&mut s, "predict invalid, pr")
      .to_string()
      .contains("declaration")
  );
  run(&mut s, "panel id t");
  run(&mut s, "replace y = null");
  run(&mut s, "predict empty, pr");
  let ExecutionResult::Head(report) = run(&mut s, "head 12") else {
    panic!()
  };
  assert!(
    report
      .rows
      .iter()
      .all(|r| r.last() == Some(&CellValue::Null))
  );
}

#[test]
fn invalid_fits_clear_estimation_and_validate_exact_decimal_domains() {
  let mut s = pairs();
  run(
    &mut s,
    r#"sql """SELECT *,CASE WHEN i=0 THEN 1.0000000000000000001::DECIMAL(38,19)
    ELSE y::DECIMAL(38,19) END AS bad, CASE WHEN i=1 THEN 'Inf'::DOUBLE ELSE x END AS partial,
    CASE WHEN i=5 THEN NULL ELSE y END AS clean, 'text' AS str FROM active""" into edited"#,
  );
  run(&mut s, "panel id t");
  let ExecutionResult::PanelLogit(r) = run(&mut s, "xtlogit clean partial, fe") else {
    panic!()
  };
  assert_eq!((r.complete_observations, r.group_count), (8, 2));
  for line in [
    "xtlogit bad x, fe",
    "xtlogit y i, fe",
    "xtlogit clean x x, fe",
    "xtlogit clean unknown, fe",
    "xtlogit y str, fe",
  ] {
    run(&mut s, "xtlogit clean x, fe");
    assert!(matches!(fail(&mut s, line), RuntimeError::XtLogitFailed(_)));
    assert!(s.state().estimation.is_none());
    assert!(s.state().panel.is_some());
  }
}
