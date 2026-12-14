mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path, process::Output};

const SCRIPT: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/examples/mma26p1melogit/power.td"
);
const SOURCE: &str = include_str!("../examples/mma26p1melogit/power_design.csv");

fn run(path: &Path, design: &str) -> Output {
  let file = path.join("power_design.csv");
  let input = format!("seed,observations,replications\n{design}\n");
  fs::write(&file, &input).unwrap();
  let output = tabdat_bin()
    .current_dir(path)
    .args(["--json", "-f", SCRIPT])
    .output()
    .unwrap();
  assert_eq!(fs::read_to_string(&file).unwrap(), input);
  output
}

fn data(path: &Path, name: &str) -> Vec<Vec<String>> {
  fs::read_to_string(path.join(format!("power_{name}.csv")))
    .unwrap()
    .lines()
    .skip(1)
    .map(|r| r.split(',').map(str::to_owned).collect())
    .collect()
}

fn close(actual: &str, expected: f64) {
  // Constants below come from a separate QR replay. Allow summation and log origin shifts.
  assert!(
    (actual.parse::<f64>().unwrap() - expected).abs() < 2e-11,
    "{actual} vs {expected}"
  );
}

#[test]
fn table_and_prose_report_measured_and_paired_slopes_on_the_same_shocks() {
  assert_eq!(SOURCE, "seed,observations,replications\n10101,1000,100\n");
  let dir = TestDir::new();
  let path = dir.path();
  let output = run(path, "2025,96,6");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let events: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  let model = &events
    .iter()
    .find(|v| v["result_type"] == "RegressionResult")
    .unwrap()["data"];
  assert_eq!(model["observation_count"], 96);
  assert_eq!(model["df_residual"], 94);
  assert_eq!(model["sample"]["dropped_observations"], 0);
  assert_eq!(model["coefficients"][1]["name"], "ln_x");
  assert_eq!(data(path, "example").len(), 96);
  let draws = data(path, "shocks");
  assert_eq!(draws.len(), 576);
  let mut state = 2025_u64;
  for (idx, r) in draws.iter().enumerate() {
    assert_eq!(r[1], (idx / 96 + 1).to_string());
    assert_eq!(r[2], (idx % 96 + 1).to_string());
    for j in 0..4 {
      state = state * 16807 % 2_147_483_647;
      if j == 0 {
        assert_eq!(r[3].parse::<f64>().unwrap(), state as f64 / 2_147_483_647.0);
      }
    }
  }
  let fits = data(path, "fits");
  assert_eq!(fits.len(), 324);
  assert_eq!(data(path, "summary").len(), 54);
  for f in &fits {
    assert_eq!(f[6], "96");
    if f[2] == "baseline" {
      assert_eq!(f[8], f[9]);
      close(&f[10], 0.);
    }
    if f[1] == "1" && f[4] == "0.25" && f[5] == "0.25" {
      close(&f[8], model["coefficients"][1]["value"].as_f64().unwrap());
    }
  }
  let heading = data(path, "heading");
  let text = data(path, "text");
  assert_eq!(heading.len(), 6);
  assert_eq!(text.len(), 10);
  close(&heading[3][0], 0.25);
  close(&heading[3][2], 0.217);
  close(&heading[3][3], 0.36132543896340147);
  close(&heading[3][5], 0.01807363097709883);
  close(&heading[3][6], 0.3483810133014928);
  close(&heading[3][7], -0.08094808067048169);
  close(&heading[3][8], 0.012588291570930462);
  close(&text[3][0], 1.);
  assert_eq!(text[3][2], text[3][3]);
  for field in &text[3][5..] {
    close(field, 0.);
  }
  for name in ["power_heading.svg", "power_text.svg"] {
    let plot = fs::read_to_string(path.join(name)).unwrap();
    assert_eq!(plot.matches("class=\"line-series\"").count(), 3);
  }
}

#[test]
fn tiny_signal_has_an_independent_high_precision_paired_mcse() {
  let dir = TestDir::new();
  assert!(run(dir.path(), "1,10,2").status.success());
  let summary = data(dir.path(), "summary");
  let r = summary.last().unwrap();
  assert_eq!(r[2], "varying");
  close(&r[3], 5000.);
  close(&r[4], 0.25);
  // 75-digit inverse CDFs, powers and centered cross-products on the exact
  // rational uniform stream. SD(log x*) is only about 4e-5 in this cell.
  assert!((r[12].parse::<f64>().unwrap() - 9.759577049272392).abs() < 2e-10);
}

#[test]
fn malformed_and_nonpositive_samples_fail_before_any_export() {
  // The last seed puts the third state at 1. Its left-tail shock takes
  // the first measured predictor below zero at the largest text ratio.
  for design in [
    "0,10,2",
    "1,9,2",
    "1,1001,2",
    "1,10,1",
    "1,10,101",
    "1,10.5,2",
    "1,10,2\n1,10,2",
    "1207672015,10,2",
  ] {
    let dir = TestDir::new();
    let output = run(dir.path(), design);
    assert!(!output.status.success(), "{design}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
  }
  let dir = TestDir::new();
  let path = dir.path();
  fs::write(path.join("power_heading.svg"), "owner").unwrap();
  assert!(!run(path, "1,10,2").status.success());
  assert_eq!(
    fs::read_to_string(path.join("power_heading.svg")).unwrap(),
    "owner"
  );
  assert!(path.join("power_summary.csv").is_file());
  assert!(!path.join("power_text.csv").exists());
  assert!(!path.join("power_example.csv").exists());
}
