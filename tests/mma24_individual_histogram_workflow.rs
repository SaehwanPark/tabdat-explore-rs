mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Output};

const SOURCE: &str = include_str!("fixtures/mma24_individual_descriptives/missing/input.csv");
const SVG: &str = "pharmacy_visits.svg";

fn run(dir: &TestDir, source: &str, mode: &str) -> Output {
  let input = dir.path().join("vietnam_individual.csv");
  fs::write(&input, source).unwrap();
  let result = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(
      Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/mma24p2poiscluster/individual_histogram.td"),
    )
    .output()
    .unwrap();
  assert_eq!(fs::read_to_string(input).unwrap(), source);
  result
}

#[test]
fn visits_keep_zeros_and_gaps_in_both_output_modes() {
  let dir = TestDir::new();
  let result = run(&dir, SOURCE, "--json");
  let stdout = String::from_utf8(result.stdout).unwrap();
  assert!(result.status.success(), "{stdout}");
  let rows: Vec<Value> = stdout
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert!(
    rows
      .iter()
      .all(|r| r["schema_version"] == 1 && r.get("error").is_none())
  );
  assert_eq!(rows[2]["data"]["rows"], json!([[8, 5, 5]]));
  let last = rows.last().unwrap();
  assert_eq!(last["result_type"], "HistogramArtifactResult");
  let plot = &last["data"];
  assert_eq!(plot["path"], SVG);
  assert_eq!(plot["discrete"], true);
  assert_eq!(plot["density"], true);
  assert_eq!(plot["candidate_rows"], 8);
  assert_eq!(plot["finite_rows"], 5);
  assert_eq!(plot["omitted_rows"], 3);
  let bins = plot["bins"].as_array().unwrap();
  assert_eq!(bins.len(), 6);
  assert_eq!(
    bins[0],
    json!({"lower":-0.5,"upper":0.5,"count":1,"density":0.2})
  );
  assert_eq!(
    bins[4],
    json!({"lower":3.5,"upper":4.5,"count":0,"density":0.0})
  );
  let curve = &plot["kernel_density"];
  assert_eq!(curve["kernel"], "epanechnikov");
  // Independent R calculation on the five available visits 0,1,2,3,5.
  assert!((curve["bandwidth"].as_f64().unwrap() - 0.9670892473090081).abs() < 2e-14);
  let points = curve["points"].as_array().unwrap();
  assert_eq!(points.len(), 517);
  assert_eq!(points[43]["x"], 0.0);
  assert!((points[43]["density"].as_f64().unwrap() - 0.13392837367297777).abs() < 2e-14);
  let svg = fs::read_to_string(dir.path().join(SVG)).unwrap();
  assert!(svg.contains("pharmacy visits"));
  assert!(svg.contains("Value 4 · Count 0 · 0.0000%"));
  let other = TestDir::new();
  let readable = run(&other, SOURCE, "--text");
  let text = String::from_utf8(readable.stdout).unwrap();
  assert!(readable.status.success(), "{text}");
  assert!(text.contains("5 finite of 8 candidate rows, 3 omitted"));
  assert!(text.contains("Epanechnikov density with bandwidth"));
  assert_eq!(fs::read_to_string(other.path().join(SVG)).unwrap(), svg);
}

#[test]
fn bad_source_and_occupied_visit_plot_leave_inputs_and_files_unchanged() {
  for data in [
    "1,0\n1,1\n",
    "1,0\n0,1\n",
    "1,0\n2,-1\n",
    "1,0\n2,0.5\n",
    "1,0\n2,0\n",
    "1,\n2,\n",
    "1,0\n2,512\n",
  ] {
    let dir = TestDir::new();
    let input = format!("source_row,pharvis\n{data}");
    assert!(!run(&dir, &input, "--json").status.success(), "{input}");
    assert!(!dir.path().join(SVG).exists());
  }
  let dir = TestDir::new();
  fs::write(dir.path().join(SVG), "earlier plot").unwrap();
  assert!(!run(&dir, SOURCE, "--json").status.success());
  assert_eq!(
    fs::read_to_string(dir.path().join(SVG)).unwrap(),
    "earlier plot"
  );
}
