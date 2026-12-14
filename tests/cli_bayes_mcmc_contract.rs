mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn bayes_prefix_help_lists_centered_priors_diagnostics_and_response_draws() {
  let get = |flag, topic| {
    let output = tabdat_bin().args(["--json", flag, topic]).output().unwrap();
    assert!(output.status.success(), "{topic}");
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
  };
  let help = get("--help-topic", "bayes_prefix");
  let text = help["text"].as_str().unwrap();
  for term in [
    "Gibbs",
    "prior(Intercept",
    "mean predictors",
    "estat bayes",
    "posterior_predictive",
    "observation_index",
    "half-Student-t",
  ] {
    assert!(text.contains(term), "{term}");
  }
  let bayes = get("--describe-command", "bayes");
  assert!(
    bayes["syntax"]
      .as_str()
      .unwrap()
      .contains("]: regress y xvars")
  );
  assert!(
    bayes["options"]
      .as_array()
      .unwrap()
      .iter()
      .any(|v| v["name"] == "prior")
  );
  let estat = get("--describe-command", "estat");
  assert!(estat["syntax"].as_str().unwrap().contains("estat bayes"));
}

#[test]
fn gaussian_json_replays_without_dumping_draws_and_saves_only_when_requested() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"),
  )
  .unwrap();
  let script = "use data.csv\nbayes, chains(2) burnin(40) draws(70) seed(735) prior(x,normal(1,0.5)): regress y x\nestat bayes\npredict pp, posterior_predictive interval std\nhead 1\nbayes, chains(1) draws(30) tune(0) prior(x,uniform(0,1.2)): regress y x, noconstant\nestat bayes\n";
  fs::write(d.path().join("fit.td"), script).unwrap();
  let run = |mode| {
    let out = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{} {}",
      String::from_utf8_lossy(&out.stdout),
      String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
  };
  let replay = run("--json");
  assert_eq!(run("--json"), replay);
  let e = replay
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(e.len(), 7);
  assert_eq!(e[1]["result_type"], "BayesMcmcResult");
  let fit = &e[1]["data"];
  assert_eq!(fit["command_name"], "regress");
  assert_eq!(fit["sampler"], "gaussian_block_gibbs");
  assert_eq!(fit["draws"], 70);
  assert_eq!(fit["ci_level"], 0.95);
  assert_eq!(fit["interval_method"], "equal_tail");
  assert_eq!(
    fit["sample"],
    json!({"total_observations":16,"dropped_observations":0})
  );
  assert_eq!(
    fit["priors"][1]["prior"],
    json!({"family":"normal","mean":1.0,"sd":0.5})
  );
  assert_eq!(fit["sigma_prior"]["df"], 4);
  assert!(fit.get("samples").is_none() && fit["sample"].get("retained_indices").is_none());
  assert_eq!(fit["estimates"][2]["name"], "sigma");
  assert_eq!(e[2]["data"]["rows"][2][2], fit["diagnostics"][0]["r_hat"]);
  assert_eq!(
    e[2]["data"]["rows"][15],
    json!(["sampler", "divergence_count", null])
  );
  assert_eq!(e[3]["result_type"], "PredictionResult");
  let row = &e[4]["data"]["rows"][0];
  assert_eq!(row.as_array().unwrap().len(), 12);
  let v = |i: usize| row[i].as_f64().unwrap();
  assert!(v(9) < v(8) && v(8) < v(10) && v(11) > 0.);
  assert_eq!(e[5]["data"]["sampler"], "gaussian_coordinate_gibbs");
  assert_eq!(e[6]["data"]["rows"][2], json!(["x", "r_hat", null]));
  let text = run("--text");
  for phrase in [
    "R-hat is unavailable",
    "95% credible intervals",
    "MCSE",
    "Prior on sigma",
    "Intercept prior at mean predictors",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
  let path = d.path().join("draws.parquet");
  assert!(!path.exists());
  fs::write(
    d.path().join("fit.td"),
    format!("{script}predict unused, posterior_predictive saving(draws.parquet)\nhead 1\n"),
  )
  .unwrap();
  let out = run("--json");
  let e = out
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(e[7]["result_type"], "PosteriorDrawsSavedResult");
  assert_eq!(
    e[7]["data"],
    json!({"format":"parquet","path":"draws.parquet","complete_observations":16,"chains":1,"draws":30,"row_count":480})
  );
  assert_eq!(e[8]["data"]["rows"], e[4]["data"]["rows"]);
  assert!(fs::read(path).unwrap().starts_with(b"PAR1"));
  fs::write(
    d.path().join("fit.td"),
    format!("{script}predict unused, posterior_predictive saving(second.parquet)\nhead 1\n"),
  )
  .unwrap();
  let text = run("--text");
  assert!(text.contains("second.parquet (complete rows = 16, chains = 1, draws per chain = 30)\n"));
}
