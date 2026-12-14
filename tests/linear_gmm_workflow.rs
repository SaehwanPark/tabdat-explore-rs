mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

fn close(value: &Value, want: f64) {
  assert!(
    (value.as_f64().unwrap() - want).abs() < 1e-10,
    "{value} vs {want}"
  );
}

#[test]
fn two_step_gmm_inference_agrees_with_the_independent_qr_reference() {
  let reference = include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/included.csv");
  for ((option, method), line) in [
    ("robust", "uncentered_row_hc0"),
    ("cluster(id)", "uncentered_cluster_cr0"),
  ]
  .into_iter()
  .zip(reference.lines())
  {
    let expected: Vec<f64> = line.split(',').map(|v| v.parse().unwrap()).collect();
    let script = format!(
      "use data.csv
generate w = z2 * z2
ivregress gmm y w, endog(x) iv(z1 z2) {option}
estat overid
lincom intercept + 0.25*x - 0.1
test (intercept + 0.25*x=0.1) (w=0)
predict mu, xb interval level(90)
predict se, stdp
predict err, residuals
export fit.csv
"
    );
    let run = |mode| {
      let dir = TestDir::new();
      fs::write(
        dir.path().join("data.csv"),
        include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv"),
      )
      .unwrap();
      fs::write(dir.path().join("run.td"), &script).unwrap();
      let out = tabdat_bin()
        .current_dir(dir.path())
        .args([mode, "-f", "run.td"])
        .output()
        .unwrap();
      assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
      );
      (
        String::from_utf8(out.stdout).unwrap(),
        fs::read_to_string(dir.path().join("fit.csv")).unwrap(),
      )
    };
    let (json, csv) = run("--json");
    let (text, text_csv) = run("--text");
    assert_eq!(csv, text_csv);
    assert_eq!(csv.lines().count(), 49);
    assert!(text.contains("Hansen J chi2(1)"));
    assert!(!text.contains("Author-updated"));
    let parsed: Vec<Value> = json
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    let get = |typ: &str| &parsed.iter().find(|v| v["result_type"] == typ).unwrap()["data"];
    let fit = get("LinearGmmResult");
    assert_eq!(fit["observation_count"], 48);
    assert_eq!(fit["moment_covariance"], method);
    assert_eq!(fit["covariance_correction"], 1.0);
    assert_eq!(
      fit["covariance_parameter_names"],
      serde_json::json!(["intercept", "w", "x"])
    );
    assert_eq!(
      fit["instrument_names"],
      serde_json::json!(["intercept", "w", "z1", "z2"])
    );
    assert_eq!(fit["endogenous"], serde_json::json!(["x"]));
    assert!(fit.get("author_updated_j").is_none());
    for i in 0..3 {
      close(&fit["coefficients"][i]["value"], expected[i]);
      for j in 0..3 {
        close(
          &fit["fixed_weight_sandwich_covariance"][i][j],
          expected[3 + 3 * i + j],
        );
      }
    }
    let j = get("HansenJResult");
    assert_eq!(j["statistic"], fit["fixed_weight_j"]);
    assert_eq!(j["degrees_of_freedom"], 1);
    assert_eq!(
      j["cluster_count"].as_u64(),
      (option != "robust").then_some(16)
    );
    close(&j["statistic"], expected[12]);
    close(&j["p_value"], expected[13]);
    let contrast = get("LincomResult");
    assert!(contrast["df_residual"].is_null());
    close(&contrast["estimate"], expected[14]);
    close(&contrast["standard_error"], expected[15]);
    let test = get("TestResult");
    assert_eq!(test["is_chi2"], true);
    assert_eq!(test["df"], 2);
    close(&test["statistic"], expected[16]);
  }
}

#[test]
fn named_table_discloses_pilot_and_gmm_inference_without_assigning_tests_to_exact_fits() {
  let script = "use data.csv
generate w = z2 * z2
ivregress 2sls y w, endog(x) iv(z1 z2) robust
estimates store pilot
ivregress gmm y w, endog(x) iv(z1 z2) robust
estimates store demand
ivregress gmm y, endog(x) iv(z1 z2) noconstant cluster(id)
estimates store book
ivregress gmm y, endog(x) iv(z1) robust
estimates store exactiv
estimates table pilot demand book exactiv
";
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("run.td"), script).unwrap();
  let run = |mode| {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "run.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{} {}",
      String::from_utf8_lossy(&out.stdout),
      String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
  };
  let rows: Vec<Value> = run("--json")
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let table = rows.last().unwrap();
  assert_eq!(table["result_type"], "EstimateTableResult");
  let models = table["data"]["models"].as_array().unwrap();
  assert_eq!(models.len(), 4);
  let original: Vec<_> = rows
    .iter()
    .filter(|v| {
      matches!(
        v["result_type"].as_str(),
        Some("LinearGmmResult" | "ClusterGmmResult")
      )
    })
    .collect();
  assert_eq!(original.len(), 3);
  for (i, fit) in original.iter().enumerate() {
    let f = &fit["data"];
    let m = &models[i + 1];
    let spec = &m["linear_specification"];
    assert_eq!(spec["kind"], "two_step_gmm");
    assert_eq!(spec["endogenous"], serde_json::json!(["x"]));
    assert_eq!(m["sample"], f["sample"]);
    assert_eq!(
      m["covariance_matrix"],
      f["fixed_weight_sandwich_covariance"]
    );
    assert_eq!(m["reference_distribution"], "asymptotic_standard_normal");
    assert!(m["inference_degrees_of_freedom"].is_null());
    if i == 2 {
      assert!(spec["hansen_j"].is_null());
    } else {
      assert_eq!(spec["hansen_j"]["statistic"], f["fixed_weight_j"]);
      assert_eq!(spec["hansen_j"]["p_value"], f["fixed_weight_j_p_value"]);
    }
  }
  assert_eq!(models[0]["reference_distribution"], "student_t");
  let text = run("--text");
  assert!(text.contains("Hansen J\tNA\t0.514179\t0.645610\tNA"));
  assert!(text.contains("Hansen J df\tNA\t1\t1\tNA"));
  assert!(text.contains("fixed_weight_sandwich_hc0\tfixed_weight_sandwich_cr0"));
  assert!(text.contains("exogenous(w) endog(x) iv(z1 z2)"));
}
