mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn syntax_exposes_single_endogenous_restriction_and_distinct_probabilities() {
  let get = |flag| {
    let out = tabdat_bin()
      .args(["--json", flag, "ivprobit"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = get("--describe-command");
  let help = get("--help-topic");
  for text in [
    schema["syntax"].as_str().unwrap(),
    "prcond",
    "firststage",
    "atanh(rho)",
    "G/(G-1)",
    "continuous",
  ] {
    assert!(help["text"].as_str().unwrap().contains(text), "{text}");
  }
  for (i, key) in ["endog", "iv", "robust", "cluster", "noconstant"]
    .iter()
    .enumerate()
  {
    assert_eq!(schema["options"][i]["name"], *key);
    assert_eq!(schema["options"][i]["required"], i < 2);
  }
}

#[test]
fn joint_and_conditional_reports_are_explicit_and_reproducible() {
  let d = TestDir::new();
  fs::write(
    d.path().join("design.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/iv_probit/design.csv"),
  )
  .unwrap();
  fs::write(d.path().join("fit.td"),
    "use design.csv\nivprobit y w, endog(x) iv(z)\nestat firststage\nestat endogenous\npredict fixed, pr interval\nivprobit y w, endog(x) iv(z) robust\nivprobit y w, endog(x) iv(z) cluster(g)\npredict given, prcond interval level(90)\npredict first_mean, firststage\nhead 1\n").unwrap();
  let run = |mode| {
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
  };
  let events = run("--json");
  assert_eq!(events, run("--json"));
  let rows = events
    .lines()
    .map(|l| serde_json::from_str::<Value>(l).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(rows.len(), 10);
  for (i, cov, multiplier) in [
    (1, "inverse_joint_observed_information", 1.),
    (5, "robust_sandwich_n_over_n_minus_1", 144. / 143.),
    (6, "cluster_sandwich_g_over_g_minus_1", 17. / 16.),
  ] {
    assert_eq!(rows[i]["result_type"], "IvProbitResult");
    let f = &rows[i]["data"];
    assert_eq!(f["estimator"], "ivprobit");
    assert_eq!(f["method"], "exactly_identified_joint_gaussian_ml");
    assert_eq!(f["covariance"], cov);
    assert_eq!(f["weak_instrument_robust"], false);
    assert_eq!(f["brier_probability"], "conditional");
    assert_eq!(
      f["sample"],
      json!({"total_observations":144,"dropped_observations":0})
    );
    assert_eq!(
      f["covariance_parameter_names"],
      json!([
        "intercept",
        "w",
        "x",
        "first:intercept",
        "first:w",
        "first:z",
        "lnsigma",
        "athrho"
      ])
    );
    assert_eq!(f["covariance_matrix"].as_array().unwrap().len(), 8);
    assert_eq!(f["conditional_covariance"].as_array().unwrap().len(), 4);
    assert_eq!(f["exogeneity_test"]["parameter"], "athrho");
    assert_eq!(f["excluded_instrument_test"]["parameter"], "first:z");
    assert_eq!(f["test_distribution"], "asymptotic_chi_square");
    assert!((f["covariance_multiplier"].as_f64().unwrap() - multiplier).abs() < 1e-13);
    assert!((f["rho"].as_f64().unwrap() + 0.197429184244273).abs() < 1e-10);
    assert!((f["log_likelihood"].as_f64().unwrap() + 309.26738879205).abs() < 1e-9);
  }
  assert_eq!(
    rows[2]["data"]["rows"][3][2],
    rows[1]["data"]["excluded_instrument_test"]["statistic"]
  );
  assert_eq!(
    rows[3]["data"]["rows"][3][2],
    rows[1]["data"]["exogeneity_test"]["statistic"]
  );
  assert_eq!(
    rows[6]["data"]["cluster"],
    json!({"variable":"g","group_count":17})
  );
  let text = run("--text");
  for needle in [
    "IV probit",
    "Joint log likelihood",
    "Structural equation",
    "First stage",
    "rho =",
    "Excluded instrument Wald",
    "Exogeneity Wald",
    "G/(G-1)",
    "prcond",
    "given_lower",
  ] {
    assert!(text.contains(needle), "{needle}: {text}");
  }
}

#[test]
fn unsupported_fit_and_failed_projections_stop_the_script() {
  let d = TestDir::new();
  fs::write(
    d.path().join("design.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/iv_probit/design.csv"),
  )
  .unwrap();
  for line in [
    "ivprobit x w, endog(y) iv(z)",
    "ivprobit y w, endog(x) iv(z g)",
    "ivprobit y w, endog(x) iv(z)\ndrop z\npredict p, prcond interval",
  ] {
    fs::write(
      d.path().join("bad.td"),
      format!("use design.csv\n{line}\nexport unexpected.csv\n"),
    )
    .unwrap();
    let out = tabdat_bin()
      .current_dir(d.path())
      .args(["--json", "-f", "bad.td"])
      .output()
      .unwrap();
    assert!(!out.status.success());
    assert!(!d.path().join("unexpected.csv").exists());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
      serde_json::from_str::<Value>(stdout.lines().last().unwrap()).unwrap()["error"].is_object()
    );
  }
}
