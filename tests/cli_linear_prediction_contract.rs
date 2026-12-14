mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf};

const INPUT: &str = include_str!("fixtures/psid_density/input.csv");

fn run(dir: &TestDir, mode: &str) -> std::process::Output {
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma09p1np/linear.td"))
    .output()
    .unwrap()
}

#[test]
fn schooling_workflow_preserves_source_order_and_both_report_modes_agree() {
  let mut copies = Vec::new();
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("psid.csv"), INPUT.replace(",98,9", ",98,2")).unwrap();
    let output = run(&d, mode);
    assert!(output.status.success(), "{output:?}");
    if mode == "--json" {
      let events: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
      assert_eq!(events.len(), 38);
      for (i, cov) in [
        (7, "nonrobust"),
        (10, "robust"),
        (13, "cluster(intnum)"),
        (16, "robust"),
      ] {
        assert_eq!(events[i]["data"]["observation_count"], 8);
        assert_eq!(events[i]["data"]["covariance"], cov);
      }
      assert_eq!(events[17]["data"]["df_residual"], 4);
      assert_eq!(
        events
          .iter()
          .filter(|e| e["result_type"] == "PredictionResult")
          .count(),
        10
      );
      assert_eq!(events[37]["data"]["candidate_rows"], 7);
    }
    let files = [
      "wages_linear.csv",
      "wages_schooling.csv",
      "wages_mean.svg",
      "wages_se.svg",
    ]
    .map(|name| fs::read_to_string(d.path().join(name)).unwrap());
    let mut lines = files[0].lines();
    let columns = lines.next().unwrap().split(',').collect::<Vec<_>>();
    let records = lines.collect::<Vec<_>>();
    assert_eq!(records.len(), 8);
    for (line, id) in records.iter().zip([1, 2, 3, 4, 5, 6, 13, 14]) {
      let cells = line.split(',').collect::<Vec<_>>();
      let at = |key: &str| {
        cells[columns.iter().position(|s| *s == key).unwrap()]
          .parse::<f64>()
          .unwrap()
      };
      assert_eq!(at("source_row"), f64::from(id));
      assert_eq!(at("partner"), f64::from(at("married") == 1.));
      for name in ["classic", "robust", "cluster", "partner0", "partner1"] {
        assert!(
          at(&format!("{name}_lower")) <= at(name) && at(name) <= at(&format!("{name}_upper"))
        );
        assert!(at(&format!("{name}_se")) >= 0.);
      }
    }
    assert_eq!(files[1].lines().count(), 8);
    for svg in &files[2..] {
      assert_eq!(svg.matches("class=\"line-series\"").count(), 3);
    }
    copies.push(files);
  }
  assert_eq!(copies[0], copies[1]);
}

#[test]
fn schooling_workflow_rejects_unknown_marital_codes_before_writing() {
  let d = TestDir::new();
  fs::write(d.path().join("psid.csv"), INPUT).unwrap();
  let out = run(&d, "--json");
  assert!(!out.status.success());
  assert!(!d.path().join("wages_linear.csv").exists());
  assert!(!d.path().join("wages_mean.svg").exists());
}

#[test]
fn discover_fixed_design_inference_and_two_stage_limits() {
  for name in ["predict", "regress", "ivregress"] {
    let out = tabdat_bin()
      .args(["--json", "--help-topic", name])
      .output()
      .unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    for phrase in ["stdp", "xb interval", "pointwise"] {
      assert!(
        v["data"]["text"]
          .as_str()
          .unwrap()
          .to_lowercase()
          .contains(phrase),
        "{name}: {phrase}"
      );
    }
  }
}
