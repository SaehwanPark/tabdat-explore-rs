mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn discover_tuning_syntax_and_full_refit_semantics() {
  for name in ["cvlasso", "cvridge", "cvelasticnet"] {
    let get = |flag| {
      let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
      assert!(out.status.success());
      serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
    };
    let schema = get("--describe-command");
    assert_eq!(schema["arguments"][2]["required"], true);
    let help = get("--help-topic");
    let content = help["text"].as_str().unwrap();
    for term in [
      schema["syntax"].as_str().unwrap(),
      "PCG64",
      "artifacts/",
      "fold MSEs",
      "full-sample refit",
      "residuals",
    ] {
      assert!(content.contains(term), "{name}: {term}");
    }
  }
}

#[test]
fn json_terminal_and_numbered_reports_identify_the_same_winner() {
  let d = TestDir::new();
  fs::write(
    d.path().join("train.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"),
  )
  .unwrap();
  fs::write(d.path().join("tune.td"),"use train.csv\ncvlasso linear y x z w\npredict l\ncvridge linear y x z w, cv(5)\npredict r, residuals\ncvelasticnet linear y x z w, l1_ratio(0 0.5 1)\npredict e\ncvelasticnet linear y x z w, noconstant l1_ratio(0.9 0 0.2)\ncvelasticnet linear y x z w, l1_ratio(0.25)\nhead 1\n").unwrap();
  let run = |flag| {
    let out = tabdat_bin()
      .current_dir(d.path())
      .args([flag, "-f", "tune.td"])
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
  let raw = run("--json");
  let events = raw
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(events.len(), 10);
  for (i, name, index, count, suffix) in [
    (1, "Cvlasso", 0, 8, ""),
    (3, "Cvridge", 3, 8, ""),
    (5, "Cvelasticnet", 2, 24, ""),
    (7, "Cvelasticnet", 8, 24, "-2"),
  ] {
    let e = &events[i];
    let model = name.to_lowercase();
    assert_eq!(e["result_type"], format!("{name}RegressionResult"));
    let f = &e["data"];
    assert_eq!(f["estimator"], model);
    assert_eq!(f["observation_count"], 16);
    assert_eq!(
      f["sample"],
      json!({"total_observations":16,"dropped_observations":0})
    );
    assert_eq!(f["seed"], 42);
    assert_eq!(f["cv"], 5);
    assert_eq!(f["fold_sizes"], json!([4, 3, 3, 3, 3]));
    assert_eq!(f["grid"].as_array().unwrap().len(), count);
    assert_eq!(f["selected_index"], index);
    let winner = &f["grid"][index];
    assert_eq!(f["mean_mse"], winner["mean_mse"]);
    assert_eq!(f["selected_alpha"], winner["alpha"]);
    assert_eq!(f["selected_l1_ratio"], winner["l1_ratio"]);
    assert_eq!(f["include_intercept"], i != 7);
    let path = format!("artifacts/tuning_report_{model}-y-x-z-w{suffix}.txt");
    assert_eq!(f["report_path"], path);
    let report = fs::read_to_string(d.path().join(&path)).unwrap();
    assert!(report.contains(&format!("Tuning Report for {model}")));
    assert_eq!(report.matches("(Selected)").count(), 1);
    let selected = report
      .lines()
      .find(|line| line.ends_with("(Selected)"))
      .unwrap();
    let cells = selected.split('\t').collect::<Vec<_>>();
    assert_eq!(cells.len(), 9);
    assert!((cells[2].parse::<f64>().unwrap() - f["mean_mse"].as_f64().unwrap()).abs() < 1e-14);
    for j in 0..5 {
      assert!(
        (cells[3 + j].parse::<f64>().unwrap() - winner["fold_mse"][j].as_f64().unwrap()).abs()
          < 1e-14
      );
    }
  }
  assert_eq!(events[8]["data"]["selected_l1_ratio"], 0.25);
  let text = run("--text");
  for term in [
    "Selected alpha = 0.0001",
    "Selected alpha = 0.1",
    "Mean validation MSE",
    "Full-sample refit",
    "l1_ratio = 0.25",
    "tuning_report_cvelasticnet-y-x-z-w-6.txt",
  ] {
    assert!(text.contains(term), "{term} in {text}");
  }
  assert_eq!(
    fs::read_dir(d.path().join("artifacts")).unwrap().count(),
    10
  );
}
