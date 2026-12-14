use std::{
  fs,
  path::{Path, PathBuf},
};
use tabdat_domain::{Capability, CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line} {e}")))
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn error(s: &mut Session, line: &str) -> String {
  s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line} {e}")))
    .unwrap_err()
    .to_string()
}
fn sample() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS i,y,x,z,0 AS fail_STD FROM active
    UNION ALL SELECT 0,NULL,2,5,0
    UNION ALL SELECT 17,1,NULL,2,0
    UNION ALL SELECT 18,1,'Inf'::DOUBLE,3,0
    UNION ALL SELECT 19,'NaN'::DOUBLE,2,5,0
    ) ORDER BY i""" into current_input"#,
  );
  run(&mut s, "label variable x \"x with missing values\"");
  s
}
const FIT: &str = "bayes, chains(2) draws(30) tune(10) thin(2) rseed(9007199254740993) prior(x,normal(0,1)): regress y x";

#[test]
fn parsed_bayes_prefix_requires_data_and_declares_storage_only_for_raw_prediction() {
  let cmd = parse_command("bayes: regress outcome x1 x2").unwrap();
  assert_eq!(
    Session::new().execute(cmd).unwrap_err(),
    RuntimeError::NoActiveDataset {
      command: "bayes: regress"
    }
  );
  for (line, file) in [
    ("estat bayes", false),
    ("predict xhat, posterior_predictive interval std", false),
    (
      "predict xhat, posterior_predictive saving(draws.parquet)",
      true,
    ),
  ] {
    let req = parse_command(line).unwrap().requirements();
    assert!(req.contains(&Capability::Bayesian) && req.contains(&Capability::Data));
    assert_eq!(req.contains(&Capability::FileIo), file);
  }
}

#[test]
fn retained_posterior_preserves_sample_chain_order_diagnostics_and_current_prediction() {
  let mut s = sample();
  let mut expected = s.state();
  let ExecutionResult::BayesMcmc(r) = run(&mut s, FIT) else {
    panic!()
  };
  expected.estimation = Some(EstimationState::BayesMcmcFit(r.clone()));
  assert_eq!(s.state(), expected);
  assert_eq!(
    s.state().estimation.unwrap().family(),
    EstimationFamily::BayesMcmc
  );
  let sample = r.sample.as_ref().unwrap();
  assert_eq!(sample.retained_indices, (1..=16).collect::<Vec<_>>());
  assert_eq!(
    (sample.total_observations, sample.dropped_observations),
    (20, 4)
  );
  assert_eq!(
    (r.chains, r.draws, r.burnin, r.thin, r.seed),
    (2, 30, 10, 2, 9007199254740993)
  );
  let ExecutionResult::Table(table) = run(&mut s, "estat bayes") else {
    panic!()
  };
  assert_eq!(table.headers, ["Variable", "Metric", "Value"]);
  assert_eq!(table.rows.len(), 16);
  for (j, b) in r.estimates.iter().enumerate() {
    let d = &r.diagnostics[j];
    for (i, (key, metric)) in [
      ("ess_bulk", d.ess_bulk),
      ("ess_tail", d.ess_tail),
      ("r_hat", d.r_hat),
      ("mcse_mean", b.mcse),
      ("mcse_sd", d.mcse_sd),
    ]
    .into_iter()
    .enumerate()
    {
      assert_eq!(
        table.rows[5 * j + i],
        vec![
          CellValue::Text(b.name.clone()),
          CellValue::Text(key.into()),
          CellValue::Float(metric.unwrap())
        ]
      );
    }
  }
  assert_eq!(
    table.rows[15],
    vec![
      CellValue::Text("sampler".into()),
      CellValue::Text("divergence_count".into()),
      CellValue::Null
    ]
  );
  let ExecutionResult::BayesLincom(contrast) = run(&mut s, "lincom x") else {
    panic!()
  };
  assert_eq!(contrast.estimate, r.estimates[1]);
  assert_eq!(contrast.diagnostics, r.diagnostics[1]);
  assert_eq!(s.state(), expected);
  for line in [
    "predict p, xb",
    "predict foo, pr",
    "predict y, posterior_predictive",
    "predict fail, posterior_predictive std interval",
    "estat vif",
    "lincom missing_coefficient",
    "estimates store blocked",
  ] {
    error(&mut s, line);
    assert_eq!(s.state(), expected, "{line}");
  }
  run(
    &mut s,
    "predict pp, posterior_predictive std interval level(80)",
  );
  run(&mut s, "predict duplicate, posterior_predictive");
  let ExecutionResult::Head(t) = run(&mut s, "head 20") else {
    panic!()
  };
  for i in [0, 1, 19] {
    let v = r.predictive_summary(i, &[2.], Some(80.)).unwrap();
    let (l, h) = v.interval.unwrap();
    assert_eq!(
      t.rows[i][5..],
      [v.mean, l, h, v.std, v.mean].map(CellValue::Float)
    );
  }
  for i in [17, 18] {
    assert!(t.rows[i][5..].iter().all(|v| v == &CellValue::Null));
  }
  run(&mut s, "drop y");
  run(&mut s, "replace x = -1");
  run(&mut s, "predict changed, posterior_predictive std");
  let ExecutionResult::Head(changed) = run(&mut s, "head 1") else {
    panic!()
  };
  let v = r.predictive_summary(0, &[-1.], None).unwrap();
  assert_eq!(changed.rows[0][9..], [v.mean, v.std].map(CellValue::Float));
  assert_eq!(s.state().estimation, expected.estimation);
  run(&mut s, "drop x");
  let saved = s.state();
  assert!(error(&mut s, "predict xx, posterior_predictive").contains('x'));
  assert_eq!(s.state(), saved);
}

struct Temp(PathBuf);
impl Drop for Temp {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn saving(path: &Path) -> String {
  format!(
    "predict y, posterior_predictive saving(\"{}\")",
    path.display()
  )
}

#[test]
fn parquet_prediction_preserves_observation_indices_and_all_draws_without_mutation() {
  let dir = std::env::temp_dir().join(format!(
    "tabdat-mcmc-parquet-{}-{}",
    std::process::id(),
    std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .unwrap()
      .as_nanos()
  ));
  fs::create_dir(&dir).unwrap();
  let d = Temp(dir);
  let path = d.0.join("child folder/draws.parquet");
  let mut s = sample();
  let ExecutionResult::BayesMcmc(r) = run(&mut s, FIT) else {
    panic!()
  };
  let before = s.state();
  assert_eq!(
    run(&mut s, &saving(&path)),
    ExecutionResult::PosteriorDrawsSaved {
      path: path.clone(),
      complete_observations: 18,
      chains: 2,
      draws: 30,
    }
  );
  let bytes = fs::read(&path).unwrap();
  error(&mut s, &saving(&path));
  assert_eq!(fs::read(&path).unwrap(), bytes);
  let wrong = d.0.join("draws.csv");
  error(&mut s, &saving(&wrong));
  assert!(!wrong.exists());
  assert_eq!(s.state(), before);
  let mut load = Session::new();
  run(&mut load, &format!("use \"{}\"", path.display()));
  let ExecutionResult::Head(data) = run(&mut load, "head 1080") else {
    panic!()
  };
  assert_eq!(data.rows.len(), 1080);
  let expected = r.predictive_draws(19, &[2.]).unwrap();
  for (i, row) in data.rows.iter().enumerate() {
    let obs = if i % 18 == 17 { 19 } else { i % 18 };
    assert_eq!(
      row[0..3],
      [obs, i / 540, (i / 18) % 30].map(|v| CellValue::SignedInteger(v as i128))
    );
    if obs == 19 {
      assert_eq!(row[3], CellValue::Float(expected[i / 18]));
    }
  }
  let empty = d.0.join("empty.parquet");
  run(&mut s, "keep if i == 17");
  let saved = s.state();
  assert_eq!(
    run(&mut s, &saving(&empty)),
    ExecutionResult::PosteriorDrawsSaved {
      path: empty.clone(),
      complete_observations: 0,
      chains: 2,
      draws: 30,
    }
  );
  assert_eq!(s.state(), saved);
  let mut fresh = Session::new();
  run(&mut fresh, &format!("use \"{}\"", empty.display()));
  let ExecutionResult::Head(t) = run(&mut fresh, "head 1") else {
    panic!()
  };
  assert!(t.rows.is_empty());
}

#[test]
fn bounded_prior_replays_and_bad_fits_clear_only_transient_estimation() {
  let mut s = sample();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store baseline");
  let single =
    "bayes, chains(1) burnin(0) draws(30) seed(0) prior(x, uniform(0,2)): regress y x, noconstant";
  let ExecutionResult::BayesMcmc(fit) = run(&mut s, single) else {
    panic!()
  };
  assert_eq!(fit.sampler, "gaussian_coordinate_gibbs");
  assert!(!fit.include_intercept && fit.burnin == 0);
  assert!(fit.diagnostics.iter().all(|d| d.r_hat.is_none()));
  assert!(fit.samples[0].iter().all(|b| (0.0..=2.0).contains(&b[0])));
  assert_eq!(run(&mut s, single), ExecutionResult::BayesMcmc(fit));
  for line in [
    "bayes: regress y x, robust",
    "bayes: regress y x, cluster(z)",
    "bayes: regress y missing",
    "bayes: regress y x x",
    "bayes: regress y i.z",
    "bayes, seed(-1): regress y x",
    "bayes, draws(0): regress y x",
    "bayes, prior(intercept, normal(0,1)): regress y x, noconstant",
    "bayes, prior(x, normal(0,1)) prior(x, uniform(0,1)): regress y x",
    "bayes, prior(x, normal): regress y x",
    "bayes, prior(x, uniform(1,0)): regress y x",
    "bayes, prior(sigma, normal(10,1)): regress y x",
    "bayes, prior(x, gamma(2,1)): regress y x",
    "bayes: logit y x",
  ] {
    run(&mut s, single);
    let mut expected = s.state();
    expected.estimation = None;
    error(&mut s, line);
    assert_eq!(s.state(), expected, "{line}");
    error(&mut s, "estat bayes");
    error(&mut s, "predict raw, posterior_predictive");
    assert_eq!(s.state(), expected);
  }
}
