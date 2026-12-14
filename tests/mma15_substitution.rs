mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fmt::Write, fs, path::PathBuf, process::Output};

fn data() -> String {
  let mut input = String::from(
    "source_row,mode,dbeach,dpier,dprivate,dcharter,pbeach,ppier,pprivate,pcharter,qbeach,qpier,qprivate,qcharter\n",
  );
  let mut id = 0;
  for (j, n) in [2, 4, 6, 6].into_iter().enumerate() {
    for _ in 0..n {
      id += 1;
      let indicators = [0, 1, 2, 3].map(|k| u8::from(j == k).to_string()).join(",");
      writeln!(input, "{id},{},{indicators},100,0,0,0,0,1,0,0", j + 1).unwrap();
    }
  }
  input
}

fn run(dir: &TestDir, mode: &str, input: &str) -> Output {
  fs::write(dir.path().join("Nldata.csv"), input).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma15p1mnl/substitution.td"))
    .output()
    .unwrap()
}

#[test]
fn fishing_derivatives_and_finite_moves_have_different_closed_forms() {
  let json = TestDir::new();
  let text = TestDir::new();
  let input = data();
  let out = run(&json, "--json", &input);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stdout)
  );
  assert!(run(&text, "--text", &input).status.success());
  for (stem, n) in [("base", 72), ("changes", 576), ("substitution", 32)] {
    let name = format!("fishing_{stem}.csv");
    let x = fs::read_to_string(json.path().join(&name)).unwrap();
    assert_eq!(x.lines().count(), n + 1);
    assert_eq!(x, fs::read_to_string(text.path().join(&name)).unwrap());
  }
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(events.len(), 18);
  let effects = events[6]["data"]["effects"].as_array().unwrap();
  let rows = events[16]["data"]["rows"].as_array().unwrap();
  assert_eq!(effects.len(), 32);
  assert_eq!(rows.len(), 32);
  // Alternatives 3 and 4 have utility zero and six choices each.
  let p = [2.0, 4.0, 6.0, 6.0].map(|n| n / 18.0);
  let near = |v: &Value, y: f64| assert!((v.as_f64().unwrap() - y).abs() < 1e-10, "{v} vs {y}");
  for (a, (name, b, h)) in [
    ("price100", (2.0_f64 / 6.0).ln(), 0.01),
    ("catch_rate", (4.0_f64 / 6.0).ln(), 0.001),
  ]
  .into_iter()
  .enumerate()
  {
    near(&events[5]["data"]["coefficients"][a]["value"], b);
    for j in 0..4 {
      for k in 0..4 {
        let row = &rows[a * 16 + j * 4 + k];
        assert_eq!(row[0], name);
        assert_eq!(row[1], j + 1);
        assert_eq!(row[2], k + 1);
        let own = if j == k { 1.0 } else { 0.0 };
        let derivative = b * p[j] * (own - p[k]);
        let change = |step: f64| {
          p[j] * (own - p[k]) * (b * step).exp_m1() / (1.0 + p[k] * (b * step).exp_m1())
        };
        let effect = effects
          .iter()
          .find(|item| {
            item["estimate"]["name"] == name
              && item["outcome_alternative"] == j + 1
              && item["changed_alternative"] == k + 1
          })
          .unwrap();
        near(&effect["estimate"]["value"], derivative);
        near(&row[3], p[j]);
        near(&row[4], change(h) / h);
        near(&row[5], change(1.0));
      }
    }
  }
}

#[test]
fn fishing_bad_ids_choices_or_inputs_stop_before_writing_and_existing_outputs_survive() {
  let input = data();
  for (from, to) in [
    ("\n2,1,", "\n1,1,"),
    ("\n2,1,", "\n19,1,"),
    ("\n1,1,1,", "\n1,2,1,"),
    (",100,0,0,", ",,0,0,"),
  ] {
    let dir = TestDir::new();
    let bad = input.replacen(from, to, 1);
    assert_ne!(bad, input);
    assert!(!run(&dir, "--json", &bad).status.success());
    assert!(!dir.path().join("fishing_base.csv").exists());
    assert_eq!(
      fs::read_to_string(dir.path().join("Nldata.csv")).unwrap(),
      bad
    );
  }
  let dir = TestDir::new();
  let occupied = dir.path().join("fishing_changes.csv");
  fs::write(&occupied, "prior").unwrap();
  assert!(!run(&dir, "--text", &input).status.success());
  assert!(dir.path().join("fishing_base.csv").exists());
  assert_eq!(fs::read_to_string(occupied).unwrap(), "prior");
  assert!(!dir.path().join("fishing_substitution.csv").exists());
}
