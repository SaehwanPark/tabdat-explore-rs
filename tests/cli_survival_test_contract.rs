mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};
const SAMPLE: &str = include_str!("../crates/tabdat-stats/tests/fixtures/survival_rank/input.csv");
const WORKERS: &str = include_str!("fixtures/duration_exponential/input.csv");
const SCRIPT: &str = include_str!("../examples/mma17p4duration/tests.td");
fn run(script: &str, mode: &str) -> Output {
  let dir = TestDir::new();
  fs::write(dir.path().join("rank.csv"), SAMPLE).unwrap();
  fs::write(dir.path().join("duration.csv"), WORKERS).unwrap();
  fs::write(dir.path().join("run.td"), script).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "run.td"])
    .output()
    .unwrap();
  assert!(!dir.path().join("after.csv").exists());
  out
}
fn events(out: &Output) -> Vec<Value> {
  assert!(out.status.success(), "{out:?}");
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect()
}
fn close(v: &Value, x: f64) {
  assert!(
    (v.as_f64().unwrap() - x).abs() <= 1e-12 * (1. + x.abs()),
    "{v} vs {x}"
  );
}

#[test]
fn three_groups_report_every_enumerated_contrast_and_covariance() {
  let script = "use rank.csv\nstset time, enter(entry) failure(failed)\nsts test group, strata(block)\nsts test group, strata(block) wilcoxon\nsts test group, tware strata(block)\nsts test group, peto strata(block)\n";
  let log = events(&run(script, "--json"));
  assert_eq!(log.len(), 6);
  let reference = include_str!("../crates/tabdat-stats/tests/fixtures/survival_rank/reference.csv")
    .lines()
    .skip(1)
    .collect::<Vec<_>>();
  for (i, event) in log[2..].iter().enumerate() {
    assert_eq!(event["result_type"], "StsTestResult");
    let d = &event["data"];
    assert_eq!(d["by"], "group");
    assert_eq!(d["strata"], "block");
    assert_eq!(d["stratum_keys"], serde_json::json!(["I", "II", "III"]));
    assert_eq!(d["summary"]["subject_count"], 20);
    let s = &d["statistics"];
    assert_eq!(s["df"], 2);
    for j in 0..3 {
      let v = reference[3 * i + j].split(',').collect::<Vec<_>>();
      assert_eq!(s["method"], v[0]);
      assert_eq!(d["groups"][j]["label"], v[1]);
      let value = |k: usize| v[k].parse::<f64>().unwrap();
      close(&s["observed"][j], value(2));
      close(&s["expected"][j], value(3));
      close(&s["score"][j], value(4));
      for k in 0..3 {
        close(&s["covariance"][j][k], value(5 + k));
      }
      close(&s["chi_square"], value(8));
      close(&s["p_value"], value(10));
    }
  }
  let out = run(script, "--text");
  assert!(out.status.success(), "{out:?}");
  let body = String::from_utf8_lossy(&out.stdout);
  for phrase in [
    "Log-rank",
    "Wilcoxon-Breslow-Gehan",
    "Tarone-Ware",
    "Peto-Peto-Prentice",
    "Strata block",
    "Observed",
    "Expected",
    "Score",
    "chi2(2) = 0.070563",
    "Pr > chi2 = 0.965334",
  ] {
    assert!(body.contains(phrase), "{phrase}\n{body}");
  }
}
#[test]
fn worker_example_is_executable_and_a_failed_test_stops_the_file() {
  let log = events(&run(SCRIPT, "--json"));
  assert_eq!(log.len(), 11);
  for (i, e) in log[3..].iter().enumerate() {
    assert_eq!(e["data"]["summary"]["subject_count"], 400);
    let stats = &e["data"]["statistics"];
    assert_eq!(stats["df"], 1);
    assert_eq!(stats["strata_count"], if i < 4 { 1 } else { 2 });
    let p = stats["p_value"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&p));
  }
  let out = run(
    "use rank.csv\nstset time, enter(entry) fail(failed)\nsts test group, strata(unknown)\nexport after.csv\n",
    "--json",
  );
  assert!(!out.status.success());
  assert!(String::from_utf8_lossy(&out.stdout).contains("unknown"));
}
#[test]
fn discovery_lists_the_comparison_options() {
  for flag in ["--describe-command", "--help-topic"] {
    let out = tabdat_bin().args(["--json", flag, "sts"]).output().unwrap();
    assert!(out.status.success());
    let body = String::from_utf8_lossy(&out.stdout);
    for term in [
      "sts test group",
      "logrank",
      "strata",
      "peto",
      "tware",
      "wilcoxon",
    ] {
      assert!(body.contains(term), "{body}");
    }
  }
}
