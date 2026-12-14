use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}
fn fail(s: &mut Session, line: &str) -> RuntimeError {
  s.execute(parse_command(line).unwrap()).unwrap_err()
}
fn sample() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/iv_probit/design.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  s
}
fn num(cell: &CellValue) -> f64 {
  let CellValue::Float(x) = cell else {
    panic!("{cell:?}")
  };
  *x
}
const FIT: &str = "ivprobit y w, endog(x) iv(z) cluster(g)";

#[test]
fn common_sample_and_joint_diagnostics_survive_current_data_changes() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS id, y, w, x, z, g FROM active
    UNION ALL SELECT 0,NULL,0,1,2,NULL
    UNION ALL SELECT 145,3,NULL,1,2,NULL
    UNION ALL SELECT 146,0,0,'Inf'::DOUBLE,2,4
    UNION ALL SELECT 147,1,0,1,NULL,4
    UNION ALL SELECT 148,1,0,1,2,5
  ) WHERE id < 148 ORDER BY id""" into prep"#,
  );
  let mut before = s.state();
  let ExecutionResult::IvProbit(f) = run(&mut s, FIT) else {
    panic!()
  };
  let sample = f.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 148);
  assert_eq!(sample.dropped_observations, 4);
  assert_eq!(sample.retained_indices, (1..=144).collect::<Vec<_>>());
  assert_eq!(f.cluster.as_ref().unwrap().group_count, 17);
  assert_eq!(
    f.covariance_parameter_names,
    [
      "intercept",
      "w",
      "x",
      "first:intercept",
      "first:w",
      "first:z",
      "lnsigma",
      "athrho"
    ]
  );
  before.estimation = Some(EstimationState::IvProbitFit(f.clone()));
  assert_eq!(s.state(), before);
  assert_eq!(
    s.state().estimation.unwrap().family(),
    EstimationFamily::IvProbit
  );
  let first = run(&mut s, "estat firststage");
  let endogenous = run(&mut s, "estat endogenous");
  for (test, info) in [
    (&first, &f.excluded_instrument_test),
    (&endogenous, &f.exogeneity_test),
  ] {
    let ExecutionResult::Table(t) = test else {
      panic!()
    };
    assert_eq!(t.rows[0][2], CellValue::Text(info.parameter.clone()));
    assert_eq!(num(&t.rows[3][2]), info.statistic);
    assert_eq!(num(&t.rows[5][2]), info.p_value);
  }
  run(&mut s, "drop y g");
  run(&mut s, "predict fixed, pr interval");
  run(&mut s, "predict given, prcond interval");
  run(&mut s, "predict first_mean, firststage");
  run(&mut s, "predict fixed_se, pr se");
  run(&mut s, "predict given_se, prcond se");
  let ExecutionResult::Head(t) = run(&mut s, "head 148") else {
    panic!()
  };
  let r = &t.rows[0];
  assert!((num(&r[4]) - num(&r[7])).abs() > 1e-4);
  for i in [4, 7] {
    assert!(num(&r[i + 1]) < num(&r[i]) && num(&r[i]) < num(&r[i + 2]));
  }
  assert!(t.rows[145][4..].iter().all(|x| *x == CellValue::Null));
  assert!(t.rows[146][4..10].iter().all(|x| *x == CellValue::Null));
  assert_eq!(t.rows[146][10], r[10]);
  assert_eq!(t.rows[147][4], r[4]);
  assert!(t.rows[147][7..11].iter().all(|x| *x == CellValue::Null));
  assert_eq!(t.rows[147][11], r[11]);
  assert_eq!(t.rows[147][12], CellValue::Null);
  run(&mut s, "drop z");
  run(&mut s, "predict structural, pr");
  run(&mut s, "predict index_value, xb");
  let before = s.state();
  assert!(matches!(
    fail(&mut s, "predict other, prcond"),
    RuntimeError::PredictUnknownVariable { .. }
  ));
  assert_eq!(run(&mut s, "estat firststage"), first);
  assert_eq!(run(&mut s, "estat endogenous"), endogenous);
  assert_eq!(s.state(), before);
}

#[test]
fn model_specific_predictors_and_atomic_interval_failures() {
  let mut s = sample();
  for line in ["predict e, prcond", "predict p, firststage"] {
    assert!(matches!(
      fail(&mut s, line),
      RuntimeError::IvProbitFailed(_)
    ));
  }
  run(&mut s, "probit y x");
  fail(&mut s, "predict p, prcond");
  run(&mut s, "ivprobit y w, endog(x) iv(z) robust noconstant");
  run(&mut s, "generate taken_upper = 0");
  for line in [
    "predict taken, prcond interval",
    "predict bad, residuals",
    "predict bad, mean",
    "predict X, pr",
  ] {
    let before = s.state();
    fail(&mut s, line);
    assert_eq!(s.state(), before);
  }
  run(&mut s, "predict expected, firststage");
  run(&mut s, "drop y x");
  run(&mut s, "predict actual, firststage");
  let ExecutionResult::Head(t) = run(&mut s, "head 144") else {
    panic!()
  };
  for r in t.rows {
    assert_eq!(r[r.len() - 1], r[r.len() - 2]);
  }
  fail(&mut s, "predict bad, pr");
  fail(&mut s, "predict bad, prcond");
}

#[test]
fn invalid_binary_decimal_bad_cluster_and_rank_failures_clear_only_active_fit() {
  assert_eq!(
    fail(&mut Session::new(), FIT),
    RuntimeError::NoActiveDataset {
      command: "ivprobit"
    }
  );
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, CASE WHEN y=1 THEN 1.0000000000000000001 ELSE 0 END::DECIMAL(23,19) AS almost,
  CASE WHEN x<0 THEN NULL ELSE g END AS incomplete, 0 AS one_group, x AS exact_x
  FROM active""" into prep"#,
  );
  run(&mut s, "regress x z w");
  run(&mut s, "estimates store prior");
  for line in [
    "ivprobit almost w, endog(x) iv(z)",
    "ivprobit y, endog(x) iv(z) cluster(incomplete)",
    "ivprobit y, endog(x) iv(z) cluster(one_group)",
    "ivprobit y w, endog(x) iv(exact_x)",
    "ivprobit y w, endog(x) iv(w)",
    "ivprobit y, endog(x) iv(missing_z)",
    "ivprobit y, endog(x) iv(y)",
    "ivprobit y, endog(x) iv(x)",
  ] {
    run(&mut s, FIT);
    let mut before = s.state();
    before.estimation = None;
    let error = fail(&mut s, line);
    assert!(
      matches!(error, RuntimeError::IvProbitFailed(_)),
      "{line}: {error}"
    );
    assert_eq!(s.state(), before);
  }
}
