mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn full_dml_script_exposes_uncertainty_and_held_out_errors() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("sample.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/dml/input.csv"),
  )
  .unwrap();
  let cmd = "dml linear y x1 x2 x3, treat(d) folds(5) alpha(0.04) seed(19751)";
  fs::write(
    dir.path().join("dml.td"),
    format!("use sample.csv\n{cmd}\n{cmd} robust\nestat dml\n"),
  )
  .unwrap();
  for mode in ["--text", "--json"] {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "dml.td"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let body = String::from_utf8(out.stdout).unwrap();
    if mode == "--text" {
      for text in [
        "Partial-linear DML",
        "5 folds, seed 19751",
        "HC1, Student t df = 136",
        "ATE\t1.562949",
        "4 outside [0,1]",
        "Outcome RMSE",
        "conditional exogeneity",
      ] {
        assert!(body.contains(text), "{text}");
      }
      continue;
    }
    let events = body
      .lines()
      .map(|l| serde_json::from_str::<Value>(l).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(events.len(), 4);
    for (i, se) in [(1, 0.40125906524286126), (2, 0.376243949779805)] {
      assert_eq!(events[i]["result_type"], "DmlRegressionResult");
      let data = &events[i]["data"];
      assert_eq!(
        data["covariance"],
        if i == 1 { "nonrobust" } else { "robust" }
      );
      assert_eq!(data["controls"], json!(["x1", "x2", "x3"]));
      assert_eq!(data["estimator"], "partial_linear_dml");
      assert_eq!(
        data["sample"],
        json!({"total_observations":137,"dropped_observations":0})
      );
      assert_eq!(data["seed"], 19751);
      assert_eq!(data["diagnostics"].as_array().unwrap().len(), 5);
      assert_eq!(data["diagnostics"][0]["validation_count"], 28);
      assert_eq!(data["df_residual"], 136);
      assert_eq!(data["outside"], 4);
      assert_eq!(data["clipped_max"], 1.);
      assert_eq!(data["coefficients"][0]["name"], "ATE");
      assert!(
        (data["coefficients"][0]["value"].as_f64().unwrap() - 1.5629494980034169).abs() < 1e-8
      );
      assert!((data["coefficients"][0]["standard_error"].as_f64().unwrap() - se).abs() < 1e-8);
      for private in ["assignment", "outcome_fit", "treatment_fit"] {
        assert!(data.get(private).is_none());
      }
    }
    assert!((events[1]["data"]["lci"].as_f64().unwrap() - 0.7694353093404317).abs() < 1e-8);
    assert_eq!(
      events[3]["data"]["rows"][5],
      json!(["Complete Observations", "137"])
    );
    assert_eq!(
      events[3]["data"]["rows"][16],
      json!(["Treatment Fits Outside [0,1]", "4"])
    );
  }
}

#[test]
fn dml_help_and_descriptors_list_available_controls_and_split_options() {
  let read = |flag, name| {
    let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
    assert!(out.status.success());
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = read("--describe-command", "dml");
  assert_eq!(
    schema["arguments"][2],
    json!({"name":"controls","required":true})
  );
  assert_eq!(
    schema["options"],
    json!([
      {"name":"treat","required":true},{"name":"folds","required":false},
      {"name":"alpha","required":false},{"name":"robust","required":false},
      {"name":"seed","required":false},{"name":"noconstant","required":false}
    ])
  );
  assert!(
    read("--describe-command", "estat")["syntax"]
      .as_str()
      .unwrap()
      .contains("estat dml")
  );
  let help = read("--help-topic", "dml");
  for text in [
    "seed 0",
    "held-out",
    "raw predictions",
    "constant additive effect",
  ] {
    assert!(help["text"].as_str().unwrap().contains(text), "{text}");
  }
}
