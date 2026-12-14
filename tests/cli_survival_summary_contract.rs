mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const ART: &str = include_str!("../examples/mma17p2kmextra/summary.td");
const EMP: &str = include_str!("../examples/mma17p4duration/summary.td");
fn run(script: &str, mode: &str) -> Output {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("censored.csv"),
    include_str!("fixtures/censored_survival/input.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("test.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "test.td"])
    .output()
    .unwrap()
}
fn events(out: &Output) -> Vec<Value> {
  assert!(out.status.success(), "{out:?}");
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}
#[test]
fn observed_exit_median_and_unreached_survival_median_are_distinct() {
  let log = events(&run(ART, "--json"));
  assert_eq!(log.len(), 5);
  assert_eq!(log[3]["result_type"], "StsumResult");
  let total = &log[3]["data"]["total"];
  assert_eq!(total["time_at_risk"], 17.);
  assert_eq!(total["subjects"], 6);
  assert_eq!(total["failures"], 2);
  assert_eq!(total["p25"], 3.);
  assert!(total.get("p50").unwrap().is_null() && total.get("p75").unwrap().is_null());
  assert!((total["incidence_rate"].as_f64().unwrap() - 2. / 17.).abs() < 1e-15);
  assert_eq!(log[4]["result_type"], "StdescribeResult");
  let d = &log[4]["data"]["per_subject"];
  assert_eq!(d["final_exit"]["median"], 2.5);
  assert_eq!(d["records"]["mean"], 1.);
  assert_eq!(d["subjects_with_gaps"], 0);
  assert!(d.get("gap_time_if_gap").unwrap().is_null());
  let out = run(ART, "--text");
  let body = String::from_utf8_lossy(&out.stdout);
  for s in [
    "Kaplan-Meier quartiles",
    "Time at risk",
    "Rate",
    "NA",
    "6 subjects",
    "Per subject",
    "Final exit",
    "2.5",
    "Gap time if gap",
  ] {
    assert!(body.contains(s), "{body}");
  }
}
#[test]
fn real_script_uses_fixed_groups_and_pooled_denominators() {
  let log = events(&run(EMP, "--json"));
  let d = &log[4]["data"];
  assert_eq!(d["by"], "ui");
  assert_eq!(d["total"]["subjects"], 400);
  let groups = d["groups"].as_array().unwrap();
  assert_eq!(groups.len(), 2);
  for field in ["time_at_risk", "subjects", "failures", "intervals"] {
    assert_eq!(
      groups[0][field].as_f64().unwrap() + groups[1][field].as_f64().unwrap(),
      d["total"][field].as_f64().unwrap()
    );
  }
  let out = run(&EMP.replace("by(ui)", "by(unknown)"), "--json");
  assert!(!out.status.success());
  assert!(String::from_utf8_lossy(&out.stdout).contains("stsum:"));
}
#[test]
fn short_and_long_descriptions_have_read_only_discovery_entries() {
  for name in ["stdes", "stdescribe", "stsum"] {
    let out = tabdat_bin()
      .args(["--json", "--describe-command", name])
      .output()
      .unwrap();
    let log = events(&out);
    assert_eq!(log[0]["data"]["name"], name);
    assert_eq!(log[0]["data"]["help_topic"], name);
    let out = tabdat_bin()
      .args(["--json", "--help-topic", name])
      .output()
      .unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("stset"));
  }
}
