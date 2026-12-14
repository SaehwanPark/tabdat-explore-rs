mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn discover_explicit_latent_law_and_known_variance_ratio() {
  let get = |flag| {
    let out = tabdat_bin()
      .args(["--json", flag, "eivlogit"])
      .output()
      .unwrap();
    assert!(out.status.success());
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = get("--describe-command");
  assert_eq!(schema["arguments"].as_array().unwrap().len(), 2);
  assert!(
    schema["arguments"]
      .as_array()
      .unwrap()
      .iter()
      .all(|v| v["required"] == true)
  );
  for (i, name) in ["uniform01", "ratio", "robust"].iter().enumerate() {
    assert_eq!(schema["options"][i]["name"], *name);
    assert_eq!(schema["options"][i]["required"], i != 2);
  }
  let help = get("--help-topic");
  for s in [
    schema["syntax"].as_str().unwrap(),
    "latent(w)",
    "r/12",
    "N/(N−1)",
    "pr se",
    "logit-Wald",
  ] {
    assert!(help["text"].as_str().unwrap().contains(s), "{s}");
  }
}

#[test]
fn likelihood_prediction_and_sandwich_are_explicit_in_both_formats() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/eiv_logit/inputs.csv"),
  )
  .unwrap();
  fs::write(d.path().join("fit.td"),"use data.csv\neivlogit y mixed, uniform01 ratio(1)\npredict p, pr interval\npredict s, pr se\neivlogit y mixed, uniform01 ratio(1) robust\npredict r, pr interval level(90)\nhead 1\n").unwrap();
  let run = |mode| {
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
  };
  let json = run("--json");
  assert_eq!(json, run("--json"));
  let rows = json
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(rows.len(), 7);
  for (i, cov) in [(1, "observed_information"), (4, "robust")] {
    assert_eq!(rows[i]["result_type"], "EivLogitResult");
    let f = &rows[i]["data"];
    assert_eq!(f["observation_count"], 32);
    assert_eq!(f["event_count"], 17);
    assert_eq!(f["latent_distribution"], "uniform01");
    assert_eq!(f["measurement_error"], "independent_normal");
    assert_eq!(f["ratio"], 1.);
    assert_eq!(f["covariance_type"], cov);
    assert_eq!(f["reference_distribution"], "asymptotic_standard_normal");
    assert_eq!(f["confidence_level"], 95);
    assert_eq!(f["quadrature_nodes"], 64);
    assert_eq!(f["check_nodes"], 128);
    assert_eq!(
      f["sample"],
      json!({"total_observations":32,"dropped_observations":0})
    );
    assert_eq!(f["coefficients"][1]["name"], "latent(mixed)");
    assert!((f["coefficients"][1]["value"].as_f64().unwrap() - 3.462713).abs() < 1e-6);
    assert!(
      f["threshold_log_likelihood"].as_f64().unwrap() < f["log_likelihood"].as_f64().unwrap()
    );
  }
  assert_ne!(rows[1]["data"]["covariance"], rows[4]["data"]["covariance"]);
  let text = run("--text");
  for s in [
    "Measurement-error logit",
    "Uniform(0,1)",
    "variance ratio = 1",
    "Brier score",
    "Infinite-slope limit",
    "Inverse observed information",
    "N/(N-1)",
    "latent(mixed)",
    "p_lower",
    "r_upper",
  ] {
    assert!(text.contains(s), "{s}: {text}");
  }
}
