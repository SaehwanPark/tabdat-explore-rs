mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fmt::Write, fs, path::Path, process::Output};

fn input(dir: &TestDir, file: &str, damaged: bool) {
  let mut csv = if file == "weighted" {
    "id,y,x,e,u\n"
  } else {
    "id,y,x,z,u,v\n"
  }
  .to_owned();
  for i in 1..=24 {
    let z = (i as f64 - 12.5) * 0.3;
    let e = ((i * 7) % 11) as f64 - 5.0;
    let v = ((i * 5) % 13) as f64 * 0.15 - 0.8;
    let x = z + v + 0.02;
    let u = e * x.abs();
    let y = 1.0 + x + u;
    if file == "weighted" {
      let x = if damaged && i == 11 { 0.0 } else { x };
      writeln!(csv, "{i},{y},{x},{e},{u}").unwrap();
    } else {
      let z = if damaged && i == 11 {
        String::new()
      } else {
        z.to_string()
      };
      writeln!(csv, "{i},{y},{x},{z},{u},{v}").unwrap();
    }
  }
  fs::write(dir.path().join(format!("{file}.csv")), csv).unwrap();
}

fn replay(dir: &TestDir, script: &str, json: bool) -> Output {
  let path =
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("examples/mma04linear/{script}.td"));
  let mut command = tabdat_bin();
  command.arg(if json { "--json" } else { "--text" });
  command
    .current_dir(dir.path())
    .arg("-f")
    .arg(path)
    .output()
    .unwrap()
}

fn stdout(output: Output) -> String {
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8(output.stdout).unwrap()
}

#[test]
fn two_comparisons_preserve_order_estimators_and_separate_second_stage_terms() {
  for (file, names, estimators) in [
    (
      "weighted",
      vec![
        "olsusual",
        "olsrobust",
        "wlsusual",
        "wlsrobust",
        "glsusual",
        "glsrobust",
      ],
      vec!["ols", "ols", "wls", "wls", "gls", "gls"],
    ),
    (
      "iv",
      vec!["olswrong", "iv", "twosls", "ivineff"],
      vec!["ols", "2sls", "ols", "2sls"],
    ),
  ] {
    let dir = TestDir::new();
    input(&dir, file, false);
    let rows = stdout(replay(&dir, file, true));
    let tables: Vec<Value> = rows
      .lines()
      .map(|s| serde_json::from_str::<Value>(s).unwrap())
      .filter(|v| v["result_type"] == "EstimateTableResult")
      .collect();
    assert_eq!(tables.len(), 1);
    let table = &tables[0]["data"];
    let models = table["models"].as_array().unwrap();
    assert_eq!(
      models
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect::<Vec<_>>(),
      names
    );
    assert_eq!(
      models
        .iter()
        .map(|m| m["estimator"].as_str().unwrap())
        .collect::<Vec<_>>(),
      estimators
    );
    for model in models {
      assert_eq!(model["observation_count"], 24);
      assert_eq!(model["inference_degrees_of_freedom"], 22);
      assert_eq!(
        model["sample"]["retained_indices"],
        json!((0..24).collect::<Vec<_>>())
      );
      if model["estimator"] != "ols" {
        assert!(model["log_likelihood"].is_null());
      }
    }
    let exported = fs::read_to_string(dir.path().join(format!("{file}_predictions.csv"))).unwrap();
    assert_eq!(exported.lines().count(), 25);
    let other = TestDir::new();
    input(&other, file, false);
    let text = stdout(replay(&other, file, false));
    assert!(text.contains("Linear specification"));
    assert_eq!(
      exported,
      fs::read_to_string(other.path().join(format!("{file}_predictions.csv"))).unwrap()
    );
    if file == "weighted" {
      assert_eq!(table["parameter_names"], json!(["intercept", "x"]));
      assert_eq!(
        models[2]["linear_specification"],
        json!({"kind":"wls","variable":"precision"})
      );
      assert_eq!(
        models[5]["linear_specification"],
        json!({"kind":"gls","variable":"variance_scale"})
      );
      assert!(text.contains("Weighted R-squared\tNA\tNA\t"));
      assert!(text.contains("weight = 1/variance_scale"));
      assert!(exported.lines().next().unwrap().contains("gls_mean"));
    } else {
      assert_eq!(table["parameter_names"], json!(["intercept", "x", "xhat"]));
      assert_eq!(
        models[1]["linear_specification"]["instruments"],
        json!(["z"])
      );
      assert_eq!(
        models[3]["linear_specification"]["instruments"],
        json!(["zcube"])
      );
      let slope = |i: usize, k: &str| models[i]["coefficients"][1][k].as_f64().unwrap();
      assert!((slope(1, "value") - slope(2, "value")).abs() < 1e-11);
      assert!((slope(1, "standard_error") - slope(2, "standard_error")).abs() > 1e-4);
      assert!(
        text.contains("2SLS structural R-squared\tNA\t") && text.contains("endog(x) iv(zcube)")
      );
      assert!(
        exported
          .lines()
          .next()
          .unwrap()
          .ends_with("structural,xhat")
      );
    }
  }
}

#[test]
fn incomplete_iv_sample_or_zero_weight_denominator_stops_before_output() {
  for script in ["weighted", "iv", "iv_explore"] {
    let dir = TestDir::new();
    let file = if script == "weighted" { script } else { "iv" };
    input(&dir, file, true);
    let output = replay(&dir, script, false);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
      error.contains(&format!("{script}.td:4: sql failed")),
      "{error}"
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
  }
}

#[test]
fn all_ten_unique_iv_plots_preserve_original_order_and_existing_outputs() {
  let dir = TestDir::new();
  input(&dir, "iv", false);
  stdout(replay(&dir, "iv_explore", true));
  let names = ["y", "x", "z", "u", "v"];
  for (i, y) in names.iter().enumerate() {
    for x in &names[i + 1..] {
      let svg = fs::read_to_string(dir.path().join(format!("iv_{y}_{x}.svg"))).unwrap();
      assert_eq!(svg.matches("class=\"scatter-point\"").count(), 24);
      assert!(svg.contains("data-row-index=\"23\""));
    }
  }
  let dest = dir.path().join("iv_y_x.svg");
  fs::write(&dest, "sentinel").unwrap();
  assert!(!replay(&dir, "iv_explore", true).status.success());
  assert_eq!(fs::read_to_string(dest).unwrap(), "sentinel");
}
