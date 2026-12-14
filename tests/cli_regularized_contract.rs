mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn regularized_discovery_uses_executable_linear_syntax() {
  for name in ["lasso", "ridge", "elasticnet", "postlasso"] {
    let get = |flag| {
      let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
      assert!(out.status.success());
      serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
    };
    let schema = get("--describe-command");
    assert_eq!(schema["arguments"][2]["required"], true);
    let help = get("--help-topic");
    let content = help["text"].as_str().unwrap();
    assert!(content.contains(schema["syntax"].as_str().unwrap()));
    for term in [
      "supplied predictor units",
      "alpha(1)",
      "predict",
      "residuals",
    ] {
      assert!(content.contains(term), "{name}: {term}");
    }
    if name == "postlasso" {
      assert!(content.contains("selection uncertainty"));
    }
  }
}

#[test]
fn fixed_penalties_preserve_distinct_outputs_and_ols_refit_caution() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"),
  )
  .unwrap();
  fs::write(d.path().join("model.td"),"use data.csv\nlasso linear y x z w, alpha(0.55)\npredict fit\nridge linear y x z w, noconstant\npredict err, residuals\nelasticnet linear y x z w, alpha(0.35) l1_ratio(0.6)\npostlasso linear y x z w, alpha(0.55) robust\npredict post\nhead 1\n").unwrap();
  let run = |mode| {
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
  let raw = run("--json");
  assert_eq!(run("--json"), raw);
  let e = raw
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(e.len(), 9);
  for (idx, name) in [
    (1, "Lasso"),
    (3, "Ridge"),
    (5, "Elasticnet"),
    (6, "Postlasso"),
  ] {
    assert_eq!(e[idx]["result_type"], format!("{name}RegressionResult"));
    let f = &e[idx]["data"];
    assert_eq!(f["observation_count"], 16);
    assert_eq!(
      f["sample"],
      json!({"total_observations":16,"dropped_observations":0})
    );
    assert_eq!(f["predictors"], json!(["x", "z", "w"]));
    assert!(f.get("residuals").is_none());
    if idx != 6 {
      assert!(f["inference"].is_null() && f["coefficients"][0]["standard_error"].is_null());
    }
  }
  assert_eq!(e[1]["data"]["selected_predictors"], json!(["x", "w"]));
  assert_eq!(e[3]["data"]["l2_penalty"], 1. / 16.);
  assert_eq!(e[3]["data"]["coefficients"][0]["name"], "x");
  assert_eq!(e[5]["data"]["l1_ratio"], 0.6);
  let post = &e[6]["data"];
  assert_eq!(post["inference"], "fixed_selected_design_only");
  assert_eq!(post["covariance"], "robust");
  assert_eq!(post["residual_df"], 13);
  assert_eq!(post["covariance_matrix"].as_array().unwrap().len(), 3);
  assert_eq!(post["penalized_slopes"], e[1]["data"]["penalized_slopes"]);
  assert_eq!(post["coefficients"][2]["name"], "w");
  assert!((post["coefficients"][1]["value"].as_f64().unwrap() - 1.0092870865925623).abs() < 1e-11);
  let text = run("--text");
  let table = text.split("P>|t|").nth(1).unwrap().trim_start_matches('\n');
  let lines = table.lines().take(3).collect::<Vec<_>>();
  assert!(lines.iter().all(|line| line.len() == 76), "{lines:?}");
  assert!(lines[1].contains("e-"), "{lines:?}");
  for term in [
    "Jacobi SVD",
    "Coordinate sweeps",
    "relative KKT error",
    "l1_ratio = 0.6",
    "HC1",
    "residual df = 13",
    "ignore selection uncertainty",
  ] {
    assert!(text.contains(term), "{term}");
  }
}
