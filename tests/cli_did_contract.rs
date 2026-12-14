mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn twfe_cli_and_estat_report_controls_changes_and_cluster_inference() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/did/input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("did.td"),"use data.csv\npanel id time\ndid y x w, treat(treat) post(post) cluster(id)\nestat did\ntest did_interaction = 0\nlincom did_interaction\npredict xb\nexport out.csv\n").unwrap();
  let mut previous = None;
  for flag in ["--json", "--text"] {
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([flag, "-f", "did.td"])
      .output()
      .unwrap();
    assert!(output.status.success(), "{output:?}");
    let body = String::from_utf8(output.stdout).unwrap();
    if flag == "--json" {
      let events = body
        .lines()
        .map(|v| serde_json::from_str::<Value>(v).unwrap())
        .collect::<Vec<_>>();
      assert_eq!(events.len(), 8);
      assert_eq!(events[2]["result_type"], "DidRegressionResult");
      let fit = &events[2]["data"];
      assert_eq!(fit["estimator"], "did_twfe");
      assert_eq!(fit["covariance"], "cluster(id)");
      assert_eq!(
        fit["covariance_parameter_names"],
        json!(["x", "w", "did_interaction"])
      );
      assert_eq!(
        fit["sample"],
        json!({"total_observations":169,"dropped_observations":0})
      );
      assert_eq!(fit["df_residual"], 117);
      assert_eq!(fit["inference_degrees_of_freedom"], 45);
      assert!(
        (fit["coefficients"][2]["value"].as_f64().unwrap() - 2.150607307514829).abs() < 1e-10
      );
      assert!((fit["raw_diff_in_diff"].as_f64().unwrap() - 1.938277833603658).abs() < 1e-10);
      let table = &events[3]["data"];
      assert_eq!(table["headers"], json!(["Test", "Metric", "Value"]));
      assert_eq!(table["rows"][15][1], "raw_diff_in_diff");
      assert_eq!(table["rows"][15][2], fit["raw_diff_in_diff"]);
      assert_eq!(events[4]["data"]["df_residual"], 45);
      assert_eq!(events[5]["data"]["df_residual"], 45);
      assert_eq!(
        events[5]["data"]["estimate"],
        fit["coefficients"][2]["value"]
      );
    } else {
      assert!(body.contains("Estimator: did_twfe"));
      assert!(body.contains("Covariance: cluster(id)"));
      assert!(body.contains("Residual df = 117, Student t df = 45"));
      assert!(body.contains("raw_diff_in_diff"));
      assert!(body.contains("parallel untreated trends"));
    }
    let path = dir.path().join("out.csv");
    let csv = fs::read_to_string(&path).unwrap();
    assert_eq!(csv.lines().count(), 170);
    let reference = include_str!("../crates/tabdat-stats/tests/fixtures/did/did_predictions.csv");
    for (r, s) in reference.lines().skip(1).zip(csv.lines().skip(1)) {
      let last = |row: &str| row.rsplit(',').next().unwrap().parse::<f64>().unwrap();
      assert!((last(r) - last(s)).abs() < 1e-10);
    }
    if let Some(p) = previous {
      assert_eq!(p, csv);
    }
    previous = Some(csv);
    fs::remove_file(path).unwrap();
  }
}

#[test]
fn did_descriptor_names_required_indicators_and_cluster() {
  let read = |flag, name| {
    let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
    assert!(out.status.success());
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = read("--describe-command", "did");
  assert_eq!(
    schema["options"],
    json!([
      {"name":"treat","required":true},{"name":"post","required":true},
      {"name":"robust","required":false},{"name":"cluster","required":false}
    ])
  );
  let help = read("--help-topic", "did");
  assert!(
    help["text"]
      .as_str()
      .unwrap()
      .contains(schema["syntax"].as_str().unwrap())
  );
  for (topic, word) in [
    ("test", "did_interaction"),
    ("lincom", "did_interaction"),
    ("estat", "estat did"),
    ("predict", "After `did`"),
    ("panel", "`did`"),
  ] {
    assert!(
      read("--help-topic", topic)["text"]
        .as_str()
        .unwrap()
        .contains(word),
      "{topic}"
    );
  }
  assert!(
    read("--describe-command", "estat")["syntax"]
      .as_str()
      .unwrap()
      .contains("estat did")
  );
}
