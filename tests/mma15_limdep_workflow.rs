mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Output};

fn source() -> String {
  let mut csv = "source_row,mode,price,crate,dbeach,dpier,dprivate,dcharter,pbeach,ppier,pprivate,pcharter,qbeach,qpier,qprivate,qcharter,income\n".to_string();
  // Every mode occurs at every income. Reverse the source IDs to check the
  // distinction between fit-time positions and sorted output rows.
  for i in (1..=1182).rev() {
    let group = (i / 30) % 5;
    let code = match i % 30 {
      n if n < 3 + group => 0,
      n if n < 9 + group => 1,
      n if n < 17 + group * 2 => 2,
      _ => 3,
    };
    let mut d = [0; 4];
    d[code] = 1;
    csv.push_str(&format!(
      "{i},{},{}0,0.{},{},{},{},{},10,20,30,40,0.1,0.2,0.3,0.4,{}\n",
      code + 1,
      code + 1,
      code + 1,
      d[0],
      d[1],
      d[2],
      d[3],
      1000 * (group + 1)
    ));
  }
  csv
}

fn run(dir: &TestDir, csv: &str, mode: &str) -> Output {
  fs::write(dir.path().join("Nldata.csv"), csv).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma15p1mnl/limdep.td"))
    .output()
    .unwrap()
}

#[test]
fn fishing_zero_based_mnl_separates_nulls_and_classifies_all_rows() {
  let source = source();
  let dir = TestDir::new();
  let output = run(&dir, &source, "--json");
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(
    output.status.success(),
    "{stdout}\n{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let rows: Vec<Value> = stdout
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  let data = |kind: &str| {
    rows
      .iter()
      .filter(|r| r["result_type"] == kind)
      .map(|r| &r["data"])
      .collect::<Vec<_>>()
  };
  assert_eq!(
    data("SummarizeResult")[0]["rows"].as_array().unwrap().len(),
    16
  );
  let fits = data("MultinomialLogitResult");
  assert_eq!(fits.len(), 2);
  assert_eq!(
    fits[0]["null_model"],
    "intercept_only_estimated_category_shares"
  );
  assert_eq!(fits[0]["likelihood_ratio_df"], 3);
  assert_eq!(
    fits[1]["null_model"],
    "equal_probabilities_all_coefficients_zero"
  );
  assert_eq!(fits[1]["likelihood_ratio_df"], 6);
  for fit in &fits {
    assert_eq!(fit["base_outcome"], 0);
    assert_eq!(fit["category_levels"], json!([0, 1, 2, 3]));
    assert_eq!(
      fit["sample"]["retained_indices"],
      json!((0..1182).collect::<Vec<_>>())
    );
  }
  let margins = data("MultinomialEffectsAtMeansResult");
  assert_eq!(margins.len(), 2);
  for j in 0..4 {
    for key in ["value", "standard_error"] {
      let v = margins[0]["effects"][j][key].as_f64().unwrap();
      let explicit = margins[1]["effects"][2 * j + 1][key].as_f64().unwrap();
      assert!((v - explicit).abs() < 1e-10);
    }
    assert_eq!(margins[1]["effects"][2 * j]["name"], "one");
  }
  let preds = fs::read_to_string(dir.path().join("limdep_predictions.csv")).unwrap();
  assert_eq!(preds.lines().count(), 1183);
  let mut counts = [[0; 5]; 5];
  for (i, line) in preds.lines().skip(1).enumerate() {
    let v: Vec<f64> = line.split(',').map(|s| s.parse().unwrap()).collect();
    assert_eq!(v[0], (i + 1) as f64);
    assert_eq!(v[1] - 1., v[18]);
    let probs = &v[19..23];
    assert!((probs.iter().sum::<f64>() - 1.).abs() < 1e-12);
    let pred = probs
      .iter()
      .position(|p| probs.iter().all(|other| p >= other))
      .unwrap();
    assert_eq!(v[24], pred as f64);
    for a in [v[18] as usize, 4] {
      for b in [pred, 4] {
        counts[a][b] += 1;
      }
    }
  }
  let table = fs::read_to_string(dir.path().join("limdep_classification.csv")).unwrap();
  assert_eq!(table.lines().count(), 6);
  for (i, line) in table.lines().skip(1).enumerate() {
    let v: Vec<i32> = line.split(',').map(|s| s.parse().unwrap()).collect();
    assert_eq!(v[0], i as i32);
    assert_eq!(v[1..], counts[i]);
  }
  let text = TestDir::new();
  let result = run(&text, &source, "--text");
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );
  for name in ["limdep_predictions.csv", "limdep_classification.csv"] {
    assert_eq!(
      fs::read(dir.path().join(name)).unwrap(),
      fs::read(text.path().join(name)).unwrap()
    );
  }
}

#[test]
fn fishing_source_inconsistencies_and_existing_exports_stop_publication() {
  let source = source();
  for invalid in [
    source.replacen(",10,20,30,40,", ",1,2,3,4,", 1),
    source.replacen(",10,0.1,1,0,0,0,", ",10,0.1,0,0,0,0,", 1),
    source.replacen(",1000\n", ",\n", 1),
    source.lines().take(1182).collect::<Vec<_>>().join("\n"),
  ] {
    assert_ne!(invalid, source);
    let dir = TestDir::new();
    let result = run(&dir, &invalid, "--json");
    assert!(!result.status.success());
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(!stdout.contains("MultinomialLogitResult"));
    assert!(stdout.contains("ScriptError"));
    assert!(!dir.path().join("limdep_predictions.csv").exists());
    assert!(!dir.path().join("limdep_classification.csv").exists());
  }
  let dir = TestDir::new();
  let path = dir.path().join("limdep_predictions.csv");
  fs::write(&path, "keep").unwrap();
  assert!(!run(&dir, &source, "--json").status.success());
  assert_eq!(fs::read_to_string(path).unwrap(), "keep");
  assert!(!dir.path().join("limdep_classification.csv").exists());
}
