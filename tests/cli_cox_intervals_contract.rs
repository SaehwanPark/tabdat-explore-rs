mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const INPUT: &str =
  include_str!("../crates/tabdat-stats/tests/fixtures/cox_intervals/observations.csv");
const SCRIPT: &str = "use observations.csv
stcox stop x z, failure(event) enter(start) cluster(id) kp
predict h, cumhaz
predict s, survival
predict k, kpsurvival
predict err, martingale
export scores.csv
";

fn run(script: &str, mode: &str) -> (Output, Option<String>) {
  let dir = TestDir::new();
  fs::write(dir.path().join("observations.csv"), INPUT).unwrap();
  fs::write(dir.path().join("test.td"), script).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "test.td"])
    .output()
    .unwrap();
  let csv = fs::read_to_string(dir.path().join("scores.csv")).ok();
  (out, csv)
}
fn events(output: &Output) -> Vec<Value> {
  assert!(output.status.success(), "{output:?}");
  String::from_utf8_lossy(&output.stdout)
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}

#[test]
fn counting_process_contract_includes_grouped_reference_and_conditional_prediction() {
  let (out, csv) = run(SCRIPT, "--json");
  let log = events(&out);
  assert_eq!(log.len(), 7);
  assert_eq!(log[1]["result_type"], "CoxResult");
  let d = &log[1]["data"];
  assert_eq!(d["observation_count"], 72);
  assert_eq!(d["failure_count"], 30);
  assert_eq!(d["cluster_count"], 36);
  assert_eq!(d["cluster_variable"], "id");
  assert_eq!(d["entry_variable"], "start");
  assert_eq!(d["robust"], true);
  assert_eq!(
    d["covariance"],
    "clustered_full_efficient_martingale_score_sandwich"
  );
  assert_eq!(d["covariance_correction"], 36. / 35.);
  assert_eq!(
    d["prediction_time_convention"],
    "conditional_on_entry_increments_in_open_left_closed_right_interval"
  );
  assert_eq!(d["baseline_uncertainty"], "unavailable");
  assert_eq!(d["baseline"][0]["risk_count"], 6);
  assert!(d["kp_baseline"][0]["log_hazard_increment"].is_number());
  assert!(d["likelihood_ratio_p_value"].is_null());
  assert_eq!(
    d["omnibus_wald_reference_distribution"],
    "asymptotic_chi_square"
  );
  assert_eq!(log[5]["result_type"], "PredictionResult");
  assert_eq!(log[6]["result_type"], "ExportResult");
  let (out, txt) = run(SCRIPT, "--text");
  assert!(out.status.success(), "{out:?}");
  assert_eq!(csv, txt);
  assert_eq!(csv.unwrap().lines().count(), 73);
  let body = String::from_utf8_lossy(&out.stdout);
  for phrase in [
    "risk intervals (start, stop]",
    "36 clusters",
    "G/(G-1)",
    "martingale is the current event",
    "robust LR reference withheld",
  ] {
    assert!(body.contains(phrase), "{phrase}");
  }
  assert!(!body.contains("independent spells"));
}

#[test]
fn fail_before_export_on_invalid_entry_and_single_cluster() {
  for cmd in ["replace start = stop", "replace id = 1"] {
    let (out, csv) = run(
      &SCRIPT.replace("stcox stop", &format!("{cmd}\nstcox stop")),
      "--json",
    );
    assert!(!out.status.success());
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("stcox:"), "{body}");
    assert!(!body.contains("CoxResult") && !body.contains("PredictionResult"));
    assert!(csv.is_none());
  }
}

#[test]
fn legacy_entry_zero_json_is_stable_and_martingale_uses_the_current_event() {
  let script = "use observations.csv\nstcox stop x z, failure(event) kp\npredict m, martingale\npredict h, cumhaz\nexport scores.csv\n";
  let (out, csv) = run(script, "--json");
  let log = events(&out);
  let d = &log[1]["data"];
  for name in ["entry_variable", "cluster_variable", "cluster_count"] {
    assert!(d.get(name).is_none());
  }
  assert!(d["kp_baseline"][0].get("log_hazard_increment").is_none());
  assert_eq!(
    d["support"],
    "entry_zero_single_spell_joint_finite_then_positive_time_exact_binary_event_or_error"
  );
  assert_eq!(
    d["covariance"],
    "inverse_partial_likelihood_observed_information"
  );
  let csv = csv.unwrap();
  assert_eq!(csv.lines().count(), 73);
  for line in csv.lines().skip(1) {
    let fields = line
      .split(',')
      .map(|s| s.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    assert!((fields[6] + fields[7] - fields[2]).abs() < 1e-12);
  }
  for option in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", option, "stcox"])
      .output()
      .unwrap();
    let e = events(&out);
    let text = e[0]["data"].to_string();
    assert!(text.contains("enter(start)") && text.contains("cluster(group)"));
  }
}
