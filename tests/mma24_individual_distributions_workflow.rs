mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Output};

const SOURCE: &str = include_str!("fixtures/mma24_individual_descriptives/missing/input.csv");
const FILES: [(&str, &str); 4] = [
  (
    "log_quantiles.csv",
    include_str!("fixtures/mma24_individual_distributions/log_quantiles.csv"),
  ),
  (
    "log_moments.csv",
    include_str!("fixtures/mma24_individual_distributions/log_moments.csv"),
  ),
  (
    "log_extremes.csv",
    include_str!("fixtures/mma24_individual_distributions/log_extremes.csv"),
  ),
  (
    "visit_frequencies.csv",
    include_str!("fixtures/mma24_individual_distributions/visit_frequencies.csv"),
  ),
];

fn run(dir: &TestDir, input: &str, mode: &str) -> Output {
  let path = dir.path().join("vietnam_individual.csv");
  fs::write(&path, input).unwrap();
  let result = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(
      Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/mma24p2poiscluster/individual_distributions.td"),
    )
    .output()
    .unwrap();
  assert_eq!(fs::read_to_string(path).unwrap(), input);
  result
}

fn data(output: Output) -> Vec<Value> {
  let text = String::from_utf8(output.stdout).unwrap();
  assert!(
    output.status.success(),
    "{text}\n{}",
    String::from_utf8_lossy(&output.stderr)
  );
  text
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect()
}

fn close(a: f64, b: f64) {
  assert!(a.is_finite() && (a - b).abs() < 1e-12, "{a} vs {b}");
}

#[test]
fn independent_marginal_samples_quantiles_moments_and_frequencies_match_base_r() {
  let dir = TestDir::new();
  let rows = data(run(&dir, SOURCE, "--json"));
  let one = |kind: &str| &rows.iter().find(|r| r["result_type"] == kind).unwrap()["data"];
  assert_eq!(one("TableResult")["rows"], json!([[8, 7, 5]]));
  let detail = one("SummarizeDetailResult");
  assert_eq!(detail["quantile_method"], "linear_type_7");
  assert_eq!(detail["rows"][0]["summary"]["count"], 7);
  let tab = one("TabulateResult");
  assert_eq!(tab["rows"].as_array().unwrap().len(), 5);
  assert_eq!(tab["rows"][4], json!([5, 1, 20.0]));
  let previews: Vec<_> = rows
    .iter()
    .filter(|r| r["result_type"] == "PreviewResult")
    .map(|r| &r["data"]["rows"])
    .collect();
  assert_eq!(previews.len(), 4);
  assert_eq!(
    rows.last().unwrap()["data"]["table_name"],
    "distribution_source"
  );
  assert_eq!(rows.last().unwrap()["data"]["dataset"]["row_count"], 8);
  let other = TestDir::new();
  let mut input = SOURCE.lines();
  let reversed = format!(
    "{}\n{}\n",
    input.next().unwrap(),
    input.rev().collect::<Vec<_>>().join("\n")
  );
  let text = run(&other, &reversed, "--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  for (i, (name, reference)) in FILES.iter().enumerate() {
    let export = fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(fs::read_to_string(other.path().join(name)).unwrap(), export);
    assert_eq!(export.lines().next(), reference.lines().next());
    assert_eq!(export.lines().count(), reference.lines().count());
    assert_eq!(
      previews[i].as_array().unwrap().len(),
      reference.lines().count() - 1
    );
    for (j, (line, expected)) in export.lines().zip(reference.lines()).skip(1).enumerate() {
      let values: Vec<_> = line.split(',').collect();
      let targets: Vec<_> = expected.split(',').collect();
      assert_eq!(values.len(), targets.len());
      for (k, target) in targets.iter().enumerate() {
        let target = target.parse().unwrap();
        close(values[k].parse().unwrap(), target);
        close(previews[i][j][k].as_f64().unwrap(), target);
        if i == 0 && k == 2 {
          close(
            detail["rows"][0]["percentiles"][j]["value"]
              .as_f64()
              .unwrap(),
            target,
          );
        }
      }
    }
  }
}

#[test]
fn exact_jump_averaging_and_undefined_shapes_keep_their_meaning() {
  let dir = TestDir::new();
  let rows = data(run(
    &dir,
    "source_row,lnhhexp,pharvis\n8,1,\n7,3,\n5,7,\n4,13,\n2,,0\n1,,0\n",
    "--json",
  ));
  let previews: Vec<_> = rows
    .iter()
    .filter(|r| r["result_type"] == "PreviewResult")
    .map(|r| &r["data"]["rows"])
    .collect();
  assert_eq!(previews[0][3], json!([25, 2.0, 2.5]));
  assert_eq!(previews[0][4], json!([50, 5.0, 5.0]));
  assert_eq!(previews[3], &json!([[0, 2, 100.0, 2, 100.0, 2]]));
  for (n, body) in [(1, "1,2,3\n"), (2, "2,2,3\n1,2,3\n")] {
    let d = TestDir::new();
    let rows = data(run(
      &d,
      &format!("source_row,lnhhexp,pharvis\n{body}"),
      "--json",
    ));
    let outputs: Vec<_> = rows
      .iter()
      .filter(|r| r["result_type"] == "PreviewResult")
      .map(|r| &r["data"]["rows"])
      .collect();
    let m = &outputs[1][0];
    assert_eq!(m[0], n);
    assert_eq!(m[3].is_null(), n == 1);
    assert_eq!(m[4].is_null(), n == 1);
    assert!(m[5].is_null() && m[6].is_null());
    assert_eq!(outputs[2].as_array().unwrap().len(), n);
    assert_eq!(outputs[2][0][1], 1);
    assert_eq!(outputs[2][0][3], 1);
  }
}

#[test]
fn bad_keys_measurements_counts_and_existing_targets_stop_in_script_order() {
  for body in [
    "1,1,0\n1,2,1\n",
    "0,1,0\n",
    "1,NaN,1\n",
    "1,inf,0\n",
    "1,x,0\n",
    "1,1,-1\n",
    "1,1,1.5\n",
    "1,,0\n",
    "1,1,\n",
    "1,1,9007199254740992\n",
  ] {
    let d = TestDir::new();
    let result = run(&d, &format!("source_row,lnhhexp,pharvis\n{body}"), "--json");
    assert!(!result.status.success(), "{body}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("ScriptError"));
    for (name, _) in FILES {
      assert!(!d.path().join(name).exists());
    }
  }
  for (i, (existing, _)) in FILES.iter().enumerate() {
    let d = TestDir::new();
    fs::write(d.path().join(existing), "preserved").unwrap();
    assert!(!run(&d, SOURCE, "--json").status.success());
    assert_eq!(
      fs::read_to_string(d.path().join(existing)).unwrap(),
      "preserved"
    );
    for (j, (name, _)) in FILES.iter().enumerate() {
      assert_eq!(d.path().join(name).exists(), j <= i);
    }
  }
}
