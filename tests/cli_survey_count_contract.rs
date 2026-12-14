mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

const DATA: &str = include_str!("../crates/tabdat-stats/tests/fixtures/survey/count_sample.csv");
const SCRIPT: &str = include_str!("../examples/nhanes-survey/poisson.td");

fn run(mode: &str) -> std::process::Output {
  let dir = TestDir::new();
  fs::write(dir.path().join("data.csv"), DATA).unwrap();
  let script=SCRIPT.replace("use nhanes2d.dta",r#"use data.csv
sql """SELECT i AS sampl,h AS strata,u AS psu,w AS finalwgt,member AS rural,
  count+1 AS houssiz,40+a*10 AS age,(i%3==0)::INTEGER AS female FROM active ORDER BY i""" into sample"#);
  fs::write(dir.path().join("poisson.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "poisson.td"])
    .output()
    .unwrap()
}

#[test]
fn survey_count_example_renders_adjusted_tests_and_descriptive_diagnostics() {
  let out = run("--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stdout)
  );
  let events = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  let get = |kind: &str| {
    events
      .iter()
      .filter(|e| e["result_type"] == kind)
      .collect::<Vec<_>>()
  };
  let fits = get("SurveyCountResult");
  assert_eq!(fits.len(), 2);
  assert_eq!(get("PredictionResult").len(), 8);
  assert_eq!(get("ExportResult").len(), 1);
  for (i, r) in fits.iter().enumerate() {
    let data = &r["data"];
    let glm = &data["glm"];
    assert_eq!(data["estimator"], "poisson");
    assert_eq!(data["reported_scale"], "linear_index");
    assert_eq!(data["outcome"], "others");
    assert_eq!(data["domain_psus"], if i == 1 { 8 } else { 12 });
    assert_eq!(data["summary"]["design_df"], 8);
    assert_eq!(glm["model"], "poisson");
    assert!(glm["count"]["mean_deviance"].as_f64().unwrap() > 0.);
    assert!(glm["count"]["mean_squared_pearson"].as_f64().unwrap() > 0.);
    assert!(glm.get("odds_ratios").is_none());
    assert_eq!(glm["slope_test"]["df_num"], 4 - i);
    assert_eq!(glm["slope_test"]["df_denom"], 5 + i);
    assert_eq!(get("TestResult")[i]["data"]["df_residual"], 7);
    assert_eq!(get("LincomResult")[i]["data"]["df_residual"], 8);
  }
  let out = run("--text");
  let text = String::from_utf8_lossy(&out.stdout);
  assert!(out.status.success(), "{text}");
  for s in [
    "Survey Poisson regression of others",
    "Weighted mean deviance",
    "mean squared Pearson residual",
    "adjusted Wald F(4, 5)",
    "adjusted Wald F(3, 6)",
    "F(2, 7)",
  ] {
    assert!(text.contains(s), "{s}\n{text}");
  }
  assert!(!text.contains("Odds ratio"));
}

#[test]
fn discovery_distinguishes_survey_poisson_mean_uncertainty_from_count_outcomes() {
  for cmd in ["svy", "predict"] {
    for option in ["--help-topic", "--describe-command"] {
      let out = tabdat_bin().args(["--json", option, cmd]).output().unwrap();
      assert!(out.status.success());
      let text = String::from_utf8_lossy(&out.stdout);
      assert!(
        text.contains(if cmd == "svy" { "poisson" } else { "mu" }),
        "{text}"
      );
    }
  }
}
