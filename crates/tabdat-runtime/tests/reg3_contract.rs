use tabdat_domain::{CellValue, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

const SYSTEM: &str = "reg3 (y w a t) (w y b) (h c a), endog(t) exog(z)";

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/reg3/sample.csv"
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
  assert!((x - y).abs() < 1e-10 * (1. + y.abs()), "{x} vs {y}");
}

#[test]
fn common_sample_postestimation_and_prediction_follow_equation_names() {
  verify_system(
    SYSTEM,
    include_str!("../../tabdat-stats/tests/fixtures/reg3/single_predictions.csv"),
    [-0.23797849532417664, 0.17329450246679262, 41.56800486616137],
  );
}

#[test]
fn iterated_predictions_and_tests_use_the_converged_system() {
  verify_system(
    &format!("{SYSTEM} ireg3"),
    include_str!("../../tabdat-stats/tests/fixtures/reg3/iterated_predictions.csv"),
    [
      -0.23440054863171866,
      0.17208092935894304,
      41.989014008003736,
    ],
  );
}

fn verify_system(model: &str, reference: &str, expected: [f64; 3]) {
  let mut s = sample();
  run(&mut s, "label variable a \"shared regressor\"");
  let ExecutionResult::Reg3(result) = run(&mut s, model) else {
    panic!()
  };
  assert_eq!(result.fit.model.observation_count, 56);
  assert_eq!(result.sample.dropped_observations, 4);
  assert_eq!(
    result.sample.retained_indices,
    (0..60)
      .filter(|i| ![2, 7, 16, 22].contains(i))
      .collect::<Vec<_>>()
  );
  assert_eq!(result.sample.weights, None);
  assert_eq!(result.fit.instruments, ["a", "b", "c", "z"]);
  assert_eq!(result.fit.endogenous, ["y", "w", "h", "t"]);
  let encoded = serde_json::to_value(&result).unwrap();
  let roundtrip: Box<tabdat_domain::Reg3Result> = serde_json::from_value(encoded).unwrap();
  assert_eq!(roundtrip, result);
  assert_eq!(result.fit.iteration.is_some(), model.contains("ireg3"));
  let state = s.state();
  let ExecutionResult::Lincom(combination) = run(&mut s, "lincom y__w - w__y") else {
    panic!()
  };
  assert_eq!(combination.df_residual, None);
  check(combination.estimate, expected[0]);
  check(combination.standard_error, expected[1]);
  let ExecutionResult::Test(test) = run(&mut s, "test y__w w__y h__c") else {
    panic!()
  };
  assert_eq!((test.is_chi2, test.df, test.df_residual), (true, 3, None));
  check(test.statistic, expected[2]);
  let ExecutionResult::Test(equal) = run(&mut s, "test y__w = w__y") else {
    panic!()
  };
  check(equal.p_value, combination.p_value);
  fail(&mut s, "lincom a");
  fail(&mut s, "test y__w y__w");
  for (i, name) in ["y", "w", "h"].iter().enumerate() {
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
  let ExecutionResult::Head(head) = run(&mut s, "head 60") else {
    panic!()
  };
  let mut fields = 0;
  let mut missing = 0;
  assert_eq!(head.rows.len(), 60);
  for (row, line) in head.rows.iter().zip(reference.lines().skip(1)) {
    let values = line.split(',').skip(2).collect::<Vec<_>>();
    assert_eq!(row[9], row[24]);
    for start in [0, 5, 10] {
      for (dest, source) in [0, 2, 3, 1, 4].iter().enumerate() {
        let cell = &row[9 + start + dest];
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
  assert_eq!((fields, missing), (900, 17));
  assert_eq!(s.state().estimation, state.estimation);
  assert_eq!(s.state().labels, state.labels);
}

#[test]
fn scoring_needs_only_current_structural_columns_and_is_atomic() {
  let mut s = sample();
  run(&mut s, SYSTEM);
  let before = s.state().estimation;
  run(&mut s, "predict old, equation(w)");
  run(&mut s, "drop a t h c z w");
  run(&mut s, "replace b = 5 if id == 2");
  run(&mut s, "predict changed, equation(w) xb interval level(90)");
  run(&mut s, "predict se, equation(w) xb se");
  let ExecutionResult::Head(h) = run(&mut s, "head 2") else {
    panic!()
  };
  assert_eq!(h.rows[0][3], h.rows[0][4]);
  assert_ne!(h.rows[1][3], h.rows[1][4]);
  for command in [
    "predict absent, equation(y)",
    "predict bad, equation(nope)",
    "predict err, equation(w) residuals",
    "predict invalid, pr",
    "predict b, equation(w)",
    "predict changed_upper, equation(w)",
  ] {
    fail(&mut s, command);
  }
  run(&mut s, "generate copy_lower = 1");
  fail(&mut s, "predict copy, equation(w) xb interval");
  run(&mut s, "drop if id > 0");
  run(&mut s, "predict empty, equation(w) xb interval");
  run(&mut s, "lincom y__intercept - w__intercept");
  assert_eq!(before, s.state().estimation);
}

#[test]
fn rank_sample_and_injected_role_failures_clear_stale_state_without_data_changes() {
  use tabdat_domain::Command;
  let mut s = sample();
  run(&mut s, "generate alias = a * 2");
  let mut injected = parse_command(SYSTEM).unwrap();
  let Command::Reg3 { command } = &mut injected else {
    panic!()
  };
  command.exogenous.push("w".into());
  for cmd in [
    parse_command("reg3 (y w a)(w y b), exog(unknown)").unwrap(),
    parse_command("reg3 (y w a)(w y b), exog(alias)").unwrap(),
    parse_command("reg3 (y w a)(w y b), exog(alias) ireg3").unwrap(),
    injected,
  ] {
    run(&mut s, SYSTEM);
    let signature = run(&mut s, "datasignature");
    let err = s.execute(cmd).unwrap_err();
    assert!(matches!(err, RuntimeError::Reg3Failed(_)), "{err:?}");
    assert_eq!(signature, run(&mut s, "datasignature"));
    assert!(s.state().estimation.is_none());
    fail(&mut s, "predict stale, equation(y)");
  }
  run(&mut s, SYSTEM);
  run(&mut s, "keep if id <= 5");
  assert!(s.execute(parse_command(SYSTEM).unwrap()).is_err());
  assert!(s.state().estimation.is_none());
}
