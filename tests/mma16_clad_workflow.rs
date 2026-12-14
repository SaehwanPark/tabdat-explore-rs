mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn description_and_help_agree_on_lower_censoring_and_boundary_behavior() {
  let schema = tabdat_bin()
    .args(["--json", "--describe-command", "clad"])
    .output()
    .unwrap();
  let info = tabdat_bin()
    .args(["--json", "--help-topic", "clad"])
    .output()
    .unwrap();
  assert!(schema.status.success() && info.status.success());
  let v: Value = serde_json::from_slice(&schema.stdout).unwrap();
  let d = &v["data"];
  assert_eq!(d["help_topic"], "clad");
  assert_eq!(
    d["options"],
    serde_json::json!([
      {"name":"ll","required":true},{"name":"seed","required":true},
      {"name":"reps","required":false},{"name":"dropboundary","required":false}
    ])
  );
  let help: Value = serde_json::from_slice(&info.stdout).unwrap();
  let text = help["data"]["text"].as_str().unwrap();
  for term in [
    d["syntax"].as_str().unwrap(),
    "local fit",
    "median",
    "type-2",
    "bias-corrected",
  ] {
    assert!(text.contains(term), "{term}");
  }
}

#[test]
fn actual_program_preserves_sorted_source_rows_and_exposes_both_local_solutions() {
  let mut csv = None;
  for mode in ["--json", "--text"] {
    let dir = TestDir::new();
    fs::write(
      dir.path().join("mma16_seed.csv"),
      include_str!("../examples/mma16p1tobit/mma16_seed.csv"),
    )
    .unwrap();
    fs::write(
      dir.path().join("simulation.td"),
      include_str!("../examples/mma16p1tobit/simulation.td"),
    )
    .unwrap();
    fs::write(
      dir.path().join("clad.td"),
      include_str!("../examples/mma16p1tobit/clad.td").replace("reps(100)", "reps(3)"),
    )
    .unwrap();
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "clad.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let output = String::from_utf8(out.stdout).unwrap();
    let exported = fs::read_to_string(dir.path().join("mma16_clad_predictions.csv")).unwrap();
    if mode == "--text" {
      assert_eq!(Some(exported), csv);
      assert_eq!(output.matches("competing line").count(), 2);
      assert_eq!(output.matches("Removed rows above the limit").count(), 2);
      assert!(output.contains("final LAD rows = 162") && output.contains("final LAD rows = 159"));
      continue;
    }
    let fits = output
      .lines()
      .map(|l| serde_json::from_str::<Value>(l).unwrap())
      .filter(|e| e["result_type"] == "CladResult")
      .map(|e| e["data"].clone())
      .collect::<Vec<_>>();
    assert_eq!(fits.len(), 2);
    for (i, fit) in fits.iter().enumerate() {
      assert_eq!(fit["confidence_level"], 95);
      assert_eq!(fit["symmetric_df"], 2);
      assert_eq!(fit["drop_boundary"], i == 1);
      assert_eq!(fit["observation_count"], 200);
      assert_eq!(fit["censored_count"], 70);
      assert_eq!(fit["final_observation_count"], [162, 159][i]);
      assert_eq!(fit["seed"], "10101");
      assert_eq!(fit["draws"].as_array().unwrap().len(), 3);
      let loss = fit["better_pair_line"]["absolute_loss"].as_f64().unwrap();
      assert!(loss < fit["fitted"]["absolute_loss"].as_f64().unwrap());
      assert!((loss - 93050.36673694476).abs() < 1e-7);
    }
    for (left, right) in fits[0]["draws"]
      .as_array()
      .unwrap()
      .iter()
      .zip(fits[1]["draws"].as_array().unwrap())
    {
      assert_eq!(left["indices"], right["indices"]);
    }
    let mut order = vec![];
    let mut last = f64::NEG_INFINITY;
    for line in exported.lines().skip(1) {
      let cells = line.split(',').collect::<Vec<_>>();
      order.push(cells[0].parse::<usize>().unwrap());
      let number = |j: usize| cells[j].parse::<f64>().unwrap();
      assert!(number(2) > last);
      last = number(2);
      for (j, k) in [(9, 10), (11, 12)] {
        assert_eq!(number(j).max(0.0), number(k));
      }
    }
    order.sort_unstable();
    assert_eq!(order, (1..=200).collect::<Vec<_>>());
    csv = Some(exported);
  }
}
