mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path};

const GENERATE: &str = include_str!("../examples/mma27p1milinear/normal_mi.td");
const POOL: &str = include_str!("../examples/mma27p1milinear/barnard_rubin_pooling.td");
const SOURCE: &str = "source_row,y,x1,x2\n\
4,3,1,1\n2,1,2,0\n1,0,0,1\n3,2,0,3\n5,4,3,5\n\
9007199254740992,5,,2\n9007199254740993,6,2,\n9007199254740994,7,,\n";

fn run(dir: &Path, script: &str, mode: &str) -> String {
  fs::write(dir.join("test.td"), script).unwrap();
  let output = tabdat_bin()
    .current_dir(dir)
    .args([mode, "-f", "test.td"])
    .output()
    .unwrap();
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8(output.stdout).unwrap()
}

#[test]
fn shipped_script_stacks_sorted_exact_keys_and_pools_the_fits() {
  let d = TestDir::new();
  let path = d.path();
  fs::write(path.join("missing.csv"), SOURCE).unwrap();
  let output = run(path, &format!("{GENERATE}\n{POOL}"), "--json");
  let events: Vec<Value> = output
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let generation = &events
    .iter()
    .find(|event| event["result_type"] == "GaussianImputationResult")
    .unwrap()["data"];
  assert_eq!(generation["seed"], "1401");
  assert_eq!(generation["complete_cases"], 5);
  assert_eq!(generation["missing_first_predictor"], 2);
  assert_eq!(generation["missing_second_predictor"], 2);
  assert_eq!(generation["missing_both_predictors"], 1);
  assert_eq!(generation["sweeps"], 9501);
  assert_eq!(generation["completed"]["row_count"], 80);
  assert_eq!(generation["estimates"]["row_count"], 30);
  assert_eq!(generation["completed"]["columns"][1]["data_type"], "BIGINT");

  let completed = fs::read_to_string(path.join("completed.csv")).unwrap();
  let estimates = fs::read_to_string(path.join("estimates.csv")).unwrap();
  let pooled = fs::read_to_string(path.join("barnard_rubin_marginal_report.csv")).unwrap();
  for (index, line) in completed.lines().skip(1).enumerate() {
    let fields: Vec<_> = line.split(',').collect();
    let keys = [
      1,
      2,
      3,
      4,
      5,
      9_007_199_254_740_992,
      9_007_199_254_740_993,
      9_007_199_254_740_994,
    ];
    assert_eq!(fields[0].parse::<usize>().unwrap(), index / 8 + 1);
    assert_eq!(fields[1].parse::<u64>().unwrap(), keys[index % 8]);
    assert_eq!(fields[2].parse::<f64>().unwrap(), (index % 8) as f64);
    assert!(
      fields[3..]
        .iter()
        .all(|field| field.parse::<f64>().unwrap().is_finite())
    );
  }
  assert_eq!(completed.lines().count(), 81);
  assert_eq!(estimates.lines().count(), 31);
  assert!(estimates.lines().skip(1).all(|line| line.ends_with(",5")));
  assert_eq!(pooled.lines().count(), 4);

  let text_dir = TestDir::new();
  let text = text_dir.path();
  fs::write(text.join("missing.csv"), SOURCE).unwrap();
  let text_output = run(text, &format!("{GENERATE}\n{POOL}"), "--text");
  assert!(text_output.contains("Generated 10 joint-normal imputations"));
  assert_eq!(
    fs::read_to_string(text.join("completed.csv")).unwrap(),
    completed
  );
  assert_eq!(
    fs::read_to_string(text.join("estimates.csv")).unwrap(),
    estimates
  );
  assert_eq!(
    fs::read_to_string(text.join("barnard_rubin_marginal_report.csv")).unwrap(),
    pooled
  );
  assert_eq!(
    fs::read_to_string(path.join("missing.csv")).unwrap(),
    SOURCE
  );
}
