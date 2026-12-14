mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fmt::Write as _, fs, path::Path, process::Output};

const HEADER: &str = "lhhex12m,age,sex,hhsize,farm,comped98,lhhexp1,commune\n";

fn households() -> String {
  // Unbalanced communes, binary64-exact measurements, and eight missing
  // outcomes. The final commune and another one each retain two households.
  let mut state = 202505_i64;
  let mut draw = |m: i64| {
    state = state * 48271 % 2147483647;
    state % m
  };
  let mut data = HEADER.to_owned();
  for c in 1..=48 {
    let effect = draw(5) - 2;
    for j in 0..3 + c % 8 {
      let age = 20 + draw(50);
      let sex = 1 + draw(2);
      let size = 1 + draw(7);
      let farm = draw(2);
      let educ = draw(8);
      let x = 7.0 + draw(163) as f64 / 32.;
      let y = 2. + 0.5 * x + age as f64 / 64. + effect as f64 / 4. + (draw(257) - 128) as f64 / 64.;
      let outcome = if j == 1 && c % 6 == 0 {
        String::new()
      } else {
        y.to_string()
      };
      writeln!(data, "{outcome},{age},{sex},{size},{farm},{educ},{x},{c}").unwrap();
    }
  }
  data
}

fn prepare(data: &str) -> TestDir {
  let dir = TestDir::new();
  fs::write(dir.path().join("households.csv"), data).unwrap();
  let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mma24p1olscluster");
  for file in [
    "household_models",
    "household_source",
    "household_quasi",
    "household_comparisons",
    "household_mixed_report",
    "household_ols",
    "household_bp_lm",
    "household_hausman",
  ] {
    let name = format!("{file}.td");
    let script = fs::read_to_string(example.join(&name)).unwrap();
    fs::write(
      dir.path().join(&name),
      script.replace("vietnam_ex1.dta", "households.csv"),
    )
    .unwrap();
  }
  dir
}

fn run(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", "household_models.td"])
    .output()
    .unwrap()
}

#[test]
fn unbalanced_households_retain_the_companion_models_and_transform_the_intercept() {
  let mut runs = vec![];
  for mode in ["--json", "--text"] {
    let d = prepare(&households());
    let out = run(&d, mode);
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let files = [
      "vietnam.csv",
      "all_quasi.csv",
      "earlier_quasi.csv",
      "re_correlations.csv",
    ]
    .map(|name| fs::read_to_string(d.path().join(name)).unwrap());
    assert_eq!(files[0].lines().count(), 313);
    assert_eq!(files[1].lines().count(), 305);
    assert_eq!(files[2].lines().count(), 303);
    assert!(files[3].lines().nth(1).unwrap().starts_with("304,48,"));
    let all: Vec<Vec<_>> = files[1]
      .lines()
      .skip(1)
      .map(|row| row.split(',').collect())
      .collect();
    assert_eq!(&all[302][..3], ["310", "48", "2"]);
    assert_eq!(&all[303][..3], ["312", "48", "2"]);
    for row in &all {
      let size = row[2].parse::<f64>().unwrap();
      let one = (0.88 / (1. + 0.12 * (size - 1.))).sqrt();
      assert!((row[5].parse::<f64>().unwrap() - one).abs() < 1e-14);
      assert!((row[3].parse::<f64>().unwrap() + one - 1.).abs() < 1e-14);
      assert!(
        (row[4].parse::<f64>().unwrap()
          - row[12].parse::<f64>().unwrap()
          - row[13].parse::<f64>().unwrap())
        .abs()
          < 1e-12
      );
    }
    runs.push(files);
    if mode == "--text" {
      assert!(text.contains("rho12_earlier") && text.contains("rho12_all"));
      continue;
    }
    let r: Vec<Value> = text
      .lines()
      .map(|l| serde_json::from_str(l).unwrap())
      .collect();
    assert_eq!(r[74]["data"]["rows"], json!([[304, 48, 2, 302, 2]]));
    assert_eq!(r[43], r[91]);
    assert_eq!(r[91]["data"]["models"].as_array().unwrap().len(), 7);
    let m = &r[88]["data"]["models"];
    for (idx, n) in [(0, 302), (1, 304)] {
      assert_eq!(m[idx]["include_intercept"], false);
      assert_eq!(m[idx]["coefficients"][0]["name"], "q_constant");
      assert_eq!(m[idx]["observation_count"], n);
      assert_eq!(m[idx]["df_residual"], n - 7);
    }
  }
  for (i, (a, b)) in runs[0].iter().zip(&runs[1]).enumerate() {
    assert!(a == b, "text and JSON differ on export {i}");
  }
}

#[test]
fn nonpositive_hausman_difference_stops_before_the_fixed_correlation_checks() {
  let mut data = HEADER.to_owned();
  for row in include_str!("fixtures/mma24_household_mixed_report/interior/input.csv")
    .lines()
    .skip(1)
  {
    writeln!(data, "{}", row.split_once(',').unwrap().1).unwrap();
  }
  let d = prepare(&data);
  let out = run(&d, "--json");
  assert!(!out.status.success());
  let text = String::from_utf8(out.stdout).unwrap();
  assert!(
    text.contains("ScriptError")
      && text.contains("Hausman")
      && text.contains("nonpositive definite")
  );
  assert!(d.path().join("household_bp_diagnostic.csv").exists());
  assert!(!d.path().join("earlier_quasi.csv").exists());
  assert!(!d.path().join("all_quasi.csv").exists());
}

#[test]
fn protected_output_stops_at_the_collision_and_preserves_previous_exports() {
  for name in ["vietnam.csv", "earlier_quasi.csv", "all_quasi.csv"] {
    let d = prepare(&households());
    let p = d.path().join(name);
    fs::write(&p, "keep").unwrap();
    let out = run(&d, "--json");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("ScriptError"));
    assert_eq!(fs::read_to_string(p).unwrap(), "keep");
    assert_eq!(
      d.path().join("re_correlations.csv").exists(),
      name != "vietnam.csv"
    );
    if name != "all_quasi.csv" {
      assert!(!d.path().join("all_quasi.csv").exists());
    } else {
      assert!(d.path().join("earlier_quasi.csv").exists());
    }
  }
}
