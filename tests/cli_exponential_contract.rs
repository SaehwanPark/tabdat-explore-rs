mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{
  fs,
  process::{Command, Output},
};

const INPUT: &str = include_str!("fixtures/duration_exponential/input.csv");
const SCRIPT: &str = include_str!("../examples/mma17p4duration/native_exponential.td");
const OLD: &str = include_str!("../examples/mma17p4duration/exponential.td");
fn run(dir: &TestDir, mode: &str, script: &str) -> Output {
  fs::write(dir.path().join("duration.csv"), INPUT).unwrap();
  fs::write(dir.path().join("run.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "run.td"])
    .output()
    .unwrap()
}
fn events(out: &Output) -> Vec<Value> {
  assert!(
    out.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&out.stderr),
    String::from_utf8_lossy(&out.stdout)
      .chars()
      .rev()
      .take(260)
      .collect::<String>()
  );
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect()
}
#[test]
fn full_design_reports_duration_likelihood_and_all_current_points_in_both_modes() {
  let dir = TestDir::new();
  let out = run(&dir, "--json", SCRIPT);
  let log = events(&out);
  let fit = &log
    .iter()
    .find(|r| r["result_type"] == "ExponentialResult")
    .unwrap()["data"];
  assert_eq!(fit["observation_count"], 400);
  assert_eq!(fit["failure_count"], 120);
  assert_eq!(fit["censored_count"], 280);
  assert_eq!(fit["likelihood_ratio_df"], 40);
  assert!(fit["likelihood_ratio_p_value"].is_null());
  assert_eq!(fit["coefficients"].as_array().unwrap().len(), 41);
  assert!(fit.get("fitted_survival").is_none());
  assert!(fit.get("offset_variable").is_none());
  assert!(fit.get("pearson_chi_square").is_none());
  fs::write(dir.path().join("duration.json"), out.stdout).unwrap();
  let old = run(&dir, "--json", OLD);
  events(&old);
  fs::write(dir.path().join("native.json"), old.stdout).unwrap();
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
  let audit = Command::new("python3")
    .arg("-B")
    .arg(root.join("examples/mma17p4duration/check_native_exponential.py"))
    .arg(root.join("tests/fixtures/duration_exponential/reference"))
    .current_dir(dir.path())
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  let path = dir.path().join("exponential_points.csv");
  let points = fs::read_to_string(&path).unwrap();
  let text = TestDir::new();
  let t = run(&text, "--text", SCRIPT);
  assert!(t.status.success(), "{t:?}");
  let body = String::from_utf8_lossy(&t.stdout);
  for key in [
    "Exponential proportional hazards",
    "Density log likelihood",
    "Stata-normalized",
    "Independent-spell",
    "PH coefficient",
    "Slope Wald chi2(40)",
    "robust LR reference withheld",
  ] {
    assert!(body.contains(key), "{key}");
  }
  let coeff = body
    .lines()
    .find(|line| line.starts_with("intercept "))
    .unwrap();
  assert!(
    coeff.chars().count() <= 80 && coeff.split_whitespace().count() == 7,
    "{coeff}"
  );
  assert_eq!(
    points,
    fs::read_to_string(text.path().join("exponential_points.csv")).unwrap()
  );
  let collision = run(&dir, "--json", SCRIPT);
  assert!(!collision.status.success());
  assert_eq!(points, fs::read_to_string(path).unwrap());
}
#[test]
fn cluster_roles_rate_only_discovery_and_support_failure() {
  let dir = TestDir::new();
  let out = run(
    &dir,
    "--json",
    "use duration.csv\nstset spell, fail(censor1=1)\nstreg, dist(exponential)\nstreg reprate, dist(exponential) cluster(ui)\n",
  );
  let log = events(&out);
  let a = &log[2]["data"];
  assert_eq!(a["likelihood_ratio_df"], 0);
  assert!(a["omnibus_wald"]["statistic"].is_null());
  let b = &log[3]["data"];
  assert_eq!(b["covariance"], "clustered_score_sandwich");
  assert_eq!(b["cluster"]["group_count"], 2);
  assert_eq!(b["cluster"]["variable"], "ui");
  assert_eq!(b["covariance_correction"], 2.);
  assert!(b["likelihood_ratio_p_value"].is_null());
  let out = run(
    &dir,
    "--json",
    "use duration.csv\nreplace spell = 0 if source_row == 1\nstreg spell reprate, failure(censor1) dist(exponential)\nexport later.csv\n",
  );
  assert!(!out.status.success());
  assert!(!dir.path().join("later.csv").exists());
  for flag in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", flag, "streg"])
      .output()
      .unwrap();
    assert!(out.status.success());
    let body = String::from_utf8_lossy(&out.stdout);
    for term in ["dist(exponential)", "nohr", "cluster", "noconstant"] {
      assert!(body.contains(term), "{term} {body}");
    }
  }
}
