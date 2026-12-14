mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf};

const INPUT: &str = include_str!("fixtures/psid_density/input.csv");

fn run(dir: &TestDir, mode: &str) -> std::process::Output {
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma09p1np/spline.td"))
    .output()
    .unwrap()
}

#[test]
fn spline_workflow_preserves_source_order_and_both_report_modes_agree() {
  let mut copies = Vec::new();
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("psid.csv"), INPUT.replace(",98,9", ",98,2")).unwrap();
    let output = run(&d, mode);
    assert!(output.status.success(), "{output:?}");
    if mode == "--json" {
      let events: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
      assert_eq!(events.len(), 40);
      for (i, n) in [(7, 8), (24, 141)] {
        assert_eq!(events[i]["result_type"], "MksplineResult");
        let result = &events[i]["data"];
        assert_eq!(result["source"], "educatn");
        assert_eq!(
          result["generated"],
          serde_json::json!(["grade1", "grade2", "grade3", "grade4"])
        );
        assert_eq!(result["knots"], serde_json::json!([8., 10., 12., 14., 16.]));
        assert_eq!(result["finite_rows"], n);
        assert_eq!(result["missing_rows"], 0);
        assert_eq!(result["estimation_state"], "unchanged");
        assert_eq!(result["basis"], "restricted_cubic");
        assert_eq!(result["tails"], "linear");
      }
      for (i, df) in [(8, 3), (12, 2)] {
        assert_eq!(events[i]["data"]["observation_count"], 8);
        assert_eq!(events[i]["data"]["covariance"], "robust");
        assert_eq!(events[i + 1]["data"]["df_residual"], df);
        assert_eq!(events[i + 1]["data"]["df"], 3);
      }
      assert_eq!(
        events
          .iter()
          .filter(|e| e["result_type"] == "PredictionResult")
          .count(),
        8
      );
      assert_eq!(events[39]["data"]["candidate_rows"], 141);
    } else {
      assert!(String::from_utf8_lossy(&output.stdout).contains("Restricted cubic spline"));
    }
    let files = [
      "spline_wages.csv",
      "spline_grid.csv",
      "spline_profiles.svg",
      "spline_married.svg",
      "spline_other.svg",
    ]
    .map(|name| fs::read_to_string(d.path().join(name)).unwrap());
    let mut lines = files[0].lines();
    let columns = lines.next().unwrap().split(',').collect::<Vec<_>>();
    let records = lines.collect::<Vec<_>>();
    assert_eq!(records.len(), 8);
    for (line, id) in records.iter().zip([1, 2, 3, 4, 5, 6, 13, 14]) {
      let cells = line.split(',').collect::<Vec<_>>();
      let at = |key: &str| {
        cells[columns.iter().position(|s| *s == key).unwrap()]
          .parse::<f64>()
          .unwrap()
      };
      assert_eq!(at("source_row"), f64::from(id));
      assert_eq!(at("partner"), f64::from(at("married") == 1.));
      assert_eq!(at("educatn"), at("grade1"));
      for name in ["curve", "at0", "at1"] {
        assert!(
          at(&format!("{name}_lower")) <= at(name) && at(name) <= at(&format!("{name}_upper"))
        );
        assert!(at(&format!("{name}_se")) >= 0.);
      }
    }
    assert_eq!(files[1].lines().count(), 142);
    for (svg, n) in files[2..].iter().zip([2, 3, 3]) {
      assert_eq!(svg.matches("class=\"line-series\"").count(), n);
    }
    copies.push(files);
  }
  assert_eq!(copies[0], copies[1]);
}

#[test]
fn spline_workflow_rejects_unknown_marital_codes_before_writing() {
  let d = TestDir::new();
  fs::write(d.path().join("psid.csv"), INPUT).unwrap();
  let out = run(&d, "--json");
  assert!(!out.status.success());
  assert!(!d.path().join("spline_wages.csv").exists());
  assert!(!d.path().join("spline_profiles.svg").exists());
}

#[test]
fn discover_explicit_knots_and_linear_tails() {
  let out = tabdat_bin()
    .args(["--json", "--help-topic", "mkspline"])
    .output()
    .unwrap();
  assert!(out.status.success());
  let v: Value = serde_json::from_slice(&out.stdout).unwrap();
  for phrase in ["cubic knots(", "linear tails", "2,000,000", "regenerate"] {
    assert!(
      v["data"]["text"].as_str().unwrap().contains(phrase),
      "{phrase}"
    );
  }
  let out = tabdat_bin()
    .args(["--json", "--describe-command", "mkspline"])
    .output()
    .unwrap();
  assert!(out.status.success());
  let v: Value = serde_json::from_slice(&out.stdout).unwrap();
  let schema = &v["data"];
  assert_eq!(
    schema["syntax"],
    "mkspline stub = variable, cubic knots(values)"
  );
  for (i, name) in ["cubic", "knots"].iter().enumerate() {
    assert_eq!(schema["options"][i]["name"], *name);
    assert_eq!(schema["options"][i]["required"], true);
  }
}
