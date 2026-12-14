mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path, process::Output};

const DESIGN: &str = include_str!("../examples/mma12p3draws/halton_design.csv");
const SCRIPT: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/examples/mma12p3draws/halton.td"
);

fn run(path: &Path, data: &str) -> Output {
  let source = path.join("halton_design.csv");
  fs::write(&source, data).unwrap();
  let output = tabdat_bin()
    .current_dir(path)
    .args(["--json", "-f", SCRIPT])
    .output()
    .unwrap();
  assert_eq!(fs::read_to_string(source).unwrap(), data);
  output
}

fn reverse_digits(mut k: u32, base: u32) -> f64 {
  let mut weight = 1.0 / f64::from(base);
  let mut value = 0.0;
  while k > 0 {
    value += weight * f64::from(k % base);
    k /= base;
    weight /= f64::from(base);
  }
  value
}

#[test]
fn printed_start_and_one_more_skip_match_the_base_digits_and_plot_samples() {
  for first in [20, 21] {
    let dir = TestDir::new();
    let path = dir.path();
    let data = DESIGN.replace("20,", &format!("{first},"));
    let output = run(path, &data);
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let plots: Vec<_> = String::from_utf8(output.stdout)
      .unwrap()
      .lines()
      .map(|line| serde_json::from_str::<Value>(line).unwrap())
      .filter(|v| v["result_type"] == "PlotArtifactResult")
      .collect();
    assert_eq!(plots.len(), 4);
    for (panel, plot) in plots.iter().enumerate() {
      let name = format!("figure_12_1_panel{}.svg", panel + 1);
      let data = &plot["data"];
      assert_eq!(data["path"], name);
      assert_eq!(data["candidate_rows"], 104);
      assert_eq!(data["scatter"]["point_count"], 100);
      assert_eq!(data["lines"][1]["point_count"], 2);
      let svg = fs::read_to_string(path.join(&name)).unwrap();
      assert_eq!(svg.matches("class=\"scatter-point\"").count(), 100);
      for axis in ['x', 'y'] {
        assert!(svg.contains(&format!("data-{axis}-min=\"-4.4e0\"")));
        assert!(svg.contains(&format!("data-{axis}-max=\"4.4e0\"")));
      }
    }
    let file = fs::read_to_string(path.join("normal_draws.csv")).unwrap();
    assert_eq!(file.lines().count(), 401);
    let mut state = 12_345_u64;
    for (j, line) in file.lines().skip(1).enumerate() {
      let row: Vec<_> = line.split(',').collect();
      let index = j % 100;
      let panel = j / 100 + 1;
      assert_eq!(row[0], panel.to_string());
      assert_eq!(row[3], (index + 1).to_string());
      assert!(
        row[7..]
          .iter()
          .all(|v| v.parse::<f64>().unwrap().is_finite())
      );
      if panel == 2 {
        assert_eq!(row[1], "halton");
        let k = first + index as u32;
        assert_eq!(row[2], k.to_string());
        assert!(row[4].is_empty());
        for (v, b) in [(row[5], 2), (row[6], 3)] {
          // At most five ternary digits. Allow the rounding of each digit weight.
          assert!((v.parse::<f64>().unwrap() - reverse_digits(k, b)).abs() < 6e-16);
        }
      } else {
        assert_eq!(row[1], "pseudo");
        assert_eq!(row[4], "12345");
        for v in &row[5..=6] {
          state = state * 16807 % 2_147_483_647;
          assert_eq!(v.parse::<f64>().unwrap(), state as f64 / 2_147_483_647.0);
        }
      }
    }
    let coverage = fs::read_to_string(path.join("coverage.csv")).unwrap();
    assert_eq!(coverage.lines().count(), 5);
    if first == 20 {
      // SciPy qmc.discrepancy (CD), allowing for summation over 10,000 pairs.
      for (line, (empty, cd)) in coverage.lines().skip(1).zip([
        (36, 0.007512562692692109),
        (23, 0.00012131094333385251),
        (33, 0.0018657393778234938),
        (41, 0.004244190847719223),
      ]) {
        let row: Vec<_> = line.split(',').collect();
        assert_eq!(row[8], empty.to_string());
        assert!((row[10].parse::<f64>().unwrap() - cd).abs() < 2e-13);
      }
    }
  }
}

#[test]
fn invalid_sequences_stop_before_export_and_occupied_charts_are_preserved() {
  for rows in [
    "0,12345",
    "1000001,12345",
    "1.5,1",
    "1,0",
    "1,2147483647",
    "1,",
    "1,1\n2,2",
    "bad,4",
  ] {
    let dir = TestDir::new();
    let output = run(dir.path(), &format!("first_index,seed\n{rows}\n"));
    assert!(!output.status.success(), "{rows}");
    assert!(!dir.path().join("normal_draws.csv").exists());
    assert!(!dir.path().join("coverage.csv").exists());
  }
  let dir = TestDir::new();
  let path = dir.path();
  let owner = path.join("figure_12_1_panel2.svg");
  fs::write(&owner, "original").unwrap();
  assert!(!run(path, DESIGN).status.success());
  assert_eq!(fs::read_to_string(owner).unwrap(), "original");
  assert!(path.join("figure_12_1_panel1.svg").is_file());
  assert!(!path.join("figure_12_1_panel3.svg").exists());
  assert!(!path.join("figure_12_1_panel4.svg").exists());
}
