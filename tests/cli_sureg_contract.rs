mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

const INPUT: &str = include_str!("../crates/tabdat-stats/tests/fixtures/sureg/sample.csv");
const SCRIPT: &str = include_str!("../examples/mma13p2bayesgibbs/sureg/paired.td");

fn run(script: &str, mode: &str) -> (Output, Option<String>) {
  let dir = TestDir::new();
  let data = INPUT.replacen("id,a,b,c3,y1,y2,y3", "id,x1,x2,c3,y1,y2,y3", 1);
  fs::write(dir.path().join("observations.csv"), data).unwrap();
  fs::write(dir.path().join("system.td"), script).unwrap();
  let output = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "system.td"])
    .output()
    .unwrap();
  let csv = fs::read_to_string(dir.path().join("paired_native.csv")).ok();
  (output, csv)
}

#[test]
fn paired_equations_report_a_joint_model_and_predict_on_current_rows() {
  let (out, csv) = run(SCRIPT, "--json");
  assert!(out.status.success(), "{out:?}");
  let events: Vec<Value> = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert_eq!(events.len(), 12);
  assert_eq!(events[1]["result_type"], "SuregResult");
  let d = &events[1]["data"];
  assert_eq!(d["estimator"], "one_step_feasible_gls");
  assert!(d.get("iteration").is_none());
  assert_eq!(d["observation_count"], 46);
  assert_eq!(d["covariance_divisor"], 46);
  assert_eq!(d["residual_source"], "initial_ols");
  assert_eq!(d["ci_distribution"], "standard_normal");
  assert_eq!(d["ci_level"], 95.);
  assert_eq!(d["corr"], true);
  assert_eq!(d["sample"]["dropped_observations"], 2);
  assert_eq!(
    d["sample"]["retained_indices"],
    json!((0..48).filter(|i| ![1, 46].contains(i)).collect::<Vec<_>>())
  );
  assert_eq!(
    d["parameter_names"],
    json!(["y1__intercept", "y1__x1", "y2__intercept", "y2__x2"])
  );
  assert_eq!(d["independence_df"], 1);
  let corr = d["residual_correlation"][1][0].as_f64().unwrap();
  assert!((46. * corr.powi(2) - d["independence_chi2"].as_f64().unwrap()).abs() < 1e-12);
  let v = &d["covariance_matrix"];
  let cross = v[1][3].as_f64().unwrap();
  assert!(cross.abs() > 1e-10);
  let variance = v[1][1].as_f64().unwrap() + v[3][3].as_f64().unwrap() - 2. * cross;
  assert_eq!(events[2]["result_type"], "LincomResult");
  assert!(
    (events[2]["data"]["standard_error"]
      .as_f64()
      .unwrap()
      .powi(2)
      - variance)
      .abs()
      < 1e-12
  );
  assert_eq!(events[3]["result_type"], "TestResult");
  assert_eq!(events[3]["data"]["df"], 2);
  assert_eq!(events[3]["data"]["is_chi2"], true);
  for i in [4, 5, 7, 8, 9, 10] {
    assert_eq!(events[i]["result_type"], "PredictionResult");
  }
  assert_eq!(events[6]["result_type"], "DropResult");
  assert_eq!(events[11]["result_type"], "ExportResult");
  let csv = csv.unwrap();
  assert_eq!(csv.lines().count(), 49);
  let mut rows = csv.lines();
  let header: Vec<_> = rows.next().unwrap().split(',').collect();
  let col = |name| header.iter().position(|&s| s == name).unwrap();
  for (i, line) in rows.enumerate() {
    let values: Vec<_> = line.split(',').collect();
    assert!(!values[col("fit1")].is_empty());
    assert_eq!(values[col("res1")].is_empty(), i == 1);
    for name in ["fit2", "fit2_lower", "fit2_upper", "se2", "res2"] {
      assert_eq!(values[col(name)].is_empty(), i == 46);
    }
  }
  let (out, text_csv) = run(SCRIPT, "--text");
  assert!(out.status.success(), "{out:?}");
  assert_eq!(csv, text_csv.unwrap());
  let text = String::from_utf8_lossy(&out.stdout);
  for phrase in [
    "Seemingly unrelated regression",
    "46 common observations",
    "Equation y1",
    "Equation y2",
    "Initial OLS residual correlations",
    "Breusch-Pagan independence chi2(1)",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
}

#[test]
fn singular_system_stops_before_postestimation_or_export() {
  let (out, csv) = run(
    &SCRIPT.replace(
      "sureg (y1 x1) (y2 x2), corr",
      "generate duplicate = y1 * 2\nsureg (y1 x1) (duplicate x1)",
    ),
    "--json",
  );
  assert!(!out.status.success());
  let stdout = String::from_utf8_lossy(&out.stdout);
  assert!(stdout.contains("residual covariance"), "{stdout}");
  assert!(!stdout.contains("SuregResult"));
  assert!(!stdout.contains("PredictionResult"));
  assert!(csv.is_none());
}

#[test]
fn system_help_identifies_equation_syntax_and_covariance_assumptions() {
  for (option, field, phrases) in [
    (
      "--help-topic",
      "text",
      &["equation(y2)", "initial OLS", "outcome__variable", "isure"][..],
    ),
    (
      "--describe-command",
      "syntax",
      &["sureg", "corr", "isure"][..],
    ),
  ] {
    let out = tabdat_bin()
      .args(["--json", option, "sureg"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    for phrase in phrases {
      assert!(
        result["data"][field].as_str().unwrap().contains(phrase),
        "{phrase}"
      );
    }
  }
}

#[test]
fn iterated_fit_reports_its_final_weights_separately_from_the_ols_test() {
  let script = SCRIPT.replace(", corr", ", isure corr");
  let (out, csv) = run(&script, "--json");
  assert!(out.status.success(), "{out:?}");
  let events = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(events.len(), 12);
  let d = &events[1]["data"];
  assert_eq!(d["estimator"], "iterated_feasible_gls");
  assert_eq!(d["residual_source"], "initial_ols");
  assert_eq!(
    d["sample"]["retained_indices"],
    json!((0..48).filter(|i| ![1, 46].contains(i)).collect::<Vec<_>>())
  );
  assert_eq!(d["covariance_divisor"], 46);
  let it = &d["iteration"];
  assert!(it["iterations"].as_u64().unwrap() > 0);
  assert_eq!(it["tolerance"].as_f64().unwrap(), 1e-13);
  for key in ["max_relative_step", "max_covariance_change"] {
    let step = it[key].as_f64().unwrap();
    assert!((0.0..=1e-13).contains(&step));
  }
  assert!(it["log_likelihood"].as_f64().unwrap() > it["initial_log_likelihood"].as_f64().unwrap());
  assert_ne!(it["residual_covariance"], d["residual_covariance"]);
  let initial = d["residual_correlation"][0][1].as_f64().unwrap();
  assert!((46. * initial.powi(2) - d["independence_chi2"].as_f64().unwrap()).abs() < 1e-11);
  for j in 0..2 {
    let rmse = d["equations"][j]["rmse"].as_f64().unwrap();
    assert!((rmse.powi(2) - it["residual_covariance"][j][j].as_f64().unwrap()).abs() < 1e-11);
  }
  let (text, text_csv) = run(&script, "--text");
  assert!(text.status.success());
  assert_eq!(csv.unwrap(), text_csv.unwrap());
  let view = String::from_utf8_lossy(&text.stdout);
  for phrase in [
    "Iterated feasible GLS",
    "covariance updates",
    "Gaussian log likelihood",
    "Initial OLS residual correlations",
    "Final iterated residual correlations",
    "Breusch-Pagan independence",
  ] {
    assert!(view.contains(phrase), "{view}");
  }
  let (text, _) = run(&script.replace("isure corr", "isure"), "--text");
  assert!(text.status.success());
  let view = String::from_utf8_lossy(&text.stdout);
  assert!(view.contains("Iterated feasible GLS"));
  assert!(!view.contains("residual correlations"));
}
