mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Output};

const SEEDS: &str = include_str!("../examples/mma27p1milinear/replay_seeds.csv");

fn run(dir: &TestDir, mode: &str, seeds: &str) -> Output {
  fs::write(dir.path().join("replay_seeds.csv"), seeds).unwrap();
  let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma27p1milinear/replay.td");
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(script)
    .output()
    .unwrap()
}

#[test]
fn replay_reconstructs_original_masks_and_full_and_observed_samples() {
  let json_dir = TestDir::new();
  let text_dir = TestDir::new();
  let out = run(&json_dir, "--json", SEEDS);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let text = run(&text_dir, "--text", "seed\n1234\n123\n");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  let log = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(log.len(), 150);
  assert_eq!(
    log[8]["data"]["rows"],
    json!([
      [1, "0.64", 100, 812, 813, 394],
      [2, "0.64", 250, 564, 572, 394],
      [3, "0.36", 100, 812, 813, 395],
      [4, "0.36", 250, 564, 572, 395]
    ])
  );
  let export = |name: &str| {
    let a = fs::read_to_string(json_dir.path().join(name)).unwrap();
    assert_eq!(a, fs::read_to_string(text_dir.path().join(name)).unwrap());
    a
  };
  let design = export("replay_designs.csv");
  let rows = design.lines().skip(1).collect::<Vec<_>>();
  assert_eq!(rows.len(), 4000);
  for i in 0..4 {
    let case = export(&format!("replay_case{}.csv", i + 1));
    let mut missing_sums = [0; 4];
    let mut kept = [Vec::new(), Vec::new()];
    assert_eq!(case.lines().count(), 1001);
    for (j, line) in case.lines().skip(1).enumerate() {
      assert!(line.starts_with(rows[i * 1000 + j]));
      let fields = line.split(',').collect::<Vec<_>>();
      assert_eq!(fields.len(), 24);
      assert_eq!(fields[0], (i + 1).to_string());
      assert_eq!(fields[1], (j + 1).to_string());
      for k in 0..4 {
        if fields[10 + k].is_empty() {
          missing_sums[k] += j + 1;
        } else {
          assert_eq!(fields[10 + k], fields[4 + k % 2]);
          assert_eq!(fields[14 + k], fields[4 + k % 2]);
        }
        assert!(fields[14 + k].parse::<f64>().unwrap().is_finite());
      }
      for (family, indices) in kept.iter_mut().enumerate() {
        let complete = fields[10 + 2 * family..12 + 2 * family]
          .iter()
          .all(|x| !x.is_empty());
        if complete {
          indices.push(j);
        }
        let first = 18 + 3 * family;
        assert!(!fields[first].is_empty() && !fields[first + 2].is_empty());
        assert_eq!(!fields[first + 1].is_empty(), complete);
      }
    }
    // Sums of the original row IDs at the dots in the published ASCII files.
    assert_eq!(
      missing_sums,
      [
        [49927, 52661, 61245, 47998],
        [127187, 124753, 136984, 124545]
      ][i % 2]
    );
    for (family, indices) in kept.iter().enumerate() {
      let pos = 35 * i + [31, 42][family];
      let models = log[pos]["data"]["models"].as_array().unwrap();
      assert_eq!(models.len(), 3);
      assert_eq!(models[0]["observation_count"], 1000);
      assert_eq!(models[1]["sample"]["retained_indices"], json!(indices));
      assert_eq!(models[2]["observation_count"], 1000);
      assert_eq!(log[pos + 1]["data"]["stored_count"], 0);
    }
  }
  // Case 1, complete design, to the precision in the posted logs.
  for (idx, expected) in [
    (13, [0.8486462, 1.044427, 0.9732352]),
    (33, [-0.5271033, -0.6716367, -0.5018925]),
  ] {
    for (j, b) in expected.into_iter().enumerate() {
      let estimate = log[idx]["data"]["coefficients"][j]["value"]
        .as_f64()
        .unwrap();
      assert!((estimate - b).abs() < 5e-7);
    }
  }
}

#[test]
fn replay_rejects_wrong_seed_pairs_and_does_not_replace_case_exports() {
  for seeds in ["seed\n123\n", "seed\n123\n123\n", "seed\n123\n1235\n"] {
    let dir = TestDir::new();
    assert!(!run(&dir, "--json", seeds).status.success());
    assert!(!dir.path().join("replay_designs.csv").exists());
    assert_eq!(
      fs::read_to_string(dir.path().join("replay_seeds.csv")).unwrap(),
      seeds
    );
  }
  let dir = TestDir::new();
  let file = dir.path().join("replay_case1.csv");
  fs::write(&file, "unchanged").unwrap();
  assert!(!run(&dir, "--text", SEEDS).status.success());
  assert_eq!(fs::read_to_string(file).unwrap(), "unchanged");
  assert!(dir.path().join("replay_designs.csv").exists());
  assert!(!dir.path().join("replay_case2.csv").exists());
}
