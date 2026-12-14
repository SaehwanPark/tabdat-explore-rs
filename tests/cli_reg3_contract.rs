mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

const INPUT: &str = include_str!("../crates/tabdat-stats/tests/fixtures/reg3/sample.csv");
const SCRIPT: &str = "use observations.csv
reg3 (y w a t) (w y b) (h c a), endog(t) exog(z)
lincom y__w - w__y
test y__w w__y h__c
predict p, xb interval equation(w)
export output.csv
";

fn run(script: &str, mode: &str) -> (Output, Option<String>) {
  let dir = TestDir::new();
  fs::write(dir.path().join("observations.csv"), INPUT).unwrap();
  fs::write(dir.path().join("system.td"), script).unwrap();
  let output = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "system.td"])
    .output()
    .unwrap();
  let csv = fs::read_to_string(dir.path().join("output.csv")).ok();
  (output, csv)
}

#[test]
fn structural_systems_report_roles_stages_joint_covariance_and_predictions() {
  for iterate in [false, true] {
    let script = if iterate {
      SCRIPT.replace("exog(z)", "exog(z) ireg3")
    } else {
      SCRIPT.into()
    };
    let (out, csv) = run(&script, "--json");
    assert!(out.status.success(), "{out:?}");
    let events = String::from_utf8_lossy(&out.stdout)
      .lines()
      .map(|s| serde_json::from_str::<Value>(s).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(events.len(), 6);
    assert_eq!(events[1]["result_type"], "Reg3Result");
    let d = &events[1]["data"];
    assert_eq!(d["observation_count"], 56);
    assert_eq!(d["covariance_divisor"], 56);
    assert_eq!(d["ci_distribution"], "standard_normal");
    assert_eq!(d["ci_level"], 95.);
    assert_eq!(d["weak_iv_robust"], false);
    assert_eq!(d["instruments"], json!(["a", "b", "c", "z"]));
    assert_eq!(d["endogenous"], json!(["y", "w", "h", "t"]));
    assert_eq!(
      d["sample"]["retained_indices"],
      json!(
        (0..60)
          .filter(|i| ![2, 7, 16, 22].contains(i))
          .collect::<Vec<_>>()
      )
    );
    assert_eq!(d["parameter_names"][1], "y__w");
    assert_eq!(d["parameter_names"][5], "w__y");
    assert_eq!(d["two_stage_coefficients"].as_array().unwrap().len(), 10);
    let first = &d["first_stage"][0]["diagnostics"][0];
    assert_eq!(first["endogenous"], "w");
    assert_eq!(first["excluded_instruments"], json!(["b", "c", "z"]));
    assert_eq!(first["denominator_df"], 51);
    assert_eq!(d["first_stage"][2]["diagnostics"], json!([]));
    assert!(d.get("independence_chi2").is_none());
    if iterate {
      assert_eq!(d["estimator"], "iterated_three_stage_least_squares");
      assert_eq!(d["residual_source"], "iterated_structural");
      assert_ne!(d["residual_covariance"], d["initial_residual_covariance"]);
      let it = &d["iteration"];
      assert!(it["iterations"].as_u64().unwrap() > 0);
      assert!(it.get("log_likelihood").is_none());
      for field in ["max_relative_step", "max_covariance_change"] {
        assert!((0.0..=1e-12).contains(&it[field].as_f64().unwrap()));
      }
    } else {
      assert_eq!(d["estimator"], "three_stage_least_squares");
      assert_eq!(d["residual_source"], "two_stage_structural");
      assert_eq!(d["residual_covariance"], d["initial_residual_covariance"]);
      assert!(d.get("iteration").is_none());
    }
    let v = &d["covariance_matrix"];
    let variance =
      v[1][1].as_f64().unwrap() + v[5][5].as_f64().unwrap() - 2. * v[1][5].as_f64().unwrap();
    assert!(
      (events[2]["data"]["standard_error"]
        .as_f64()
        .unwrap()
        .powi(2)
        - variance)
        .abs()
        < 1e-12
    );
    assert_eq!(events[3]["data"]["df"], 3);
    assert_eq!(events[3]["data"]["is_chi2"], true);
    assert_eq!(events[4]["result_type"], "PredictionResult");
    let (out, text_csv) = run(&script, "--text");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(csv, text_csv);
    assert_eq!(csv.unwrap().lines().count(), 61);
    let text = String::from_utf8_lossy(&out.stdout);
    for phrase in [
      "(3SLS)",
      "56 common observations",
      "Endogenous   y w h t",
      "System instruments (plus intercept)   a b c z",
      "Excluded   b c z",
      "Partial R-squared",
      "Shea",
      "F(3, 51)",
      "weak instruments",
      "Equation w",
      "Equation h",
    ] {
      assert!(text.contains(phrase), "{phrase}: {text}");
    }
    assert_eq!(text.contains("covariance updates"), iterate);
  }
}

#[test]
fn singular_instruments_stop_before_scoring_or_export() {
  let (out, csv) = run(
    &SCRIPT
      .replace("reg3 (", "generate alias = z * 2\nreg3 (")
      .replace("exog(z)", "exog(z alias)"),
    "--json",
  );
  assert!(!out.status.success());
  let stdout = String::from_utf8_lossy(&out.stdout);
  assert!(stdout.contains("reg3:"), "{stdout}");
  assert!(!stdout.contains("Reg3Result"));
  assert!(!stdout.contains("PredictionResult"));
  assert!(csv.is_none());
}

#[test]
fn discovery_covers_roles_iteration_and_equation_selection() {
  for (option, field, terms) in [
    (
      "--help-topic",
      "text",
      &[
        "equation(w)",
        "weak instruments",
        "outcome__variable",
        "ireg3",
      ][..],
    ),
    (
      "--describe-command",
      "syntax",
      &["reg3", "endog", "exog", "ireg3"][..],
    ),
  ] {
    let out = tabdat_bin()
      .args(["--json", option, "reg3"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    for term in terms {
      assert!(
        result["data"][field].as_str().unwrap().contains(term),
        "{term}"
      );
    }
  }
}
