mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn bayes_linear_syntax_and_interval_meaning_are_discoverable() {
  let get = |flag| {
    let output = tabdat_bin()
      .args(["--json", flag, "bayes"])
      .output()
      .unwrap();
    assert!(output.status.success());
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
  };
  let schema = get("--describe-command");
  assert_eq!(
    schema["arguments"][2],
    json!({"name":"indepvars","required":true})
  );
  let help = get("--help-topic");
  let text = help["text"].as_str().unwrap();
  assert!(text.contains(schema["syntax"].as_str().unwrap()));
  assert!(text.contains("credible intervals") && text.contains("plug-in"));
}

#[test]
fn direct_bayesian_ridge_retains_points_and_separates_conditional_uncertainty() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"),
  )
  .unwrap();
  fs::write(d.path().join("models.td"),"use data.csv\nbayes linear y x z w\npredict xhat, xb\npredict err, residuals\nhead 1\nbayes linear y x z w, n_iter(1)\nbayes linear y x z w, tol(1e-8) noconstant\n").unwrap();
  let run = |mode| {
    let out = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "models.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
  };
  let events: Vec<Value> = run("--json")
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert_eq!(events.len(), 7);
  assert_eq!(events[1]["result_type"], "BayesRegressionResult");
  let fit = &events[1]["data"];
  assert_eq!(fit["estimator"], "bayesian_ridge");
  assert_eq!(
    fit["sample"],
    json!({"total_observations":16,"dropped_observations":0})
  );
  assert_eq!(fit["n_iter"], 4);
  assert_eq!(fit["converged"], true);
  assert_eq!(fit["credible_level"], 95);
  assert_eq!(fit["posterior_parameter_names"], json!(["x", "z", "w"]));
  assert_eq!(fit["posterior_method"], "conditional_gaussian_slopes");
  assert_eq!(fit["posterior_covariance"].as_array().unwrap().len(), 3);
  assert_eq!(fit["coefficients"][0]["name"], "intercept");
  assert_eq!(fit["posterior"][0]["name"], "x");
  assert_eq!(fit["coefficients"][1]["value"], fit["posterior"][0]["mean"]);
  assert!(fit["coefficients"][1]["standard_error"].is_null());
  let near = |x: &Value, expected: f64| {
    assert!(
      (x.as_f64().unwrap() - expected).abs() < 1e-10,
      "{x} vs {expected}"
    )
  };
  near(&fit["alpha"], 1.9463716238667925);
  near(&fit["lambda_"], 1.9320452376819026);
  near(&fit["posterior"][0]["mean"], 1.0138525408475196);
  let row = &events[4]["data"]["rows"][0];
  let xb =
    1.0180657131462691 + 2. * 1.0138525408475196 + 5. * 0.06480210858676495 + 0.7050633824748099;
  near(&row[8], xb);
  near(&row[9], 4.7 - xb);
  assert_eq!(events[5]["data"]["converged"], false);
  assert!(events[5]["data"]["last_slope_change"].is_null());
  assert_eq!(events[6]["data"]["intercept_treatment"], "excluded");
  assert_eq!(events[6]["data"]["coefficients"][0]["name"], "x");
  let text = run("--text");
  for phrase in [
    "Bayesian ridge",
    "Noise precision",
    "prior precision",
    "Plug-in intercept",
    "95% credible intervals",
    "Iteration limit reached before convergence",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
  assert!(!text.contains("P>|t|"));
}
