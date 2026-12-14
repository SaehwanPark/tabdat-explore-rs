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
    "/../tabdat-stats/tests/fixtures/eiv_logit/inputs.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  s
}

fn number(v: &CellValue) -> f64 {
  let CellValue::Float(x) = v else {
    panic!("{v:?}")
  };
  *x
}

#[test]
fn exact_sample_and_interval_columns_use_current_proxy_only() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS id,y,mixed FROM active
    UNION ALL SELECT 0,NULL,0.5
    UNION ALL SELECT 33,1,'Inf'::DOUBLE
    UNION ALL SELECT 34,0,NULL
    UNION ALL SELECT 35,'NaN'::DOUBLE,0.5
  ) ORDER BY id""" into prepared"#,
  );
  let mut before = s.state();
  let ExecutionResult::EivLogit(fit) = run(&mut s, "eivlogit y mixed, uniform01 ratio(1) robust")
  else {
    panic!()
  };
  let sample = fit.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 36);
  assert_eq!(sample.dropped_observations, 4);
  assert_eq!(sample.retained_indices, (1..=32).collect::<Vec<_>>());
  assert!(fit.robust);
  assert_eq!(fit.observation_count, 32);
  assert_eq!(fit.event_count, 17);
  before.estimation = Some(EstimationState::EivLogitFit(fit.clone()));
  assert_eq!(s.state(), before);
  assert_eq!(
    s.state().estimation.unwrap().family(),
    EstimationFamily::EivLogit
  );
  run(&mut s, "drop y");
  run(&mut s, "predict point, pr");
  run(&mut s, "predict uncertainty, pr se");
  run(&mut s, "predict p, pr interval");
  let ExecutionResult::Head(t) = run(&mut s, "head 36") else {
    panic!()
  };
  assert_eq!(t.rows.len(), 36);
  assert_eq!(t.rows[0][2..], t.rows[35][2..]);
  assert!(number(&t.rows[0][2]) > 0.);
  assert!(
    t.rows[33..35]
      .iter()
      .all(|r| r[2..].iter().all(|c| c == &CellValue::Null))
  );
  let reference = include_str!("../../tabdat-stats/tests/fixtures/eiv_logit/robust_pred.csv");
  for (row, line) in t.rows[1..=32].iter().zip(reference.lines().skip(1)) {
    assert_eq!(row[2], row[4]);
    for (i, cell) in [2, 3, 5, 6].into_iter().zip(line.split(',')) {
      assert!((number(&row[i]) - cell.parse::<f64>().unwrap()).abs() < 1e-8);
    }
  }
  run(&mut s, "replace mixed = 0.5");
  run(&mut s, "predict now, pr interval level(90)");
  let ExecutionResult::Head(t2) = run(&mut s, "head 36") else {
    panic!()
  };
  for row in t2.rows {
    assert_eq!(row[7], t.rows[0][2]);
    assert!(number(&row[8]) > number(&t.rows[0][5]));
    assert!(number(&row[9]) < number(&t.rows[0][6]));
  }
}

#[test]
fn bad_input_and_late_invalid_proxy_preserve_all_existing_columns_and_fit() {
  let mut s = sample();
  run(&mut s, "eivlogit y w, uniform01 ratio(0)");
  run(&mut s, "generate blocked_upper = 100");
  for line in [
    "predict q",
    "predict odds, xb",
    "predict b, residuals",
    "predict blocked, pr interval",
    "predict W, pr",
  ] {
    let before = s.state();
    fail(&mut s, line);
    assert_eq!(s.state(), before);
  }
  run(&mut s, "replace w = w * 1.1");
  let before = s.state();
  let error = fail(&mut s, "predict invalid, pr interval");
  assert!(error.to_string().contains("outside"), "{error}");
  assert_eq!(s.state(), before);
  run(&mut s, "replace w = 0.5");
  run(&mut s, "predict invalid, pr interval");
  run(&mut s, "drop w");
  let before = s.state();
  assert!(matches!(
    fail(&mut s, "predict without_proxy, pr"),
    RuntimeError::PredictUnknownVariable { .. }
  ));
  assert_eq!(s.state(), before);
}

#[test]
fn misuse_and_nonidentification_clear_active_fit_but_keep_data_and_named_estimates() {
  let cmd = "eivlogit y w, uniform01 ratio(0)";
  assert_eq!(
    fail(&mut Session::new(), cmd),
    RuntimeError::NoActiveDataset {
      command: "eivlogit"
    }
  );
  let mut s = sample();
  run(
    &mut s,
    "sql SELECT *, 'text' AS wrong FROM active into prepared",
  );
  let mut invalid = parse_command(cmd).unwrap();
  let tabdat_domain::Command::EivLogit { command } = &mut invalid else {
    panic!()
  };
  command.ratio = "1E-999".into();
  assert!(matches!(
    s.execute(invalid),
    Err(RuntimeError::EivLogitFailed(_))
  ));
  run(&mut s, "regress y w");
  run(&mut s, "estimates store reference");
  for line in [
    "eivlogit y mixed, uniform01 ratio(0)",
    "eivlogit y mixed, uniform01 ratio(4)",
    "eivlogit y absent, uniform01 ratio(1)",
    "eivlogit y wrong, uniform01 ratio(1)",
    "eivlogit w mixed, uniform01 ratio(1)",
  ] {
    run(&mut s, cmd);
    let mut before = s.state();
    before.estimation = None;
    assert!(matches!(
      fail(&mut s, line),
      RuntimeError::EivLogitFailed(_)
    ));
    assert_eq!(s.state(), before);
    fail(&mut s, "predict q, pr");
  }
}
