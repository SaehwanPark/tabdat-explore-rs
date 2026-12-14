mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf};

const SAMPLE: &str = include_str!("fixtures/strike_survival/input.csv");
const REFERENCE: &str = include_str!("fixtures/strike_survival/reference.csv");

fn script(d: &TestDir, mode: &str) -> std::process::Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma17p1km/baseline.td"))
    .output()
    .unwrap()
}

fn close(value: &str, reference: &str) {
  if reference.is_empty() || reference == "NA" {
    assert!(value.is_empty());
  } else {
    let a = value.parse::<f64>().unwrap();
    let b = reference.parse::<f64>().unwrap();
    assert!((a - b).abs() <= 2e-13 * (1. + b.abs()), "{a} vs {b}");
  }
}

#[test]
fn strike_comparison_repeats_tied_rows_and_draws_all_three_step_series() {
  let mut exports = vec![];
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("strikes.csv"), SAMPLE).unwrap();
    let r = script(&d, mode);
    assert!(r.status.success(), "{r:?}");
    let stdout = String::from_utf8(r.stdout).unwrap();
    if mode == "--json" {
      let events: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
      assert_eq!(events.len(), 25);
      let fit = &events[4]["data"];
      assert_eq!(
        fit["baseline_uncertainty"],
        "pointwise_via_predict_aalen_log_and_greenwood_log_log"
      );
      assert_eq!(fit["observation_count"], 8);
      assert_eq!(fit["baseline"].as_array().unwrap().len(), 5);
      for event in &events[14..17] {
        assert_eq!(event["data"]["eligible_rows"], 8);
        assert!((event["data"]["matrix"][0][1].as_f64().unwrap() - 1.).abs() < 2e-14);
      }
      assert_eq!(events[24]["data"]["candidate_rows"], 11);
    } else {
      assert!(stdout.contains("Aalen log H and Greenwood log-log survival"));
      assert!(stdout.contains("exact failure time"));
    }
    let export = [
      "strikes_baseline.csv",
      "strikes_na_limits.csv",
      "strikes_na_limits.svg",
    ]
    .map(|file| fs::read_to_string(d.path().join(file)).unwrap());
    let mut rows = export[0].lines();
    let names: Vec<_> = rows.next().unwrap().split(',').collect();
    let records: Vec<_> = rows.collect();
    assert_eq!(records.len(), 8);
    for (i, row) in records.iter().enumerate() {
      let v: Vec<_> = row.split(',').collect();
      let get = |n: &str| v[names.iter().position(|k| *k == n).unwrap()];
      assert_eq!(get("source_row"), (i + 1).to_string());
      let expected = REFERENCE
        .lines()
        .skip(1)
        .find(|l| l.split(',').next().unwrap() == get("dur"))
        .unwrap();
      for (key, reference) in [
        "dur",
        "at_risk",
        "failures",
        "cox_km",
        "km_se",
        "cox_km_lower",
        "cox_km_upper",
        "cox_h",
        "h_se",
      ]
      .iter()
      .zip(expected.split(','))
      {
        close(get(key), reference);
      }
      for (a, b) in [("km", "cox_km"), ("na", "cox_h"), ("jump", "cox_jump")] {
        close(get(a), get(b));
      }
    }
    assert_eq!(export[1].lines().count(), 12);
    assert_eq!(
      export[2]
        .matches("data-row-indices=\"0,1,2,3,4,5,6,7,8,9,10\"")
        .count(),
      3
    );
    exports.push(export);
  }
  assert_eq!(exports[0], exports[1]);
}

#[test]
fn invalid_duration_or_existing_export_stops_before_graphing() {
  for bad in [true, false] {
    let d = TestDir::new();
    let input = if bad {
      SAMPLE.replace("4,4,", "4,0,")
    } else {
      SAMPLE.into()
    };
    fs::write(d.path().join("strikes.csv"), input).unwrap();
    let file = d.path().join("strikes_baseline.csv");
    if !bad {
      fs::write(&file, "keep").unwrap();
    }
    assert!(!script(&d, "--json").status.success());
    if bad {
      assert!(!file.exists())
    } else {
      assert_eq!(fs::read_to_string(file).unwrap(), "keep")
    }
    for file in ["strikes_na_limits.csv", "strikes_na_limits.svg"] {
      assert!(!d.path().join(file).exists());
    }
  }
}
