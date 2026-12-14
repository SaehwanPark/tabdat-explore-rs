mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

const DATA: &str = include_str!("../crates/tabdat-stats/tests/fixtures/survey/binary_sample.csv");
const SCRIPT: &str = include_str!("../examples/nhanes-survey/binary.td");

fn run(mode: &str) -> std::process::Output {
  let dir = TestDir::new();
  let names = "sampl,strata,psu,finalwgt,female,height,weight,highbp";
  fs::write(
    dir.path().join("data.csv"),
    DATA.replacen("i,h,u,w,member,a,b,y", names, 1),
  )
  .unwrap();
  let script = SCRIPT.replace(
    "use nhanes2d.dta",
    "use data.csv\ngenerate age = (sampl * sampl) + 1",
  );
  let script = script.replace(
    "export binary_native.csv",
    "svyset sampl [pweight=age]\nsvy: logit female height weight",
  );
  fs::write(dir.path().join("binary.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "binary.td"])
    .output()
    .unwrap()
}

#[test]
fn survey_binary_json_keeps_index_covariance_odds_and_design_inference_separate() {
  let out = run("--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let rows = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert!(
    !rows
      .iter()
      .any(|r| r.get("error").is_some_and(|v| !v.is_null()))
  );
  let fits = rows
    .iter()
    .filter(|r| r["result_type"] == "SurveyBinaryResult")
    .collect::<Vec<_>>();
  assert_eq!(fits.len(), 5);
  for (i, fit) in fits.iter().enumerate() {
    let data = &fit["data"];
    let name = ["logistic", "logistic", "probit", "probit", "logit"][i];
    assert_eq!(data["estimator"], name);
    assert_eq!(data["glm"]["model"], name);
    assert_eq!(data["parameter_scale"], "linear_index");
    assert_eq!(
      data["reported_scale"],
      if i < 2 { "odds_ratio" } else { "linear_index" }
    );
    assert!(data["r_squared"].is_null());
    assert_eq!(data["information"], "expected_fisher");
    if i < 4 {
      let sub = i % 2 == 1;
      let p = if sub { 4 } else { 5 };
      assert_eq!(data["summary"]["design_df"], 8);
      assert_eq!(data["domain_count"], if sub { 46 } else { 92 });
      assert_eq!(data["domain_psus"], if sub { 8 } else { 12 });
      assert_eq!(data["covariance_matrix"].as_array().unwrap().len(), p);
      assert_eq!(data["glm"]["slope_test"]["df_num"], p - 1);
      assert_eq!(data["glm"]["slope_test"]["df_denom"], 10 - p);
    }
    if i < 2 {
      let ratio = data["glm"]["odds_ratios"][1]["value"].as_f64().unwrap();
      let log_odds = data["coefficients"][1]["value"].as_f64().unwrap();
      assert!((ratio - log_odds.exp()).abs() < 1e-10);
    } else {
      assert!(data["glm"].get("odds_ratios").is_none());
    }
  }
  assert_eq!(
    rows
      .iter()
      .filter(|r| r["result_type"] == "PredictionResult")
      .count(),
    16
  );
  for row in &rows {
    match row["result_type"].as_str().unwrap() {
      "LincomResult" => assert_eq!(row["data"]["df_residual"], 8),
      "TestResult" => assert_eq!(row["data"]["df_residual"], 7),
      _ => {}
    }
  }
}

#[test]
fn survey_binary_terminal_and_discovery_describe_the_link_and_odds() {
  let out = run("--text");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let text = String::from_utf8_lossy(&out.stdout);
  for fragment in [
    "Survey logit regression",
    "Survey logistic regression",
    "Survey probit regression",
    "Odds ratio",
    "baseline odds",
    "lincom use log odds",
    "Fisher scoring converged",
    "adjusted Wald F(4, 5)",
    "adjusted Wald F(3, 6)",
    "Subpopulation \"female\" = 1, 46 observations in 8 PSUs",
  ] {
    assert!(text.contains(fragment), "{fragment}\n{text}");
  }
  assert!(!text.contains("Weighted R-squared"));
  for option in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", option, "svy"])
      .output()
      .unwrap();
    assert!(out.status.success());
    let json = String::from_utf8_lossy(&out.stdout);
    for name in ["logit", "logistic", "probit"] {
      assert!(json.contains(name), "{json}");
    }
  }
}
