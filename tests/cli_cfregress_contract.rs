mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn cfregress_help_and_schema_describe_corrected_covariance_and_predictions() {
  let get = |flag| {
    let output = tabdat_bin()
      .args(["--json", flag, "cfregress"])
      .output()
      .unwrap();
    assert!(output.status.success());
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
  };
  let schema = get("--describe-command");
  let help = get("--help-topic");
  let text = help["text"].as_str().unwrap();
  assert!(text.contains(schema["syntax"].as_str().unwrap()));
  for part in [
    "stacked",
    "noconstant",
    "strong identification",
    "estat firststage",
    "estat endogenous",
    "predict fitted",
  ] {
    assert!(text.contains(part), "{part}");
  }
  assert_eq!(schema["arguments"][1]["required"], false);
  let options = schema["options"].as_array().unwrap();
  assert_eq!(options.len(), 5);
  for (i, word) in ["endog", "iv", "robust", "cluster", "noconstant"]
    .iter()
    .enumerate()
  {
    assert_eq!(options[i]["name"], *word);
    assert_eq!(options[i]["required"], i < 2);
  }
}

#[test]
fn cfregress_scripts_expose_both_equations_and_the_control_test_without_row_ids() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/control_function/inputs.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("fits.td"),"use data.csv\ncfregress y w, endog(x) iv(z q)\ncfregress y w, endog(x) iv(z q) robust\ncfregress y w, endog(x) iv(z q) cluster(id)\nestat firststage\nestat endogenous\npredict yh\npredict e, residuals\nhead 1\n").unwrap();
  let run = |mode| {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "fits.td"])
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
  let json = run("--json");
  let events: Vec<Value> = json
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(events.len(), 9);
  assert!(events.iter().all(|e| e.get("error").is_none()));
  for (i, mode) in ["nonrobust", "robust", "cluster(id)"].iter().enumerate() {
    let e = &events[1 + i];
    assert_eq!(e["result_type"], "CfRegressionResult");
    let d = &e["data"];
    assert_eq!(d["covariance"], *mode);
    assert_eq!(d["reference_distribution"], "asymptotic_standard_normal");
    assert_eq!(
      d["sample"],
      serde_json::json!({"total_observations":120,"dropped_observations":0})
    );
    assert_eq!(d["covariance_parameter_names"][7], "main:cf_residual");
    assert_eq!(d["covariance_matrix"].as_array().unwrap().len(), 8);
    assert_eq!(d["first_stage_coefficients"].as_array().unwrap().len(), 4);
    assert_eq!(d["coefficients"][2]["name"], "x");
    assert!(
      (d["coefficients"][3]["standard_error"].as_f64().unwrap()
        - [0.142953060133754, 0.139246134126829, 0.121546783598783][i])
        .abs()
        < 1e-11
    );
  }
  assert_eq!(events[4]["data"]["rows"].as_array().unwrap().len(), 18);
  let test = &events[5]["data"]["rows"];
  assert_eq!(
    test[0],
    serde_json::json!(["control_function_residual", "test", "cf_residual"])
  );
  assert_eq!(test[4][2], events[3]["data"]["coefficients"][3]["p_value"]);
  assert_eq!(test[8][2], "normal");
  assert!((events[8]["data"]["rows"][0][6].as_f64().unwrap() - 3.24708259095104).abs() < 1e-11);
  let text = run("--text");
  for part in [
    "Linear control function",
    "First-stage R2",
    "Stacked system",
    "Stacked independent-row",
    "G = 24",
    "strong identification",
    "control_function_residual",
  ] {
    assert!(text.contains(part), "{part}");
  }
}
