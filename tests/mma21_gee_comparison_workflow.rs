mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path, process::Output};

const SCRIPT: &str = include_str!("../examples/mma21p1panel/gee_comparison.td");
const INPUT: &str = include_str!("fixtures/mma21_gaussian_pa/negative_inputs.csv");
const PREDICTIONS: &str = "panel_gee_comparison_predictions.csv";

fn run(dir: &Path, mode: &str) -> Output {
  fs::write(dir.join("comparison.td"), SCRIPT).unwrap();
  tabdat_bin()
    .current_dir(dir)
    .args([mode, "-f", "comparison.td"])
    .output()
    .unwrap()
}

#[test]
fn comparison_reports_all_covariances_and_preserves_prediction_order() {
  let json = TestDir::new();
  fs::write(json.path().join("MOM.csv"), INPUT).unwrap();
  let output = run(json.path(), "--json");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let tables = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .filter(|event| event["result_type"] == "EstimateTableResult")
    .map(|event| event["data"].clone())
    .collect::<Vec<_>>();
  let expected = [
    ["ind_work", "ind_raw", "exch_work", "exch_raw"],
    ["ar1_work", "ar1_raw", "unstr_work", "unstr_raw"],
  ];
  assert_eq!(tables.len(), expected.len());
  for (table, names) in tables.iter().zip(expected) {
    assert_eq!(
      table["parameter_names"],
      serde_json::json!(["intercept", "lnwg"])
    );
    let models = table["models"].as_array().unwrap();
    assert_eq!(models.len(), names.len());
    for (model, name) in models.iter().zip(names) {
      assert_eq!(model["name"], name);
      assert_eq!(model["observation_count"], 320);
      assert_eq!(model["panel"]["group_count"], 32);
      assert_eq!(
        model["reference_distribution"],
        "asymptotic_standard_normal"
      );
      assert!(model["log_likelihood"].is_null() && model["inference_degrees_of_freedom"].is_null());
      if name.ends_with("_raw") {
        assert_eq!(model["covariance"], "unit_sandwich_uncorrected");
      }
    }
  }
  let exported = fs::read_to_string(json.path().join(PREDICTIONS)).unwrap();
  assert!(exported.lines().next().unwrap().ends_with(
    ",ind_mean,ind_residual,exch_mean,exch_residual,ar1_mean,ar1_residual,unstr_mean,unstr_residual",
  ));
  assert_eq!(exported.lines().count(), INPUT.lines().count());
  for (original, actual) in INPUT.lines().skip(1).zip(exported.lines().skip(1)) {
    let original = original
      .split(',')
      .take(9)
      .map(|cell| cell.parse::<f64>().unwrap());
    let actual = actual
      .split(',')
      .take(9)
      .map(|cell| cell.parse::<f64>().unwrap());
    assert!(original.eq(actual));
  }

  let text = TestDir::new();
  fs::write(text.path().join("MOM.csv"), INPUT).unwrap();
  let output = run(text.path(), "--text");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let readable = String::from_utf8(output.stdout).unwrap();
  assert!(readable.contains("effects.\nStored fit report ind_work"));
  assert!(readable.contains("effects.\nStored fit report exch_work"));
  assert!(readable.contains("Estimate\tar1_work\tar1_raw\tunstr_work\tunstr_raw"));
  assert_eq!(
    fs::read_to_string(text.path().join(PREDICTIONS)).unwrap(),
    exported
  );

  fs::write(text.path().join(PREDICTIONS), "existing file").unwrap();
  let collision = run(text.path(), "--text");
  assert!(!collision.status.success());
  assert_eq!(
    fs::read_to_string(text.path().join(PREDICTIONS)).unwrap(),
    "existing file"
  );
}

#[test]
fn incomplete_panel_fails_before_any_model_or_export() {
  let dir = TestDir::new();
  let (remaining, _) = INPUT.trim_end().rsplit_once('\n').unwrap();
  fs::write(dir.path().join("MOM.csv"), remaining).unwrap();
  let output = run(dir.path(), "--json");
  assert!(!output.status.success());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(!stdout.contains("GaussianGee"));
  assert!(!stdout.contains("EstimateStoreResult"));
  assert!(!dir.path().join(PREDICTIONS).exists());
}
