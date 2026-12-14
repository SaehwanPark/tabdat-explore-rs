mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

const SOURCE: &str = include_str!("../examples/nhanes-survey/summaries.td");
const INPUT: &str = include_str!("../crates/tabdat-stats/tests/fixtures/survey/sample.csv");

fn run(text: &str, mode: &str) -> std::process::Output {
  let dir = TestDir::new();
  let data = INPUT.replacen(
    "id,h,unit,w,a,b,x,domain",
    "age,strata,psu,finalwgt,height,weight,heartatk,female",
    1,
  );
  fs::write(dir.path().join("sample.csv"), data).unwrap();
  fs::write(
    dir.path().join("survey.td"),
    text.replace(
      "use nhanes2d.dta",
      "use sample.csv\ngenerate rural = heartatk",
    ),
  )
  .unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "survey.td"])
    .output()
    .unwrap()
}

fn events(out: &std::process::Output) -> Vec<Value> {
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect()
}

#[test]
fn published_script_exposes_domain_counts_design_and_probability_weighted_totals() {
  let text = format!("{SOURCE}\nstatus\nsvyset, clear\nstatus\n");
  let out = run(&text, "--json");
  assert!(out.status.success(), "{out:?}");
  let events = events(&out);
  assert_eq!(events.len(), 12);
  assert_eq!(events[2]["result_type"], "SvysetResult");
  assert_eq!(events[2]["data"], events[3]["data"]);
  let design = &events[2]["data"]["design"];
  assert_eq!(design["weight"], "finalwgt");
  assert_eq!(design["psu"], "psu");
  assert_eq!(design["strata"], "strata");
  for (i, stat, n, df) in [
    (4, "mean", 27, 6),
    (5, "total", 27, 6),
    (6, "mean", 16, 6),
    (7, "mean", 16, 6),
    (8, "total", 16, 6),
  ] {
    assert_eq!(events[i]["result_type"], "SvyResult");
    let body = &events[i]["data"];
    assert_eq!(&body["design"], design);
    assert_eq!(body["estimation_state"], "unchanged");
    assert_eq!(body["variance"], "taylor_linearized_with_replacement");
    assert_eq!(body["statistic"], stat);
    assert_eq!(body["domain_count"], n);
    assert_eq!(body["summary"]["design_df"], df);
    assert_eq!(body["summary"]["psus"], 9);
    assert_eq!(body["ci_distribution"], "student_t");
  }
  let n = events[8]["data"]["estimates"][0].as_f64().unwrap();
  assert!((n - 4.75).abs() < 1e-12);
  assert_eq!(&events[9]["data"]["dataset"]["survey_metadata"], design);
  assert!(events[10]["data"]["design"].is_null());
  assert!(
    events[11]["data"]["dataset"]
      .get("survey_metadata")
      .is_none()
  );
  let terminal = run(&text, "--text");
  assert!(terminal.status.success(), "{terminal:?}");
  let rendered = String::from_utf8_lossy(&terminal.stdout);
  assert_eq!(
    rendered
      .lines()
      .filter(|s| s.starts_with("Survey design"))
      .count(),
    8
  );
  let mut lines = rendered.lines().skip_while(|s| !s.starts_with("Variable"));
  let width = lines.next().unwrap().len();
  assert!(width <= 80);
  for _ in 0..4 {
    assert_eq!(lines.next().unwrap().len(), width);
  }
  for phrase in [
    "Taylor linearization",
    "design df 6",
    "16 observations in 8 PSUs",
    "4.75000000",
    "No survey design declared",
  ] {
    assert!(rendered.contains(phrase), "{phrase}");
  }
}

#[test]
fn invalid_sampling_design_stops_before_reporting_any_estimate() {
  let out = run(&SOURCE.replace("strata(strata)", "strata(age)"), "--json");
  assert!(!out.status.success());
  assert!(!events(&out).iter().any(|r| r["result_type"] == "SvyResult"));
  assert!(String::from_utf8_lossy(&out.stdout).contains("at least two PSUs"));
}

#[test]
fn design_and_domain_assumptions_are_discoverable() {
  for (cmd, phrases) in [
    ("svy", ["subpop", "PSUs minus", "zero", "95%"]),
    ("svyset", ["pweight", "strata", "replacement", "clear"]),
  ] {
    let out = tabdat_bin()
      .args(["--json", "--help-topic", cmd])
      .output()
      .unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    for phrase in phrases {
      assert!(
        v["data"]["text"].as_str().unwrap().contains(phrase),
        "{phrase}"
      );
    }
    let out = tabdat_bin()
      .args(["--json", "--describe-command", cmd])
      .output()
      .unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["data"]["name"], cmd);
    if cmd == "svy" {
      assert!(
        v["data"]["syntax"]
          .as_str()
          .unwrap()
          .contains("regress outcome")
      );
    }
  }
}

#[test]
fn survey_regression_exposes_design_inference_and_distinguishes_adjusted_df() {
  let script = r#"use nhanes2d.dta
svyset psu [pweight=finalwgt], strata(strata)
svy, subpop(female): regress height weight heartatk
lincom _cons + 2 * weight - 0.25 * heartatk + 0.75
test weight heartatk
svyset, clear
drop psu finalwgt strata height female
predict point, xb interval
predict uncertainty, stdp
"#;
  let output = run(script, "--json");
  assert!(output.status.success(), "{output:?}");
  let rows = events(&output);
  assert_eq!(rows.len(), 10);
  assert_eq!(rows[3]["result_type"], "SurveyRegressionResult");
  let fit = &rows[3]["data"];
  assert_eq!(fit["outcome"], "height");
  assert_eq!(fit["summary"]["observation_count"], 27);
  assert_eq!(fit["summary"]["design_df"], 6);
  assert_eq!(fit["domain_count"], 16);
  assert_eq!(fit["domain_psus"], 8);
  assert_eq!(
    fit["parameter_names"],
    serde_json::json!(["intercept", "weight", "heartatk"])
  );
  assert_eq!(fit["covariance_matrix"].as_array().unwrap().len(), 3);
  assert_eq!(fit["sample"]["weights"].as_array().unwrap().len(), 27);
  assert_eq!(fit["domain_indices"].as_array().unwrap().len(), 16);
  assert_eq!(fit["test_distribution"], "adjusted_wald_f");
  assert_eq!(fit["variance"], "taylor_linearized_with_replacement");
  assert_eq!(rows[4]["data"]["df_residual"], 6);
  assert_eq!(rows[4]["data"]["design_df"], 6);
  assert_eq!(rows[5]["data"]["df"], 2);
  assert_eq!(rows[5]["data"]["df_residual"], 5);
  assert_eq!(rows[5]["data"]["design_df"], 6);
  assert_eq!(rows[5]["data"]["is_chi2"], false);
  assert_eq!(rows[8]["result_type"], "PredictionResult");
  assert_eq!(rows[9]["result_type"], "PredictionResult");
  let cli = run(script, "--text");
  assert!(cli.status.success(), "{cli:?}");
  let text = String::from_utf8_lossy(&cli.stdout);
  for fragment in [
    "Survey linear regression of height",
    "Subpopulation \"female\" = 1",
    "8 PSUs",
    "Weighted R-squared",
    "t reference with design df = 6",
    "Adjusted Wald test with design df = 6",
    "F(2, 5)",
  ] {
    assert!(text.contains(fragment), "{text}");
  }
  assert!(!text.contains("residual df"));
  for line in text.lines().filter(|l| {
    l.starts_with("intercept") || l.starts_with("weight ") || l.starts_with("heartatk ")
  }) {
    assert!(line.len() <= 80, "{line}");
  }
}
