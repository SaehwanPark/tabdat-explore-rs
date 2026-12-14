mod common;
#[path = "common/duration.rs"]
mod duration;
use common::{TestDir, tabdat_bin};
use duration::{DESIGN, data};
use serde_json::Value;
use std::{fs, process::Output};

const MODELS: &str = include_str!("../examples/mma19p1comprisks/exponential_risks.td");
fn run(dir: &TestDir, source: &str) -> Output {
  fs::write(dir.path().join("input.csv"), source).unwrap();
  let prep = dir.path().join("mma18p1heterogeneity");
  let lab = dir.path().join("mma19p1comprisks");
  fs::create_dir(&prep).unwrap();
  fs::create_dir(&lab).unwrap();
  fs::write(
    prep.join("duration_source.td"),
    DESIGN.replace("ema1996.dta", "input.csv"),
  )
  .unwrap();
  fs::write(lab.join("analysis.td"), MODELS).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "mma19p1comprisks/analysis.td"])
    .output()
    .unwrap()
}

#[test]
fn all_six_fits_retain_each_spell_and_recombine_causes_in_source_order() {
  let dir = TestDir::new();
  let out = run(&dir, &data());
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stdout)
      .lines()
      .last()
      .unwrap_or_default()
  );
  let rows: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(rows.len(), 42);
  // R duration_fit() on input.csv with rr_ui = reprate*ui and dr_ui = disrate*ui.
  // Same 1e-8 absolute allowance as the independent likelihood audit.
  let reference = [
    (-458.98034739104, 0.52138129831),
    (-409.74992310076, 1.29886095842),
    (-167.90844260387, 4.99559034759),
    (-158.08184971022, 6.25689061615),
    (-225.47186198449, 1.01148299076),
    (-221.32515442348, 2.53973375913),
  ];
  for (j, ix) in [7, 12, 18, 23, 29, 34].into_iter().enumerate() {
    let row = &rows[ix];
    assert_eq!(row["result_type"], "ExponentialResult");
    let f = &row["data"];
    assert_eq!(f["failure_variable"], format!("censor{}", j / 2 + 1));
    assert_eq!(f["failure_count"], [120, 37, 61][j / 2]);
    assert_eq!(f["observation_count"], 400);
    assert_eq!(f["robust"], true);
    assert_eq!(f["sample"]["dropped_observations"], 0);
    assert_eq!(f["inverse_gaussian_frailty"].is_object(), j % 2 == 1);
    assert_eq!(f["covariance_matrix"].as_array().unwrap().len(), 41 + j % 2);
    assert!((f["normalized_log_likelihood"].as_f64().unwrap() - reference[j].0).abs() < 1e-8);
    assert!((f["covariance_matrix"][1][1].as_f64().unwrap() - reference[j].1).abs() < 1e-8);
  }
  let csv = fs::read_to_string(dir.path().join("exponential_risks.csv")).unwrap();
  assert_eq!(csv.lines().count(), 401);
  for (j, line) in csv.lines().skip(1).enumerate() {
    let v: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
    assert_eq!(v.len(), 75);
    assert_eq!(v[0], (j + 1) as f64);
    for i in 0..2 {
      let offset = 47 + i * 4;
      let mut total = 0.;
      let mut cumulative = 0.;
      for cause in 0..3 {
        total += v[offset + cause * 8 + 1];
        cumulative += v[offset + cause * 8 + 2];
      }
      assert!((total - v[73 + i]).abs() < 1e-12);
      assert!(((-cumulative).exp() - v[71 + i]).abs() < 1e-12);
    }
  }
}

#[test]
fn missing_exit_cause_is_rejected_before_the_first_regression() {
  for cause in [2, 3] {
    let dir = TestDir::new();
    let mut input = String::new();
    for (i, line) in data().lines().enumerate() {
      let mut fields = line.split(',').collect::<Vec<_>>();
      if i > 0 {
        fields[cause] = "0";
      }
      input.push_str(&fields.join(","));
      input.push('\n');
    }
    let out = run(&dir, &input);
    assert!(!out.status.success());
    let log = String::from_utf8(out.stdout).unwrap();
    assert_eq!(log.lines().count(), 6);
    assert!(!log.contains("ExponentialResult"));
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(last["error"]["message"], "sql failed");
    assert!(!dir.path().join("exponential_risks.csv").exists());
  }
}
