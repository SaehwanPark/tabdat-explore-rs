mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn clustered_linear_comparisons_keep_only_available_intercept_inference() {
  let d = TestDir::new();
  fs::write(
    d.path().join("panel.csv"),
    include_str!("fixtures/mma24_household_mixed_report/interior/input.csv"),
  )
  .unwrap();
  let mut script = String::from("use panel.csv\n");
  for (method, name) in [
    ("fe", "classical"),
    ("fe cluster(commune)", "within"),
    ("re robust", "gls"),
    ("mle cluster(commune)", "ml"),
  ] {
    script.push_str(&format!("xtreg lnexp12m lnhhexp age sex hhsize farm educ, {method} id(commune) time(source_row)\nestimates store {name}\n"));
  }
  script.push_str("keep source_row\nestimates table classical within gls ml\n");
  fs::write(d.path().join("compare.td"), script).unwrap();
  let run = |mode: &str| {
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "compare.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
  };
  let json = run("--json");
  let records = json
    .lines()
    .map(|l| serde_json::from_str::<Value>(l).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(records.len(), 11);
  assert_eq!(records[10]["result_type"], "EstimateTableResult");
  let models = records[10]["data"]["models"].as_array().unwrap();
  assert_eq!(models.len(), 4);
  assert!(models[0]["panel"].get("linear_cluster").is_none());
  assert_eq!(models[0]["inference_degrees_of_freedom"], 157);
  assert_eq!(models[1]["inference_degrees_of_freedom"], 15);
  assert_eq!(models[1]["df_residual"], 157);
  assert_eq!(models[1]["include_intercept"], false);
  assert_eq!(models[1]["coefficients"].as_array().unwrap().len(), 6);
  assert_eq!(
    models[1]["panel"]["linear_cluster"]["normalized_fe_intercept"],
    records[3]["data"]["common_intercept"]
  );
  for (i, saved) in models.iter().enumerate().skip(1) {
    let fit = &records[2 * i + 1]["data"];
    assert_eq!(saved["cluster_count"], 16);
    assert_eq!(saved["cluster_variable"], "commune");
    assert_eq!(saved["covariance_matrix"], fit["covariance_matrix"]);
    assert_eq!(
      saved["covariance_parameter_names"],
      fit["covariance_parameter_names"]
    );
    assert_eq!(
      saved["panel"]["linear_cluster"]["finite_sample_multiplier"],
      fit["cluster"]["finite_sample_multiplier"]
    );
    if i > 1 {
      assert_eq!(saved["include_intercept"], true);
      assert_eq!(
        saved["reference_distribution"],
        "asymptotic_standard_normal"
      );
      assert!(
        saved["panel"]["linear_cluster"]
          .get("normalized_fe_intercept")
          .is_none()
      );
    }
  }
  let text = run("--text");
  assert!(text.contains("withholds the variance-component LR test"));
  assert!(!text.contains("Use the fitted variance-component test"));
  assert!(!text.contains("Gaussian identity-link GEE unit-sandwich"));
  for part in [
    "Linear cluster multiplier",
    "FE common intercept (no SE)",
    "Student t(G-1)",
    "unit_cluster_quasi_gls_cr1",
    "unit_cluster_joint_ml_scores_observed_bread",
  ] {
    assert!(text.contains(part), "{part}");
  }
}
