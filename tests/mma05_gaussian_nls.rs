mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Output};

fn execute(dir: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma05p2nls/gaussian.td"))
    .output()
    .unwrap()
}

#[test]
fn gaussian_comparison_script_keeps_ordinary_wire_shape_and_exports_current_means() {
  for mode in ["--text", "--json"] {
    let dir = TestDir::new();
    let mut data = "source_row,y,x\n".to_string();
    for i in 0..40 {
      let x = i as f64 / 20.;
      let y = (-0.2 + 0.6 * x).exp() + ((7 * i) % 11) as f64 / 100.;
      data.push_str(&format!("{},{y},{x}\n", i + 1));
    }
    fs::write(dir.path().join("nls.csv"), data).unwrap();
    let output = execute(&dir, mode);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
      output.status.success(),
      "{stdout}\n{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let export = dir.path().join("gaussian_predictions.csv");
    let contents = fs::read_to_string(&export).unwrap();
    assert_eq!(contents.lines().count(), 41);
    assert_eq!(contents.lines().next(), Some("source_row,y,x,mu,residual"));
    if mode == "--text" {
      for phrase in [
        "Nonlinear Gaussian working likelihood",
        "ML scale uses RSS/N",
        "Descriptive sigma/SE",
        "No test at sigma=0",
        "N/(N-1)",
      ] {
        assert!(stdout.contains(phrase), "missing {phrase}");
      }
      continue;
    }
    let rows: Vec<Value> = stdout
      .lines()
      .map(|s| serde_json::from_str(s).unwrap())
      .collect();
    let fits: Vec<_> = rows
      .iter()
      .filter(|r| {
        matches!(
          r["result_type"].as_str(),
          Some("NlsResult" | "GaussianNlsResult")
        )
      })
      .collect();
    let table = rows
      .iter()
      .find(|r| r["result_type"] == "EstimateTableResult")
      .unwrap();
    let reports = table["data"]["models"].as_array().unwrap();
    assert_eq!(fits.len(), 4);
    assert_eq!(reports.len(), 4);
    for i in 0..2 {
      let base = &fits[i]["data"];
      assert_eq!(fits[i]["result_type"], "NlsResult");
      assert!(base.get("gaussian").is_none() && base["log_likelihood"].is_null());
      assert_eq!(base["inference"]["degrees_of_freedom"], 38);
      let g = &fits[i + 2]["data"];
      let joint = &g["gaussian"];
      let report = &reports[i + 2];
      assert_eq!(fits[i + 2]["result_type"], "GaussianNlsResult");
      assert_eq!(g["fitted_values"], base["fitted_values"]);
      assert_eq!(g["residuals"], base["residuals"]);
      assert_eq!(g["robust"], i == 1);
      assert_eq!(
        g["covariance_correction"],
        if i == 0 { 1. } else { 40. / 39. }
      );
      assert_eq!(
        g["inference"]["reference_distribution"],
        "asymptotic_standard_normal"
      );
      assert!(g["inference"]["degrees_of_freedom"].is_null());
      assert_eq!(joint["joint_parameter_names"], json!(["a", "b", "sigma"]));
      assert_eq!(
        joint["joint_covariance_matrix"],
        report["covariance_matrix"]
      );
      assert_eq!(joint["log_likelihood"], report["log_likelihood"]);
      assert!(joint["sigma"]["statistic"].is_null() && joint["sigma"]["p_value"].is_null());
      assert!(joint["sigma_over_standard_error"].as_f64().unwrap() > 0.);
      assert_eq!(report["coefficients"][2]["value"], joint["sigma"]["value"]);
      for (j, row) in contents.lines().skip(1).enumerate() {
        let fields: Vec<_> = row.split(',').map(|v| v.parse::<f64>().unwrap()).collect();
        assert_eq!(fields[0], (j + 1) as f64);
        assert!((fields[3] - g["fitted_values"][j].as_f64().unwrap()).abs() < 1e-12);
        assert!((fields[4] - (fields[1] - fields[3])).abs() < 1e-12);
      }
    }
    assert!(!execute(&dir, mode).status.success());
    assert_eq!(fs::read_to_string(export).unwrap(), contents);
  }
}

#[test]
fn gaussian_comparison_script_stops_before_export_on_invalid_source() {
  for data in [
    "1,1,0\n3,2,1\n4,3,2\n",
    "1,1,0\n2,0,1\n3,3,2\n",
    "1,1,0\n2,2,0\n3,3,0\n",
  ] {
    let dir = TestDir::new();
    fs::write(
      dir.path().join("nls.csv"),
      format!("source_row,y,x\n{data}"),
    )
    .unwrap();
    let output = execute(&dir, "--json");
    assert!(!output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let failure: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(failure["error"]["type"], "ScriptError");
    assert_eq!(failure["error"]["line"], 4);
    assert_eq!(failure["error"]["message"], "sql failed");
    assert!(!stdout.contains("NlsResult"));
    assert!(!dir.path().join("gaussian_predictions.csv").exists());
  }
}
