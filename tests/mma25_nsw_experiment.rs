mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

fn data(t: usize, n: usize) -> String {
  let mut d = "treat,age,edu,black,hisp,married,nodegree,re74,re75,re78,u74,u75\n".to_string();
  for i in 0..n {
    let y = 100 + 3 * t + (1 + t) * (i % 5);
    d.push_str(&format!("{t},28,11,0,0,1,1,0,41,{y},0,1\n"));
  }
  d
}

fn trial(controls: &str, treated: &str) -> TestDir {
  let d = TestDir::new();
  fs::write(d.path().join("nswre74_control.csv"), controls).unwrap();
  fs::write(d.path().join("nswre74_treated.csv"), treated).unwrap();
  // The public DTA inputs are verified out of tree. Only swap file extensions
  // for these synthetic fixtures, retaining all table names and transformations.
  let program = include_str!("../examples/mma25p3extra/experiment.td").replace(".dta", ".csv");
  fs::write(d.path().join("trial.td"), program).unwrap();
  d
}

fn run(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", "trial.td"])
    .output()
    .unwrap()
}

#[test]
fn trial_checks_group_means_covariance_and_source_positions() {
  let d = trial(&data(0, 260), &data(1, 185));
  let out = run(&d, "--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let rows: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  let result = |name: &str| {
    rows
      .iter()
      .filter(|r| r["result_type"] == name)
      .map(|r| &r["data"])
      .collect::<Vec<_>>()
  };
  let stats = result("SummarizeResult");
  assert_eq!(stats.len(), 3);
  for (b, n) in stats.iter().zip([445, 260, 185]) {
    assert_eq!(b["rows"][9]["count"], n);
  }
  let models = &result("EstimateTableResult")[0]["models"];
  let classic = (260. * 2. + 185. * 8.) / 443. * (1. / 260. + 1. / 185.);
  let hc1 = 445. / 443. * (2. / 260. + 8. / 185.);
  for (j, v) in [classic, hc1].into_iter().enumerate() {
    let m = &models[j];
    assert_eq!(
      m["sample"]["retained_indices"],
      json!((0..445).collect::<Vec<_>>())
    );
    assert_eq!(m["inference_degrees_of_freedom"], 443);
    assert!((m["coefficients"][1]["value"].as_f64().unwrap() - 5.).abs() < 1e-10);
    assert!((m["covariance_matrix"][1][1].as_f64().unwrap() - v).abs() < 1e-10);
  }
  let path = d.path().join("trial_predictions.csv");
  let csv = fs::read_to_string(&path).unwrap();
  assert_eq!(csv.lines().count(), 446);
  for (i, line) in csv.lines().skip(1).enumerate() {
    let v: Vec<f64> = line.split(',').map(|v| v.parse().unwrap()).collect();
    let t = usize::from(i >= 260);
    assert_eq!(v[0], (i + 1 - 260 * t) as f64);
    assert_eq!(v[1], t as f64);
    assert!((v[13] - (102. + 5. * t as f64)).abs() < 1e-10);
  }
  assert!(!run(&d, "--text").status.success());
  assert_eq!(fs::read_to_string(path).unwrap(), csv);
}

#[test]
fn trial_rejects_reversed_arms_bad_indicators_and_missing_income_before_fitting() {
  for (a, b) in [
    (data(0, 259), data(1, 185)),
    (data(1, 260), data(0, 185)),
    (data(0, 260).replacen(",0,1\n", ",1,1\n", 1), data(1, 185)),
    (data(0, 260), data(1, 185).replacen(",103,", ",,", 1)),
  ] {
    let d = trial(&a, &b);
    let out = run(&d, "--json");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success());
    assert!(!stdout.contains("RegressionResult"));
    let stop: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(stop["error"]["line"], 7);
    assert_eq!(stop["error"]["message"], "sql failed");
    assert!(!d.path().join("trial_predictions.csv").exists());
  }
}
