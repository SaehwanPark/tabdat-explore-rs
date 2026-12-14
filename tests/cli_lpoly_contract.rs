mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf};

const INPUT: &str = include_str!("fixtures/psid_density/input.csv");

fn run(dir: &TestDir, mode: &str) -> std::process::Output {
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma09p1np/local.td"))
    .output()
    .unwrap()
}

#[test]
fn kernel_workflow_preserves_source_order_and_both_report_modes_agree() {
  let mut copies = Vec::new();
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("psid.csv"), INPUT).unwrap();
    let output = run(&d, mode);
    assert!(output.status.success(), "{output:?}");
    if mode == "--json" {
      let events: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
      assert_eq!(events.len(), 23);
      for (i, n, degree) in [(5, 8, 1), (8, 100, 0), (9, 100, 1)] {
        assert_eq!(events[i]["result_type"], "LpolyResult");
        let v = &events[i]["data"];
        assert_eq!(v["degree"], degree);
        assert_eq!(v["evaluation_rows"], n);
        assert_eq!(v["observation_count"], 8);
        assert_eq!(v["kernel"], "epan2");
        assert_eq!(v["covariance"], "local_hc1");
        assert_eq!(v["bias_correction"], false);
        assert_eq!(v["estimation_state"], "unchanged");
      }
      assert!(events[9]["data"]["singular_windows"].as_u64().unwrap() > 0);
      assert!(events[9]["data"]["empty_windows"].as_u64().unwrap() > 0);
    } else {
      assert!(String::from_utf8_lossy(&output.stdout).contains("Smoothing bias is uncorrected"));
    }
    let files = [
      "local_observed.csv",
      "local_grid.csv",
      "local_compare.svg",
      "local_limits.svg",
      "local_slope.svg",
      "local_n.svg",
    ]
    .map(|name| fs::read_to_string(d.path().join(name)).unwrap());
    let ids = files[0]
      .lines()
      .skip(1)
      .map(|line| line.split(',').next().unwrap())
      .collect::<Vec<_>>();
    assert_eq!(ids, ["1", "2", "3", "4", "5", "6", "13", "14"]);
    assert_eq!(files[1].lines().count(), 101);
    for (svg, n) in files[2..].iter().zip([2, 3, 1, 1]) {
      assert_eq!(svg.matches("class=\"line-series\"").count(), n);
    }
    copies.push(files);
  }
  assert_eq!(copies[0], copies[1]);
}

#[test]
fn discovery_lists_local_support_and_uncertainty_assumptions() {
  let out = tabdat_bin()
    .args(["--json", "--help-topic", "lpoly"])
    .output()
    .unwrap();
  assert!(out.status.success());
  let v: Value = serde_json::from_slice(&out.stdout).unwrap();
  for phrase in [
    "kernel(epan2)",
    "smoothing bias",
    "pointwise HC1",
    "neighbors",
    "slopese",
  ] {
    assert!(
      v["data"]["text"].as_str().unwrap().contains(phrase),
      "{phrase}"
    );
  }
  let out = tabdat_bin()
    .args(["--json", "--describe-command", "lpoly"])
    .output()
    .unwrap();
  assert!(out.status.success());
  let v: Value = serde_json::from_slice(&out.stdout).unwrap();
  let options = v["data"]["options"].as_array().unwrap();
  assert_eq!(options.len(), 9);
  for (i, name) in ["bwidth", "kernel", "generate"].iter().enumerate() {
    assert_eq!(options[i]["name"], *name);
    assert_eq!(options[i]["required"], true);
  }
}

#[test]
fn preexisting_export_survives_and_stops_the_grid_workflow() {
  let d = TestDir::new();
  fs::write(d.path().join("psid.csv"), INPUT).unwrap();
  let saved = d.path().join("local_observed.csv");
  fs::write(&saved, "untouched").unwrap();
  let out = run(&d, "--json");
  assert!(!out.status.success());
  assert_eq!(fs::read_to_string(saved).unwrap(), "untouched");
  assert!(!d.path().join("local_grid.csv").exists());
  assert!(!d.path().join("local_compare.svg").exists());
}
