//! Offline end-to-end checks for the graduate lab. The oracle comes from R.
//! Python and R are unnecessary for this test and for running analysis.td.
mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

const WORKERS: &str = include_str!("../examples/graduate/workers.csv");
const ANALYSIS: &str = include_str!("../examples/graduate/analysis.td");
const CONTROLS: &str = include_str!("../examples/graduate/controls.csv");

fn run(dir: &TestDir, mode: &str) -> std::process::Output {
  fs::write(dir.path().join("analysis.td"), ANALYSIS).unwrap();
  tabdat_bin()
    .args([mode, "-f", "analysis.td"])
    .current_dir(dir.path())
    .output()
    .unwrap()
}

fn compare_to_r(data: &[Value]) {
  let mut checked = 0;
  for line in CONTROLS.lines().skip(1) {
    let (name, value) = line.split_once(',').unwrap();
    let (fit, path) = name.split_once('/').unwrap();
    let index = match fit {
      "ols" => 5,
      "iv" => 12,
      "first" => 14,
      "ar" => 15,
      "set" => 16,
      "median" => 27,
      "boot" => 29,
      "logit" => 30,
      "logit_ame" => 31,
      "gof" => 32,
      "poisson" => 34,
      "poisson_ame" => 35,
      "dispersion" => 36,
      "fe" => 47,
      _ => panic!("unknown control {name}"),
    };
    let actual = data[index]["data"]
      .pointer(&format!("/{path}"))
      .and_then(Value::as_f64)
      .unwrap_or_else(|| panic!("missing {name}"));
    let expected = value.parse::<f64>().unwrap();
    assert!(
      (actual - expected).abs() <= 1e-9 * expected.abs().max(1.),
      "{name}: {actual} vs {expected}"
    );
    checked += 1;
  }
  assert_eq!(checked, 207);
}

#[test]
fn graduate_lab_replays_six_families_diagnostics_and_seeded_exports() {
  let json = TestDir::new();
  let text = TestDir::new();
  for dir in [&json, &text] {
    fs::write(dir.path().join("workers.csv"), WORKERS).unwrap();
  }
  let out = run(&json, "--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let rows: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert_eq!(rows.len(), 55);
  assert!(
    rows
      .iter()
      .all(|r| r["schema_version"] == 1 && r["data"].is_object())
  );
  compare_to_r(&rows);
  for (index, removed) in [(14, [6, 42]), (30, [42, 56]), (34, [42, 71])] {
    let kept = (0..160)
      .filter(|i| !removed.contains(i))
      .collect::<Vec<_>>();
    assert_eq!(
      rows[index]["data"]["sample"]["retained_indices"],
      json!(kept)
    );
  }
  let models = rows[52]["data"]["models"].as_array().unwrap();
  assert_eq!(&models[..2], rows[18]["data"]["models"].as_array().unwrap());
  assert_eq!(models[0]["sample"], models[1]["sample"]);
  assert_eq!(models[0]["sample"], rows[14]["data"]["sample"]);
  assert_eq!(models[2]["cluster_count"], 160);
  assert_eq!(models[2]["inference_degrees_of_freedom"], 159);
  assert_eq!(models[2]["df_residual"], 476);
  let kept = (0..640)
    .filter(|&i| !matches!(i, 24 | 390))
    .collect::<Vec<_>>();
  assert_eq!(models[2]["sample"]["retained_indices"], json!(kept));
  assert_eq!(rows[29]["data"]["replications"], 199);
  assert_eq!(rows[29]["data"]["seed"], "10001");
  assert_eq!(rows[24]["data"]["candidate_rows"], 41);
  let pretty = run(&text, "--text");
  assert!(
    pretty.status.success(),
    "{}",
    String::from_utf8_lossy(&pretty.stderr)
  );
  let display = String::from_utf8(pretty.stdout).unwrap();
  assert!(display.contains("FE common intercept (no SE)"));
  for (path, n) in [
    ("profiles.csv", 41),
    ("panel_predictions.csv", 640),
    ("entry_predictions.csv", 160),
    ("draws.csv", 1194),
    ("training.svg", 0),
  ] {
    let first = fs::read_to_string(json.path().join(path)).unwrap();
    assert_eq!(
      first,
      fs::read_to_string(text.path().join(path)).unwrap(),
      "{path}"
    );
    if n > 0 {
      assert_eq!(first.lines().count(), n + 1, "{path}");
    } else {
      assert_eq!(first.matches("class=\"line-series\"").count(), 2);
    }
  }
}

#[test]
fn broken_keys_and_preexisting_charts_stop_before_later_exports() {
  for bad_key in [true, false] {
    let dir = TestDir::new();
    let input = if bad_key {
      WORKERS.replacen("\n1,2,", "\n1,1,", 1)
    } else {
      fs::write(dir.path().join("training.svg"), b"original").unwrap();
      WORKERS.to_owned()
    };
    fs::write(dir.path().join("workers.csv"), &input).unwrap();
    let failed = run(&dir, "--json");
    assert_eq!(failed.status.code(), Some(1));
    let stdout = String::from_utf8(failed.stdout).unwrap();
    let last: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    let command = if bad_key {
      "isid worker year"
    } else {
      "line ordinary "
    };
    let line = ANALYSIS
      .lines()
      .position(|s| s.starts_with(command))
      .unwrap()
      + 1;
    assert_eq!(last["error"]["line"], line);
    assert_eq!(
      fs::read_to_string(dir.path().join("workers.csv")).unwrap(),
      input
    );
    if !bad_key {
      assert_eq!(
        fs::read(dir.path().join("training.svg")).unwrap(),
        b"original"
      );
    } else {
      assert!(!dir.path().join("training.svg").exists());
    }
    for path in [
      "profiles.csv",
      "entry_predictions.csv",
      "panel_predictions.csv",
      "draws.csv",
    ] {
      assert!(!dir.path().join(path).exists());
    }
  }
}
