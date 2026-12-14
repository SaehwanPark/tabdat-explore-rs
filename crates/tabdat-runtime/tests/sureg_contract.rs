use tabdat_domain::{CellValue, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

const SYSTEM: &str = "sureg (y1 a b) (y2 b) (y3 c3 a), corr";

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/sureg/sample.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
fn fail(s: &mut Session, line: &str) -> RuntimeError {
  let before = s.state();
  let signature = run(s, "datasignature");
  let e = s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(before, s.state());
  assert_eq!(signature, run(s, "datasignature"));
  e
}
fn check(x: f64, y: f64) {
  assert!((x - y).abs() < 3e-11 * (1. + y.abs()), "{x} vs {y}");
}

#[test]
fn common_sample_postestimation_and_prediction_follow_equation_names() {
  let mut s = sample();
  run(&mut s, "label variable b \"shared regressor\"");
  let ExecutionResult::Sureg(result) = run(&mut s, SYSTEM) else {
    panic!()
  };
  assert_eq!(result.fit.observation_count, 45);
  assert_eq!(result.sample.dropped_observations, 3);
  assert_eq!(
    result.sample.retained_indices,
    (0..48)
      .filter(|i| ![1, 10, 46].contains(i))
      .collect::<Vec<_>>()
  );
  assert_eq!(result.sample.weights, None);
  assert!(result.corr);
  let state = s.state();
  let ExecutionResult::Lincom(combination) = run(&mut s, "lincom y1__a - y3__a") else {
    panic!()
  };
  assert_eq!(combination.df_residual, None);
  check(combination.estimate, 1.3191683728180106);
  check(combination.standard_error, 0.292_523_062_570_659_5);
  let ExecutionResult::Test(test) = run(&mut s, "test y1__a y2__b y3__a") else {
    panic!()
  };
  assert_eq!((test.is_chi2, test.df, test.df_residual), (true, 3, None));
  check(test.statistic, 669.258_803_764_867_6);
  let ExecutionResult::Test(equal) = run(&mut s, "test y1__a = y3__a") else {
    panic!()
  };
  check(equal.p_value, combination.p_value);
  fail(&mut s, "lincom a");
  fail(&mut s, "test y1__a y1__a");
  for (i, name) in ["y1", "y2", "y3"].iter().enumerate() {
    let n = i + 1;
    run(
      &mut s,
      &format!("predict fit{n}, xb interval equation({name})"),
    );
    run(&mut s, &format!("predict se{n}, equation({name}) stdp"));
    run(
      &mut s,
      &format!("predict res{n}, residuals equation({name})"),
    );
  }
  run(&mut s, "predict default_fit");
  let ExecutionResult::Head(head) = run(&mut s, "head 48") else {
    panic!()
  };
  let reference = include_str!("../../tabdat-stats/tests/fixtures/sureg/system_predictions.csv");
  let mut fields = 0;
  let mut missing = 0;
  assert_eq!(head.rows.len(), 48);
  for (row, line) in head.rows.iter().zip(reference.lines().skip(1)) {
    let values = line.split(',').skip(1).collect::<Vec<_>>();
    assert_eq!(row[7], row[22]);
    for start in [0, 5, 10] {
      for (dest, source) in [0, 2, 3, 1, 4].iter().enumerate() {
        let cell = &row[7 + start + dest];
        let text = values[start + source];
        if text.is_empty() {
          assert_eq!(*cell, CellValue::Null);
          missing += 1;
        } else {
          let CellValue::Float(value) = cell else {
            panic!("{cell:?}")
          };
          check(*value, text.parse().unwrap());
        }
        fields += 1;
      }
    }
  }
  assert_eq!((fields, missing), (720, 16));
  assert_eq!(s.state().estimation, state.estimation);
  assert_eq!(s.state().labels, state.labels);
}

#[test]
fn individual_equations_score_current_rows_after_columns_change_and_fail_atomically() {
  let mut s = sample();
  fail(&mut s, "predict invalid, equation(y1)");
  run(&mut s, "regress y1 a");
  fail(&mut s, "predict invalid, equation(y1)");
  run(&mut s, SYSTEM);
  let fit = s.state().estimation;
  run(&mut s, "predict oldfit, equation(y2)");
  run(&mut s, "drop a c3 y1 y2 y3");
  run(&mut s, "replace b = 5 if id == 2");
  run(
    &mut s,
    "predict changed, equation(y2) xb interval level(90)",
  );
  run(&mut s, "predict se, equation(y2) xb se");
  let ExecutionResult::Head(h) = run(&mut s, "head 2") else {
    panic!()
  };
  assert_eq!(h.rows[0][2], h.rows[0][3]);
  assert_ne!(h.rows[1][2], h.rows[1][3]);
  for line in [
    "predict none, equation(y1)",
    "predict fail, equation(nope)",
    "predict err, equation(y2) residuals",
    "predict invalid, pr",
    "predict b, equation(y2)",
    "predict changed_upper, equation(y2)",
  ] {
    fail(&mut s, line);
  }
  run(&mut s, "generate collision_lower = 0");
  fail(&mut s, "predict collision, equation(y2) xb interval");
  run(&mut s, "drop if id > 0");
  run(&mut s, "predict empty_fit, equation(y2) xb interval");
  run(&mut s, "lincom y1__intercept - y3__intercept");
  assert_eq!(fit, s.state().estimation);
}

#[test]
fn no_partial_system_or_stale_estimate_on_bad_rank_and_sample() {
  let mut s = sample();
  run(&mut s, "generate duplicate = y1 * 2");
  run(&mut s, "generate collinear = a * 2");
  for line in [
    "sureg (y1 a) (y2 missing_var)",
    "sureg (y1 a collinear) (y2 b)",
    "sureg (y1 a b) (duplicate a b)",
  ] {
    run(&mut s, "regress y1 a");
    let signature = run(&mut s, "datasignature");
    assert!(matches!(
      s.execute(parse_command(line).unwrap()),
      Err(RuntimeError::SuregFailed(_))
    ));
    assert_eq!(run(&mut s, "datasignature"), signature);
    assert!(s.state().estimation.is_none());
    fail(&mut s, "predict stale, xb");
  }
  run(&mut s, SYSTEM);
  run(&mut s, "keep if id <= 3");
  assert!(s.execute(parse_command(SYSTEM).unwrap()).is_err());
  assert!(s.state().estimation.is_none());
}
