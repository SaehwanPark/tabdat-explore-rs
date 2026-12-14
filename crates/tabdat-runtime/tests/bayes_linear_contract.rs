use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::{BayesCommand, Command, parse_command};
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn parsed_bayes_linear_requires_an_active_dataset() {
  let command = parse_command("bayes linear cost age bmi").expect("bayes linear parser contract");

  assert_eq!(
    command,
    Command::Bayes {
      command: BayesCommand {
        outcome: "cost".to_string(),
        predictors: vec!["age".to_string(), "bmi".to_string()],
        n_iter: 300,
        tol: "0.001".to_string(),
        include_intercept: true,
      },
    }
  );

  let mut session = Session::new();

  assert_eq!(
    session.execute(command).unwrap_err(),
    RuntimeError::NoActiveDataset { command: "bayes" }
  );
}

#[test]
fn parsed_bayes_linear_with_options_requires_an_active_dataset() {
  let command = parse_command("bayes linear cost age, n_iter(500) tol(1e-4) noconstant")
    .expect("bayes linear parser contract");

  assert_eq!(
    command,
    Command::Bayes {
      command: BayesCommand {
        outcome: "cost".to_string(),
        predictors: vec!["age".to_string()],
        n_iter: 500,
        tol: "1e-4".to_string(),
        include_intercept: false,
      },
    }
  );

  let mut session = Session::new();

  assert_eq!(
    session.execute(command).unwrap_err(),
    RuntimeError::NoActiveDataset { command: "bayes" }
  );
}

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}

fn error(s: &mut Session, line: &str) -> String {
  s.execute(parse_command(line).unwrap())
    .unwrap_err()
    .to_string()
}

#[test]
fn retained_means_follow_the_joint_sample_while_prediction_uses_current_rows() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS i,y,x,z,w FROM active
    UNION ALL SELECT 0,NULL,2,5,1
    UNION ALL SELECT 17,1,NULL,2,0
    UNION ALL SELECT 18,1,2,'Inf'::DOUBLE,0
    UNION ALL SELECT 19,'NaN'::DOUBLE,2,5,1
    ) ORDER BY i""" into inputs"#,
  );
  run(&mut s, "label variable x \"Predictor x\"");
  let mut before = s.state();
  let ExecutionResult::BayesLinear(fit) = run(&mut s, "bayes linear y x z w") else {
    panic!("fit")
  };
  let keep = fit.sample.as_ref().unwrap();
  assert_eq!(
    (keep.total_observations, keep.dropped_observations),
    (20, 4)
  );
  assert_eq!(keep.retained_indices, (1..=16).collect::<Vec<_>>());
  assert_eq!(
    s.state().estimation.as_ref().unwrap().family(),
    EstimationFamily::BayesLinear
  );
  before.estimation = Some(EstimationState::BayesLinearFit(fit.clone()));
  assert_eq!(s.state(), before);
  run(&mut s, "predict xb");
  run(&mut s, "predict e, residuals");
  let ExecutionResult::Head(table) = run(&mut s, "head 20") else {
    panic!("head")
  };
  let expected =
    1.0180657131462691 + 2. * 1.0138525408475196 + 5. * 0.06480210858676495 + 0.7050633824748099;
  for i in [0, 1, 19] {
    let CellValue::Float(xb) = table.rows[i][5] else {
      panic!("xb {i}")
    };
    assert!((xb - expected).abs() < 1e-11);
  }
  let CellValue::Float(e) = table.rows[1][6] else {
    panic!("residual")
  };
  assert!((e - (4.7 - expected)).abs() < 1e-11);
  for i in [0, 17, 18, 19] {
    assert_eq!(table.rows[i][6], CellValue::Null);
  }
  for i in [17, 18] {
    assert_eq!(table.rows[i][5], CellValue::Null);
  }
  run(&mut s, "drop y");
  run(&mut s, "replace x = 0");
  run(&mut s, "predict new_xb, xb");
  let ExecutionResult::Head(changed) = run(&mut s, "head 1") else {
    panic!("changed")
  };
  assert_ne!(changed.rows[0][6], table.rows[0][5]);
  assert_eq!(s.state().estimation, before.estimation);
  let saved = s.state();
  assert!(error(&mut s, "predict bad, residuals").contains('y'));
  assert_eq!(s.state(), saved);
}

#[test]
fn capped_iterations_are_reported_and_posterior_sampling_is_separate() {
  let mut s = sample();
  let ExecutionResult::BayesLinear(fit) = run(&mut s, "bayes linear y x z w, n_iter(1) noconstant")
  else {
    panic!("fit")
  };
  assert_eq!(fit.n_iter, 1);
  assert!(!fit.converged && !fit.include_intercept);
  assert_eq!(fit.last_slope_change, None);
  assert_eq!(fit.coefficients.len(), 3);
  run(&mut s, "predict index, xb");
  let ExecutionResult::Head(data) = run(&mut s, "head 1") else {
    panic!("head")
  };
  let CellValue::Float(xb) = data.rows[0][8] else {
    panic!("index")
  };
  let b = &fit.coefficients;
  assert!((xb - 2. * b[0].value - 5. * b[1].value - b[2].value).abs() < 1e-11);
  let before = s.state();
  for line in [
    "predict X, xb",
    "predict bad, pr",
    "predict bad, posterior_predictive std",
    "predict bad, positive",
    "estat bayes",
    "test x = 0",
    "lincom x",
    "estat vif",
  ] {
    error(&mut s, line);
    assert_eq!(s.state(), before, "{line}");
  }
}

#[test]
fn invalid_empirical_bayes_fits_leave_the_table_and_stored_reports_intact() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, 'group' AS name, NULL::DOUBLE AS empty_x FROM active""" into labeled"#,
  );
  run(&mut s, "regress y x w");
  run(&mut s, "estimates store baseline");
  for (line, part) in [
    ("bayes linear y name", "numeric"),
    ("bayes linear y absent", "unknown"),
    ("bayes linear y x x", "distinct"),
    ("bayes linear y y", "distinct"),
    ("bayes linear y empty_x", "bayes linear"),
    ("bayes linear y x, n_iter(10001)", "10000"),
  ] {
    run(&mut s, "bayes linear y x z w");
    let mut before = s.state();
    before.estimation = None;
    let message = error(&mut s, line);
    assert!(message.contains(part), "{message}");
    assert_eq!(s.state(), before);
  }
}
