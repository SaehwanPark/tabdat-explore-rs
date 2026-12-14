mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn exactly_identified_json_does_not_claim_an_overidentification_test() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv"),
  )
  .unwrap();
  let output = tabdat_bin()
    .current_dir(dir.path())
    .args([
      "--json",
      "-c",
      "use data.csv",
      "-c",
      "ivregress gmm y, endog(x) iv(z1) noconstant cluster(id)",
    ])
    .output()
    .unwrap();
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let values: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let data = &values
    .iter()
    .find(|v| v["result_type"] == "ClusterGmmResult")
    .unwrap()["data"];
  assert_eq!(data["overidentification_df"], 0);
  for key in [
    "fixed_weight_j",
    "fixed_weight_j_p_value",
    "author_updated_j",
    "author_updated_j_p_value",
  ] {
    assert!(data[key].is_null(), "{key}");
  }
}

#[test]
fn clustered_gmm_script_json_text_and_failure_paths() {
  let dir = TestDir::new();
  let data = include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv");
  fs::write(dir.path().join("data.csv"), data).unwrap();
  let script = "use data.csv\nivregress gmm y, endog(x) iv(z1 z2) noconstant cluster(id)\npredict fitted, xb\npredict residual, residuals\nexport results.csv\n";
  fs::write(dir.path().join("run.td"), script).unwrap();
  let run = |dir: &TestDir, mode: &str| {
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "run.td"])
      .output()
      .unwrap()
  };
  let output = run(&dir, "--json");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let values: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let result = values
    .iter()
    .find(|v| v["result_type"] == "ClusterGmmResult")
    .unwrap();
  let data = &result["data"];
  assert_eq!(data["observation_count"], 48);
  assert_eq!(data["cluster_count"], 16);
  assert_eq!(data["overidentification_df"], 1);
  assert_eq!(data["reference_distribution"], "asymptotic_standard_normal");
  assert!((data["coefficients"][0]["value"].as_f64().unwrap() - 1.67646962863864).abs() < 1e-11);
  assert!((data["fixed_weight_j"].as_f64().unwrap() - 0.64560965718317).abs() < 1e-11);
  assert!((data["author_updated_j"].as_f64().unwrap() - 0.643992021170902).abs() < 1e-11);
  let exported = fs::read(dir.path().join("results.csv")).unwrap();
  assert_eq!(String::from_utf8_lossy(&exported).lines().count(), 49);
  assert!(!run(&dir, "--json").status.success());
  assert_eq!(fs::read(dir.path().join("results.csv")).unwrap(), exported);

  let text_dir = TestDir::new();
  fs::write(
    text_dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv"),
  )
  .unwrap();
  fs::write(text_dir.path().join("run.td"), script).unwrap();
  let text = run(&text_dir, "--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  assert!(String::from_utf8_lossy(&text.stdout).contains("Author-updated SE"));
  assert_eq!(
    fs::read(text_dir.path().join("results.csv")).unwrap(),
    exported
  );
}

#[test]
fn gmm_comparison_cli_uses_structural_denominator_and_distinct_weights() {
  let mut csv = Vec::new();
  for mode in ["--json", "--text"] {
    let dir = TestDir::new();
    fs::write(
      dir.path().join("data.csv"),
      include_str!("../crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv"),
    )
    .unwrap();
    fs::write(dir.path().join("compare.td"), "use data.csv\nivregress gmm y, endog(x) iv(z1 z2) noconstant cluster(id)\nestat gmmcompare\nestat gmmcompare, into(paired)\nestat overid\nuse paired\nexport results.csv\n").unwrap();
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "compare.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    if mode == "--json" {
      let results: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
      let comparisons: Vec<_> = results
        .iter()
        .filter(|v| v["result_type"] == "GmmComparisonResult")
        .collect();
      assert_eq!(comparisons.len(), 2);
      let r = &comparisons[1]["data"];
      assert!(comparisons[0]["data"]["coefficient_table"].is_null());
      assert_eq!(r["coefficient_table"]["row_count"], 1);
      assert_eq!(r["coefficient_table"]["source"], "paired");
      assert_eq!(r["coefficients"][0]["term"], "x");
      // Independent R fixture. RMSE = sqrt(sum((y-beta*x)^2)/47).
      for (value, reference) in [
        (&r["coefficients"][0]["estimate"], 1.67646962863864),
        (
          &r["coefficients"][0]["fixed_weight_standard_error"],
          0.03893957133546696,
        ),
        (
          &r["coefficients"][0]["author_updated_standard_error"],
          0.0389386103403989,
        ),
        (&r["root_mse"], 0.1978477820621789),
        (&r["fixed_weight_j"], 0.64560965718317),
        (&r["author_updated_j"], 0.643992021170902),
        (&r["fixed_weight_j_p_value"], 0.42168672894697545),
        (&r["author_updated_j_p_value"], 0.42226891458331434),
      ] {
        assert!(
          (value.as_f64().unwrap() - reference).abs() < 1e-11,
          "{value} vs {reference}"
        );
      }
      let j = results
        .iter()
        .find(|v| v["result_type"] == "HansenJResult")
        .unwrap();
      assert_eq!(j["data"]["statistic"], r["fixed_weight_j"]);
    } else {
      for label in [
        "Structural RMSE (N − K) = 0.19784778",
        "Author-updated information SE",
        "Author-updated objective = 0.64399202",
        "Fixed-weight Hansen J = 0.64560965",
        "inactive table paired",
      ] {
        assert!(stdout.contains(label), "{label}");
      }
    }
    let output = fs::read_to_string(dir.path().join("results.csv")).unwrap();
    assert_eq!(output.lines().count(), 2);
    assert!(output.contains("y,id,16,48,2,0,x,1.676469"));
    csv.push(output);
  }
  assert_eq!(csv[0], csv[1]);
}
