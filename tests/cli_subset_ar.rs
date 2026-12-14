mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn subset_ar_reports_the_reference_and_disconnected_sets_in_scripts() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/robust_ar_data.csv"),
  )
  .unwrap();
  let script = "use data.csv
ivregress 2sls y w, endog(x1 x2) iv(z1 z2 z3)
estat ar, subset(x1) null(1.7)
estat ar, ci subset(x1)
ivregress 2sls y, endog(x1 x2) iv(z1 z2 z3) noconstant
estat ar, ci subset(x1)
estat ar, subset(x2) ci
";
  fs::write(dir.path().join("analysis.td"), script).unwrap();
  let run = |mode| {
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "analysis.td"])
      .output()
      .unwrap()
  };
  let output = run("--json");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let values: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|x| serde_json::from_str(x).unwrap())
    .collect();
  let get = |i: usize| &values[i]["data"];
  assert_eq!(values.len(), 7);
  assert_eq!(values[2]["result_type"], "SubsetAndersonRubinResult");
  for i in [2, 3, 5, 6] {
    let d = get(i);
    assert_eq!(d["test"], "anderson_rubin_subset");
    assert_eq!(
      d["reference_distribution"],
      "asymptotic_chi_square_upper_bound"
    );
    assert_eq!(d["weak_iv_robust"], true);
    assert_eq!(d["degrees_of_freedom"], 2);
    assert_eq!(d["observation_count"], 70);
    assert_eq!(d["auxiliary_residual_df"], if i < 4 { 65 } else { 67 });
    if i != 2 {
      assert_eq!(values[i]["result_type"], "SubsetAndersonRubinConfidenceSet");
    }
  }
  assert_eq!(get(2)["tested_endogenous"], serde_json::json!(["x1"]));
  assert_eq!(get(2)["nuisance_endogenous"], serde_json::json!(["x2"]));
  assert!((get(2)["statistic"].as_f64().unwrap() - 2.391699570605479).abs() < 1e-9);
  assert_eq!(get(3)["shape"], "bounded");
  assert_eq!(get(5)["shape"], "all_real");
  assert_eq!(get(6)["shape"], "disjoint");
  assert!(get(6)["intervals"][0]["lower"].is_null());
  assert!(get(6)["intervals"][1]["upper"].is_null());
  let output = run("--text");
  assert!(output.status.success());
  let report = String::from_utf8(output.stdout).unwrap();
  for piece in [
    "Subset Anderson-Rubin test",
    "H0 x1 = 1.7",
    "asymptotic upper bound",
    "(-inf, +inf)",
    " union ",
    "joint conditional homoskedasticity",
  ] {
    assert!(report.contains(piece), "{piece}");
  }
  fs::write(
    dir.path().join("analysis.td"),
    format!("{script}estat ar, subset(z1) ci\nexport blocked.csv\n"),
  )
  .unwrap();
  let out = run("--json");
  assert!(!out.status.success());
  assert!(String::from_utf8_lossy(&out.stdout).contains("retained endogenous variables"));
  assert!(!dir.path().join("blocked.csv").exists());
}

#[test]
fn discovery_distinguishes_subset_inversion_and_projection() {
  let out = tabdat_bin()
    .args(["--json", "--describe-command", "estat"])
    .output()
    .unwrap();
  assert!(out.status.success());
  let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
  let syntax = doc["data"]["syntax"].as_str().unwrap();
  for s in [
    "ci [coefficient(name)]",
    "subset(names) null(values)",
    "subset(name) ci",
  ] {
    assert!(syntax.contains(s), "{syntax}");
  }
  for name in ["coefficient", "subset"] {
    assert!(
      doc["data"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["name"] == name)
    );
  }
}
