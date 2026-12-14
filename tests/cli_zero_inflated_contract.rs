mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn zero_inflated_fits_are_discoverable_and_distinguish_zeros_from_inflation() {
  for model in ["zip", "zinb"] {
    let get = |flag| {
      let output = tabdat_bin().args(["--json", flag, model]).output().unwrap();
      assert!(output.status.success());
      serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
    };
    let schema = get("--describe-command");
    let help = get("--help-topic");
    assert_eq!(schema["arguments"][1]["required"], true);
    assert_eq!(
      schema["options"][0],
      serde_json::json!({"name":"inflate","required":true})
    );
    let text = help["text"].as_str().unwrap();
    assert!(text.contains(schema["syntax"].as_str().unwrap()));
    assert!(
      text.contains("structural") && text.contains("pmf(0)") && text.contains("both intercepts")
    );
  }
}

#[test]
fn zero_inflated_joint_reports_predictions_and_diagnostics_work_in_scripts() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/zero_inflated/inputs.csv"),
  )
  .unwrap();
  let mut script = String::from("use data.csv\n");
  for model in ["zip", "zinb"] {
    for option in ["", " robust", " cluster(unit)"] {
      script.push_str(&format!("{model} y x w, inflate(z x){option}\n"));
    }
    script.push_str(&format!("estat gof\npredict {model}_mean, n\npredict {model}_structural, pr\npredict {model}_zero, pmf(0)\n"));
  }
  script.push_str("head 1\n");
  fs::write(dir.path().join("fits.td"), script).unwrap();
  let run = |mode| {
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "fits.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
  };
  let events: Vec<Value> = run("--json")
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert_eq!(events.len(), 16);
  assert!(events.iter().all(|e| e.get("error").is_none()));
  for (base, kind, parameters, likelihood) in [
    (1, "ZipRegressionResult", 6, -576.6997155314264),
    (8, "ZinbRegressionResult", 7, -568.0599368788792),
  ] {
    for (j, mode) in ["nonrobust", "robust", "cluster(unit)"].iter().enumerate() {
      let event = &events[base + j];
      assert_eq!(event["result_type"], kind);
      let d = &event["data"];
      assert_eq!(d["covariance"], *mode);
      assert_eq!(d["reference_distribution"], "asymptotic_standard_normal");
      assert_eq!(d["parameter_count"], parameters);
      assert_eq!(
        d["sample"],
        serde_json::json!({"total_observations":480,"dropped_observations":0})
      );
      assert_eq!(d["covariance_matrix"].as_array().unwrap().len(), parameters);
      assert_eq!(d["covariance_parameter_names"][3], "inflate:intercept");
      assert_eq!(d["observed_zeros"], 291);
      assert!((d["log_likelihood"].as_f64().unwrap() - likelihood).abs() < 2e-8);
      if j == 2 {
        assert_eq!(d["cluster"]["group_count"], 60);
      }
      if parameters == 7 {
        assert_eq!(d["covariance_parameter_names"][6], "lnalpha");
      }
    }
    let gof = &events[base + 3];
    assert_eq!(gof["result_type"], "TableResult");
    assert_eq!(
      gof["data"]["headers"],
      serde_json::json!(["Metric", "Value"])
    );
    assert_eq!(gof["data"]["rows"][0][0], "log_likelihood");
    assert_eq!(
      gof["data"]["rows"][0][1],
      events[base + 2]["data"]["log_likelihood"]
    );
  }
  let row = &events[15]["data"]["rows"][0];
  for (i, expected) in [
    0.9098171142718802,
    0.7063963430739267,
    0.7196389206957129,
    0.8648654167708976,
    0.6963079097197938,
    0.7382927289436335,
  ]
  .iter()
  .enumerate()
  {
    assert!((row[5 + i].as_f64().unwrap() - expected).abs() < 2e-8);
  }
  let text = run("--text");
  for phrase in [
    "Zero-inflated Poisson (ZIP)",
    "Zero-inflated negative binomial (ZINB2)",
    "Joint cluster sandwich by unit, G = 60",
    "Independent-row joint score sandwich",
    "Model-based inverse joint observed information",
    "lnalpha",
    "Pearson chi2",
    "structural-zero log odds",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
}
