mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn logit_reports_two_parameters_and_supports_both_predictive_scales() {
  let d = TestDir::new();
  fs::write(
    d.path().join("inputs.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"),
  )
  .unwrap();
  let script = "use inputs.csv\nbayes, chains(2) draws(100) burnin(50) seed(10): logit u x\nestat bayes\npredict p, pr interval level(90)\npredict sim, posterior_predictive interval std\nhead 1\n";
  let run = |mode, extra: &str| {
    fs::write(d.path().join("model.td"), format!("{script}{extra}")).unwrap();
    let out = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "model.td"])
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
  let out = run(
    "--json",
    "predict raw, posterior_predictive saving(binary.parquet)\n",
  );
  let e = out
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(e.len(), 7);
  assert_eq!(e[1]["result_type"], "BayesMcmcResult");
  let r = &e[1]["data"];
  assert_eq!(r["sampler"], "bernoulli_logit_slice");
  assert_eq!(
    r["priors"][0]["prior"],
    json!({"family":"normal","mean":0.0,"sd":1.5})
  );
  assert_eq!(r["command_name"], "logit");
  assert!(r["sigma_prior"].is_null());
  assert_eq!(r["estimates"].as_array().unwrap().len(), 2);
  assert_eq!(e[2]["data"]["rows"].as_array().unwrap().len(), 11);
  let row = &e[5]["data"]["rows"][0];
  let at = |i: usize| row[i].as_f64().unwrap();
  assert!(0. < at(9) && at(9) < at(8) && at(8) < at(10) && at(10) < 1.);
  assert_eq!((at(12), at(13)), (0., 1.));
  assert!((at(14).powi(2) - at(11) * (1. - at(11))).abs() < 1e-14);
  assert_eq!(e[6]["data"]["row_count"], 3200);
  let saved = tabdat_bin()
    .current_dir(d.path())
    .args(["--json", "-c", "use binary.parquet", "-c", "head 3200"])
    .output()
    .unwrap();
  assert!(saved.status.success());
  let frame: Value = serde_json::from_str(
    String::from_utf8_lossy(&saved.stdout)
      .lines()
      .next_back()
      .unwrap(),
  )
  .unwrap();
  let rows = frame["data"]["rows"].as_array().unwrap();
  assert_eq!(rows.len(), 3200);
  assert!(rows.iter().all(|r| matches!(r[3].as_f64(), Some(0. | 1.))));
  let frequency = rows
    .iter()
    .step_by(16)
    .map(|r| r[3].as_f64().unwrap())
    .sum::<f64>()
    / 200.;
  assert!((frequency - at(11)).abs() < 1e-15);
  let text = run("--text", "");
  assert!(text.contains("Bayesian logit") && text.contains("bernoulli_logit_slice"));
  assert!(!text.contains("Prior on sigma"));
  let help = tabdat_bin()
    .args(["--json", "--help-topic", "bayes_prefix"])
    .output()
    .unwrap();
  let body = serde_json::from_slice::<Value>(&help.stdout).unwrap();
  let topic = body["data"]["text"].as_str().unwrap();
  assert!(topic.contains("Bernoulli") && topic.contains("pr interval"));
}
