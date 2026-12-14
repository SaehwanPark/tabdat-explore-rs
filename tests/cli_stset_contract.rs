mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const INPUT: &str = include_str!("fixtures/censored_survival/input.csv");
const EXAMPLE: &str = include_str!("../examples/mma17p2kmextra/declared.td");
fn run(script: &str, mode: &str) -> (Output, Option<String>) {
  let dir = TestDir::new();
  fs::write(dir.path().join("censored.csv"), INPUT).unwrap();
  fs::write(dir.path().join("test.td"), script).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "test.td"])
    .output()
    .unwrap();
  let csv = fs::read_to_string(dir.path().join("declared.csv")).ok();
  (out, csv)
}
fn events(out: &Output) -> Vec<Value> {
  assert!(out.status.success(), "{out:?}");
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}
#[test]
fn declared_example_matches_every_censored_control_and_score_in_input_order() {
  let (out, csv) = run(EXAMPLE, "--json");
  let log = events(&out);
  assert_eq!(log.len(), 10);
  assert_eq!(log[2]["result_type"], "StsetResult");
  let d = &log[2]["data"];
  assert_eq!(d["declaration"]["failure_variable"], "failed");
  assert_eq!(
    d["summary"]["sample"]["retained_indices"],
    serde_json::json!([0, 1, 2, 3, 4, 5])
  );
  assert_eq!(d["summary"]["subject_count"], 6);
  assert_eq!(d["summary"]["failure_count"], 2);
  assert_eq!(d["summary"]["time_at_risk"], 17.);
  assert_eq!(log[3]["result_type"], "CoxResult");
  assert!(log[3]["data"].get("all_failures").is_none());
  let (out, txt) = run(EXAMPLE, "--text");
  assert!(out.status.success(), "{out:?}");
  assert_eq!(csv, txt);
  let body = String::from_utf8_lossy(&out.stdout);
  for s in [
    "Survival intervals (0, duration]",
    "Failure failed = 1",
    "6 intervals",
    "2 failures at 2 distinct times",
    "Time at risk 17",
  ] {
    assert!(body.contains(s), "{s}\n{body}");
  }
  let reference = include_str!("fixtures/censored_survival/reference.csv")
    .lines()
    .skip(1)
    .map(|l| {
      l.split(',')
        .map(|s| s.parse::<f64>().unwrap())
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let mut count = 0;
  for (line, row) in csv.unwrap().lines().skip(1).zip(INPUT.lines().skip(1)) {
    assert!(line.starts_with(&format!("{row},")));
    let x = line
      .split(',')
      .map(|s| s.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    let r = &reference[x[1] as usize - 1];
    let expected = [
      r[4],
      r[6],
      r[7],
      r[5],
      r[8],
      r[10],
      r[11],
      r[9],
      x[2] - r[8],
    ];
    assert_eq!(x.len(), 12);
    for (a, b) in x[3..].iter().zip(expected) {
      assert!((*a - b).abs() < 1e-12, "{a} vs {b}");
      count += 1;
    }
  }
  assert_eq!(count, 54);
}
#[test]
fn table_status_is_optional_and_clearing_preserves_fitted_all_event_meaning() {
  let (out, _) = run(
    "use censored.csv\nstatus\nstset duration\nstatus\nstcox\nstset, clear\nstatus\npredict m, martingale\n",
    "--json",
  );
  let log = events(&out);
  for i in [1, 6] {
    assert!(log[i]["data"]["dataset"].get("survival_metadata").is_none());
  }
  assert_eq!(
    log[3]["data"]["dataset"]["survival_metadata"],
    log[2]["data"]["declaration"]
  );
  assert!(log[2]["data"]["declaration"]["failure_variable"].is_null());
  assert_eq!(log[4]["data"]["all_failures"], true);
  assert_eq!(log[4]["data"]["failure_count"], 6);
  assert!(log[5]["data"]["summary"].is_null());
  assert_eq!(log[7]["result_type"], "PredictionResult");
}
#[test]
fn bad_or_absent_history_stops_scripts_before_fitting_and_exporting() {
  for pre in [
    "",
    "stset duration, fail(failed) id(failed)",
    "stset duration, fail(failed)\nreplace failed = 3",
    "stset duration, id(failed)",
  ] {
    let (out, csv) = run(
      &format!("use censored.csv\n{pre}\nstcox, kp\nexport declared.csv\n"),
      "--json",
    );
    assert!(!out.status.success());
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("stset"), "{body}");
    assert!(!body.contains("CoxResult") && csv.is_none());
  }
}
#[test]
fn discovery_distinguishes_explicit_and_declared_forms() {
  for command in ["stset", "stcox", "streg"] {
    let out = tabdat_bin()
      .args(["--json", "--describe-command", command])
      .output()
      .unwrap();
    let log = events(&out);
    let d = &log[0]["data"];
    assert!(d["syntax"].as_str().unwrap().contains("stset"), "{d}");
    assert_eq!(d["arguments"][0]["required"], false);
    let options = d["options"].as_array().unwrap();
    if command == "streg" {
      for option in ["robust", "noconstant"] {
        assert!(
          options
            .iter()
            .any(|i| i["name"] == option && i["required"] == false)
        );
      }
    }
    assert!(
      options
        .iter()
        .any(|i| i["name"] == "failure" && i["required"] == false)
    );
    let out = tabdat_bin()
      .args(["--json", "--help-topic", command])
      .output()
      .unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("stset"));
  }
}
