mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn conditional_logit_reports_samples_and_current_predictions_without_unit_labels() {
  let dir = TestDir::new();
  fs::write(dir.path().join("sample.csv"),"who,t,y,x\nprivateA,1,0,0\nprivateB,1,0,0\nprivateC,1,1,0\nprivateA,2,1,1\nprivateB,2,1,1\nprivateC,2,0,1\nprivateD,1,0,0\nprivateD,2,0,1\nprivateE,1,,1\n").unwrap();
  fs::write(dir.path().join("fit.td"),"use sample.csv\npanel who t\nxtlogit y x, fe\nxtlogit y x, fe robust\npredict index\npredict conditional, pr\npredict error, residuals\nexport results.csv\n").unwrap();
  let mut csv = None;
  for flag in ["--json", "--text"] {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([flag, "-f", "fit.td"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let data = String::from_utf8(out.stdout).unwrap();
    assert!(!data.contains("privateA"));
    if flag == "--json" {
      let events = data
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .collect::<Vec<_>>();
      assert_eq!(events.len(), 8);
      for (event, robust) in events[2..4].iter().zip([false, true]) {
        assert_eq!(event["result_type"], "XtLogitRegressionResult");
        let fit = &event["data"];
        assert_eq!(fit["robust"], robust);
        assert_eq!(fit["group_count"], 3);
        assert_eq!(fit["observation_count"], 6);
        assert_eq!(fit["complete_observations"], 8);
        assert_eq!(
          fit["sample"],
          json!({"total_observations":9,"dropped_observations":3})
        );
        assert_eq!(fit["covariance_parameter_names"], json!(["x"]));
        assert_eq!(fit["covariance_multiplier"], if robust { 1.5 } else { 1. });
        let value = fit["coefficients"][0]["value"].as_f64().unwrap();
        assert!((value - 2_f64.ln()).abs() < 1e-10);
        assert!(
          (fit["covariance_matrix"][0][0].as_f64().unwrap() - if robust { 2.25 } else { 1.5 })
            .abs()
            < 1e-10
        );
      }
    } else {
      assert!(data.contains("complete = 8, informative N = 6"));
      assert!(data.contains("informative G = 3, all-zero = 1"));
      assert!(data.contains("Unit score sandwich, G/(G-1)"));
    }
    let file = dir.path().join("results.csv");
    let rows = fs::read_to_string(&file).unwrap();
    assert_eq!(rows.lines().count(), 10);
    let first = rows.lines().nth(1).unwrap().split(',').collect::<Vec<_>>();
    assert!((first[5].parse::<f64>().unwrap() - 1. / 3.).abs() < 1e-10);
    if let Some(previous) = &csv {
      assert_eq!(previous, &rows);
    }
    csv = Some(rows);
    fs::remove_file(file).unwrap();
  }
}

#[test]
fn missing_declaration_stops_batch_before_export() {
  let dir = TestDir::new();
  fs::write(dir.path().join("sample.csv"), "y,x\n1,0\n0,1\n").unwrap();
  fs::write(
    dir.path().join("fit.td"),
    "use sample.csv\nxtlogit y x, fe\nexport unwritten.csv\n",
  )
  .unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "fit.td"])
    .output()
    .unwrap();
  assert!(!out.status.success());
  assert!(!dir.path().join("unwritten.csv").exists());
  let data = String::from_utf8(out.stdout).unwrap();
  let event: Value = serde_json::from_str(data.lines().last().unwrap()).unwrap();
  assert!(
    event["error"].to_string().contains("panel id time"),
    "{event}"
  );
}
