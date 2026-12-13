mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path};

const INPUT: &str = include_str!("fixtures/mma24_household_re_bootstrap/mixed_input.csv");
const SCRIPT: &str = include_str!("../examples/mma24p1olscluster/household_bootstrap_ratios.td");
const NAMES: [&str; 7] = ["lnhhexp", "age", "sex", "hhsize", "farm", "educ", "_cons"];

fn execute(dir: &TestDir, script: &Path) -> Vec<Value> {
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f"])
    .arg(script)
    .output()
    .unwrap();
  let stdout = String::from_utf8(out.stdout).unwrap();
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  stdout
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect()
}

#[test]
fn all_three_lists_use_the_original_points_and_keep_the_exported_matrix_order() {
  let dir = TestDir::new();
  fs::write(dir.path().join("vietnam.csv"), INPUT).unwrap();
  let events = execute(
    &dir,
    &Path::new(env!("CARGO_MANIFEST_DIR"))
      .join("examples/mma24p1olscluster/household_bootstrap_ratios.td"),
  );
  assert!(events.iter().all(|e| e.get("error").is_none()));
  assert_eq!(
    events
      .iter()
      .filter(|e| e["result_type"] == "ExportResult")
      .count(),
    9
  );
  let ols = &events
    .iter()
    .find(|e| e["result_type"] == "ClusterBootstrapOlsResult")
    .unwrap()["data"];
  assert_eq!(ols["estimate_se_ratios"].as_array().unwrap().len(), 7);
  for (i, &index) in [1, 2, 3, 4, 5, 6, 0].iter().enumerate() {
    let r = &ols["estimate_se_ratios"][i];
    assert_eq!(r["coefficient_index"], index);
    assert_eq!(r["name"], if index == 0 { "intercept" } else { NAMES[i] });
    let c = &ols["coefficients"][index];
    let expected = c["estimate"].as_f64().unwrap() / c["standard_error"].as_f64().unwrap();
    assert!((r["ratio"].as_f64().unwrap() - expected).abs() <= 1e-12 * expected.abs().max(1.0));
  }
  let tail = &events[events.len() - 4..];
  for (kind, pair) in ["fe", "re"].into_iter().zip(tail.as_chunks::<2>().0) {
    let table = format!("household_{kind}_bootstrap_summary");
    assert_eq!(pair[0]["data"]["table_name"], table);
    let data = &pair[1]["data"];
    assert_eq!(
      data["headers"],
      serde_json::json!(["parameter", format!("t{kind}_estimate_over_se")])
    );
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 7);
    let csv = fs::read_to_string(dir.path().join(format!("{table}.csv"))).unwrap();
    let matrix: Vec<_> = csv
      .lines()
      .skip(1)
      .map(|s| s.split(',').collect::<Vec<_>>())
      .collect();
    assert_eq!(matrix.len(), 49);
    for (i, &index) in [1, 2, 3, 4, 5, 6, 0].iter().enumerate() {
      let c = &matrix[7 * index];
      assert_eq!(c[0].parse::<usize>().unwrap(), index + 1);
      assert_eq!(c[1], "1");
      assert_eq!(c[2], NAMES[i]);
      assert_eq!(rows[i][0], NAMES[i]);
      let expected = c[4].parse::<f64>().unwrap() / c[7].parse::<f64>().unwrap();
      assert!((rows[i][1].as_f64().unwrap() - expected).abs() <= 1e-12 * expected.abs().max(1.0));
    }
  }
  assert_eq!(
    fs::read_to_string(dir.path().join("vietnam.csv")).unwrap(),
    INPUT
  );
}

#[test]
fn sql_displays_withhold_undefined_and_overflowing_ratios() {
  let dir = TestDir::new();
  fs::write(dir.path().join("control.csv"),
    "parameter_index,covariance_index,parameter,estimate,standard_error\n1,1,constant,0.0,0.0\n2,1,x,0.0,1.0\n3,1,z,1e308,1e-3\n4,1,w,1e-300,1e300\n").unwrap();
  let (_, tail) = SCRIPT
    .split_once("use household_fe_bootstrap_summary")
    .unwrap();
  let file = dir.path().join("display.td");
  fs::write(
    &file,
    format!(
      r#"use control.csv
sql """SELECT * FROM active""" into household_fe_bootstrap_summary
sql """SELECT * FROM active""" into household_re_bootstrap_summary
use household_fe_bootstrap_summary{tail}"#
    ),
  )
  .unwrap();
  let events = execute(&dir, &file);
  let tables: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "TableResult")
    .collect();
  assert_eq!(tables.len(), 2);
  for table in tables {
    assert_eq!(
      table["data"]["rows"],
      serde_json::json!([["x", 0.0], ["z", null], ["w", null], ["constant", null]])
    );
  }
}
