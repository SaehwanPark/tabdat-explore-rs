use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

const FIT: &str = "bayes, draws(120) chains(2) burnin(100) seed(1414): logit u x";

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  let c = parse_command(line).unwrap_or_else(|e| panic!("{line}: {e}"));
  s.execute(c).unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn refuses(s: &mut Session, line: &str) -> String {
  s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line}: {e}")))
    .unwrap_err()
    .to_string()
}

fn session() -> Session {
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"
  );
  let mut s = Session::new();
  run(&mut s, &format!("use \"{path}\""));
  s
}

#[test]
fn logit_posterior_requires_data_and_checks_binary_codes_before_rounding_on_complete_rows() {
  assert_eq!(
    Session::new()
      .execute(parse_command(FIT).unwrap())
      .unwrap_err(),
    RuntimeError::NoActiveDataset {
      command: "bayes: logit"
    }
  );
  let mut s = session();
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER() AS i, u::DECIMAL(38,20) AS u, x FROM active
    UNION ALL SELECT 17,'1.00000000000000000001'::DECIMAL(38,20),NULL
    UNION ALL SELECT 18,NULL,1
    UNION ALL SELECT 19,1,'Inf'::DOUBLE
    ) ORDER BY i""" into filtered"#,
  );
  let ExecutionResult::BayesMcmc(fit) = run(&mut s, FIT) else {
    panic!()
  };
  let sample = fit.sample.as_ref().unwrap();
  assert_eq!(
    (sample.total_observations, sample.dropped_observations),
    (19, 3)
  );
  assert_eq!(sample.retained_indices, (0..16).collect::<Vec<_>>());
  assert_eq!(
    s.state().estimation.unwrap().family(),
    EstimationFamily::BayesMcmc
  );
  assert_eq!(fit.estimates.len(), 2);
  assert_eq!(fit.sigma_prior_scale, None);
  let ExecutionResult::Table(t) = run(&mut s, "estat bayes") else {
    panic!()
  };
  assert_eq!(t.rows.len(), 11);
  assert_eq!(t.rows[10][2], CellValue::Null);
  run(&mut s, "replace x = 2 if i == 17");
  let mut expected = s.state();
  expected.estimation = None;
  let message = refuses(&mut s, FIT);
  assert!(message.contains("binary"), "{message}");
  assert_eq!(s.state(), expected);
  refuses(&mut s, "predict p, posterior_predictive");
  assert_eq!(s.state(), expected);
}

#[test]
fn posterior_probabilities_and_binary_responses_differ_and_use_current_predictors() {
  let mut s = session();
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER() AS i,u,x,0 AS fail_upper FROM active
    UNION ALL SELECT 17,NULL,2,0
    UNION ALL SELECT 18,0,NULL,0
    UNION ALL SELECT 19,1,'NaN'::DOUBLE,0
    ) ORDER BY i""" into choice"#,
  );
  let ExecutionResult::BayesMcmc(fit) = run(&mut s, FIT) else {
    panic!()
  };
  let expected = s.state();
  let ExecutionResult::BayesLincom(contrast) = run(&mut s, "lincom x") else {
    panic!()
  };
  assert_eq!(contrast.estimate, fit.estimates[1]);
  assert_eq!(contrast.diagnostics, fit.diagnostics[1]);
  assert_eq!(s.state(), expected);
  for line in [
    "predict wrong, xb",
    "predict wrong, pr se",
    "predict fail, pr interval",
    "predict prob, residuals",
    "predict wrong, n",
    "predict wrong, pr outcome(1)",
    "estat margins",
    "lincom missing_coefficient",
    "estimates store blocked",
  ] {
    refuses(&mut s, line);
    assert_eq!(s.state(), expected, "{line}");
  }
  run(&mut s, "predict prob, pr interval level(90)");
  run(
    &mut s,
    "predict response, posterior_predictive std interval",
  );
  let ExecutionResult::Head(h) = run(&mut s, "head 19") else {
    panic!()
  };
  let mut p = fit
    .samples
    .iter()
    .flatten()
    .map(|b| 1. / (1. + (-b[0] - 2. * b[1]).exp()))
    .collect::<Vec<_>>();
  p.sort_by(f64::total_cmp);
  let quantile = |q: f64| {
    let z = q * (p.len() - 1) as f64;
    p[z.floor() as usize] * (1. - z.fract()) + p[z.ceil() as usize] * z.fract()
  };
  for i in [0, 16] {
    for (j, v) in [
      p.iter().sum::<f64>() / p.len() as f64,
      quantile(0.05),
      quantile(0.95),
    ]
    .into_iter()
    .enumerate()
    {
      let CellValue::Float(actual) = h.rows[i][4 + j] else {
        panic!()
      };
      assert!((actual - v).abs() < 1e-13);
    }
    let y = fit.predictive_summary(i, &[2.], Some(95.)).unwrap();
    assert_eq!(
      h.rows[i][7..],
      [y.mean, 0., 1., y.std].map(CellValue::Float)
    );
  }
  for i in [17, 18] {
    assert!(h.rows[i][4..].iter().all(|v| v == &CellValue::Null));
  }
  run(&mut s, "drop u");
  run(&mut s, "replace x = 1");
  run(&mut s, "predict changed, pr");
  let ExecutionResult::Head(h) = run(&mut s, "head 1") else {
    panic!()
  };
  assert_eq!(
    h.rows[0].last(),
    Some(&CellValue::Float(
      fit.probability_summary(&[1.], None).unwrap().mean
    ))
  );
  assert_eq!(s.state().estimation, expected.estimation);
}

#[test]
fn failed_logit_fits_clear_transient_state_and_preserve_saved_estimates() {
  let mut s = session();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store before");
  for line in [
    "bayes: logit u x, robust",
    "bayes: logit u x, cluster(z)",
    "bayes: logit u x x",
    "bayes: logit u i.z",
    "bayes: logit y x",
    "bayes, prior(Intercept,normal(0,1)): logit u x, noconstant",
    "bayes, prior(x,uniform(1,1)): logit u x",
  ] {
    run(&mut s, FIT);
    let mut before = s.state();
    before.estimation = None;
    refuses(&mut s, line);
    assert_eq!(s.state(), before, "{line}");
  }
}
