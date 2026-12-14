use tabdat_domain::{CellValue, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

const MODEL: &str =
  "bayes, chains(2) draws(60) burnin(17) thin(2) seed(10101): sureg (y1 a) (y2 b)";

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/sureg/sample.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  run(&mut s, "label variable b \"equation two predictor\"");
  s
}

#[test]
fn joint_fit_retains_diagnostics_and_uses_draws_in_cross_equation_contrasts() {
  let mut s = sample();
  let mut expected = s.state();
  let ExecutionResult::BayesMcmc(fit) = run(&mut s, MODEL) else {
    panic!()
  };
  expected.estimation = Some(EstimationState::BayesMcmcFit(fit.clone()));
  assert_eq!(expected, s.state());
  let sample = fit.sample.as_ref().unwrap();
  assert_eq!(
    sample.retained_indices,
    (0..48).filter(|i| ![1, 46].contains(i)).collect::<Vec<_>>()
  );
  assert_eq!(fit.observation_count, 46);
  assert_eq!(fit.command_name, "sureg");
  let ExecutionResult::Table(d) = run(&mut s, "estat bayes") else {
    panic!()
  };
  assert_eq!(d.rows.len(), 36);
  assert_eq!(d.rows[25][0], CellValue::Text("sigma12".into()));
  let ExecutionResult::BayesLincom(delta) = run(&mut s, "lincom y1__a - y2__b - 1") else {
    panic!()
  };
  let values = fit
    .samples
    .iter()
    .flatten()
    .map(|b| b[1] - b[3] - 1.)
    .collect::<Vec<_>>();
  let mean = values.iter().sum::<f64>() / 120.;
  assert!((delta.estimate.mean - mean).abs() < 1e-13);
  assert!(
    (delta.estimate.sd - (values.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / 119.).sqrt())
      .abs()
      < 1e-13
  );
  assert_eq!(
    delta.probability_positive,
    values.iter().filter(|d| **d > 0.).count() as f64 / 120.
  );
  assert_eq!(expected, s.state());
  let signature = run(&mut s, "datasignature");
  for line in [
    "test y1__a y2__b",
    "lincom a",
    "lincom y1__a * y2__b",
    "lincom sigma12 - sigma12",
    "predict bad, residuals",
    "predict bad, stdp equation(y2)",
    "predict bad, xb equation(y)",
    "predict bad, posterior_predictive equation(a)",
    "predict b, xb",
  ] {
    assert!(s.execute(parse_command(line).unwrap()).is_err(), "{line}");
    assert_eq!(s.state(), expected, "{line}");
    assert_eq!(run(&mut s, "datasignature"), signature);
  }
}

#[test]
fn joint_means_and_responses_on_current_predictors_are_equation_local_and_repeatable() {
  let mut s = sample();
  let ExecutionResult::BayesMcmc(fit) = run(&mut s, MODEL) else {
    panic!()
  };
  run(&mut s, "drop y1 y2 y3 c3");
  run(&mut s, "replace a = 2 if id == 2");
  run(&mut s, "predict f1, xb interval level(80)");
  run(&mut s, "drop a");
  run(
    &mut s,
    "predict pp, posterior_predictive std interval equation(y2)",
  );
  run(&mut s, "predict copied, posterior_predictive equation(y2)");
  let ExecutionResult::Head(table) = run(&mut s, "head 48") else {
    panic!()
  };
  for (i, row) in table.rows.iter().enumerate() {
    assert_eq!(row[0], CellValue::SignedInteger((i + 1) as i128));
    if i == 1 {
      let f = fit.sur_summary(i, 0, 2., false, Some(80.)).unwrap();
      let (l, h) = f.interval.unwrap();
      assert_eq!(row[2..5], [f.mean, l, h].map(CellValue::Float));
    }
    if i == 46 {
      assert!(row[5..].iter().all(|v| v == &CellValue::Null));
    } else {
      let x = ((i + 1) % 4) as f64;
      let f = fit.sur_summary(i, 1, x, true, Some(95.)).unwrap();
      let (l, h) = f.interval.unwrap();
      assert_eq!(
        row[5..],
        [f.mean, l, h, f.std, f.mean].map(CellValue::Float)
      );
    }
  }
  let expected = s.state();
  for line in [
    "predict absent, xb",
    "predict missing, posterior_predictive",
    "predict pp, posterior_predictive equation(y2)",
  ] {
    assert!(s.execute(parse_command(line).unwrap()).is_err());
    assert_eq!(s.state(), expected);
  }
}

#[test]
fn bad_system_fits_clear_active_inference_and_preserve_inputs() {
  let mut s = sample();
  let sig = run(&mut s, "datasignature");
  for line in [
    "bayes: sureg (y1 a)(y2 z)",
    "bayes: sureg (y1 a)(y2 y1)",
    "bayes, draws(19): sureg (y1 a)(y2 b)",
    "bayes, draws(100000) chains(2): sureg (y1 a)(y2 b)",
    "bayes, prior(a,normal(0,1)): sureg (y1 a)(y2 b)",
    "bayes, prior(coefficients,uniform(0,1)): sureg (y1 a)(y2 b)",
  ] {
    run(&mut s, "sureg (y1 a)(y2 b)");
    let mut state = s.state();
    state.estimation = None;
    assert!(
      matches!(
        s.execute(parse_command(line).unwrap()),
        Err(RuntimeError::BayesMcmcFailed { .. })
      ),
      "{line}"
    );
    assert_eq!(state, s.state());
    assert_eq!(run(&mut s, "datasignature"), sig);
  }
  run(&mut s, "keep if id == 2");
  assert!(s.execute(parse_command(MODEL).unwrap()).is_err());
  assert!(s.state().estimation.is_none());
}
