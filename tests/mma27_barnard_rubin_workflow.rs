mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path, process::Output};

const SCRIPT: &str = include_str!("../examples/mma27p1milinear/barnard_rubin_pooling.td");
const EXPORT: &str = "barnard_rubin_marginal_report.csv";
const INPUT: &str = "imputation,parameter,estimate,standard_error,complete_df\n\
2,x2missing,0.5,0.4,3\n\
1,intercept,-1,0.1,3\n\
2,x1missing,2,0.9,3\n\
2,intercept,1,0.1,3\n\
1,x2missing,0.5,0.3,3\n\
1,x1missing,1,0.8,3\n";

// Base R 4.6.2 via barnard_rubin_reference.R on INPUT in the recorded row order.
const REFERENCE: &str = include_str!("fixtures/mma27_rubin/barnard_small_report.csv");

fn run(dir: &Path, script: &str, mode: &str) -> Output {
  fs::write(dir.join("script.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir)
    .args([mode, "-f", "script.td"])
    .output()
    .unwrap()
}

fn events(output: Output) -> Vec<Value> {
  assert!(
    output.status.success(),
    "stdout: {}\nstderr: {}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}

fn check_value(value: f64, expected: f64, field: &str) {
  let tolerance = match field {
    "imputations" | "complete_df" => 0.0,
    "p_value" => 1e-8 * expected.abs(),
    _ => 1e-9 * expected.abs().max(1.0),
  };
  assert!(
    (value - expected).abs() <= tolerance,
    "{field}: {value} vs {expected} at tolerance {tolerance}"
  );
}

#[test]
fn adjusted_df_and_intervals_match_r_across_both_output_modes() {
  let dir = TestDir::new();
  let path = dir.path();
  fs::write(path.join("estimates.csv"), INPUT).unwrap();
  let events = events(run(path, SCRIPT, "--json"));
  let mut reference_lines = REFERENCE.lines();
  let split = |line: &str| {
    line
      .split(',')
      .map(|value| value.trim_matches('"').to_owned())
      .collect::<Vec<_>>()
  };
  let headers = split(reference_lines.next().unwrap());
  let report = &events
    .iter()
    .find(|event| event["data"]["headers"] == serde_json::json!(headers))
    .unwrap()["data"];
  let csv = fs::read_to_string(path.join(EXPORT)).unwrap();
  let mut csv_lines = csv.lines();
  assert_eq!(split(csv_lines.next().unwrap()), headers);
  let csv_rows: Vec<_> = csv_lines.map(split).collect();
  let json_rows = report["rows"].as_array().unwrap();
  assert_eq!(csv_rows.len(), 3);
  assert_eq!(json_rows.len(), 3);
  for (index, line) in reference_lines.enumerate() {
    let expected = split(line);
    let row = &csv_rows[index];
    let json = json_rows[index].as_array().unwrap();
    assert_eq!(row.len(), headers.len());
    assert_eq!(json.len(), headers.len());
    for (j, field) in headers.iter().enumerate() {
      if matches!(field.as_str(), "parameter" | "reference") {
        assert_eq!(row[j], expected[j]);
        assert_eq!(json[j].as_str().unwrap(), expected[j]);
      } else {
        let want = expected[j].parse().unwrap();
        check_value(row[j].parse().unwrap(), want, field);
        check_value(json[j].as_f64().unwrap(), want, field);
      }
    }
  }
  let status = &events
    .iter()
    .find(|event| event["result_type"] == "StatusResult")
    .unwrap()["data"];
  assert_eq!(status["active_table_name"], "barnard_rubin_marginal_report");
  assert!(status["estimation_family"].is_null());

  fs::remove_file(path.join(EXPORT)).unwrap();
  let text = run(path, SCRIPT, "--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  assert!(
    String::from_utf8(text.stdout)
      .unwrap()
      .contains("common supplied residual DF")
  );
  assert_eq!(fs::read_to_string(path.join(EXPORT)).unwrap(), csv);
  assert_eq!(
    fs::read_to_string(path.join("estimates.csv")).unwrap(),
    INPUT
  );
}

#[test]
fn invalid_inputs_stop_before_report_and_existing_export_is_preserved() {
  let cases = [
    INPUT.replace(",3\n", ",3.0\n"),
    INPUT.replacen(",3\n", ",4\n", 1),
    INPUT.replace(",3\n", ",0\n"),
    INPUT.replace(",3\n", ",1000001\n"),
    INPUT.replacen(",3\n", ",\n", 1),
    INPUT.replace("1,x1missing,1,0.8,3\n", ""),
    format!("{INPUT}1,intercept,-1,0.1,3\n"),
    INPUT.replace("1,x1missing", "1.0,x1missing"),
    INPUT.replace("2,intercept", "3,intercept"),
    INPUT.replace("x2missing", "unexpected"),
    INPUT.replace("-1,0.1", "NaN,0.1"),
    INPUT.replace("-1,0.1", "-1,0"),
    // A positive adjusted DF can imply an interval outside the finite DOUBLE range.
    INPUT
      .replace("intercept,-1,0.1", "intercept,-1,0.01")
      .replace("intercept,1,0.1", "intercept,1,0.01"),
  ];
  for (index, source) in cases.iter().enumerate() {
    let dir = TestDir::new();
    let path = dir.path();
    fs::write(path.join("estimates.csv"), source).unwrap();
    let output = run(path, SCRIPT, "--json");
    assert!(!output.status.success(), "admitted case {index}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("barnard_rubin_student_t"));
    assert!(!path.join(EXPORT).exists());
    assert_eq!(
      fs::read_to_string(path.join("estimates.csv")).unwrap(),
      *source
    );
  }

  let dir = TestDir::new();
  let path = dir.path();
  fs::write(path.join("estimates.csv"), INPUT).unwrap();
  fs::write(path.join(EXPORT), "owner\n").unwrap();
  assert!(!run(path, SCRIPT, "--json").status.success());
  assert_eq!(fs::read_to_string(path.join(EXPORT)).unwrap(), "owner\n");
  assert_eq!(
    fs::read_to_string(path.join("estimates.csv")).unwrap(),
    INPUT
  );
}

#[test]
fn pooling_preserves_the_previous_linear_fit() {
  let dir = TestDir::new();
  let path = dir.path();
  fs::write(path.join("estimates.csv"), INPUT).unwrap();
  fs::write(
    path.join("seed.csv"),
    "y,x\n1,1\n2.2,2\n3.1,3\n4.4,4\n5.2,5\n",
  )
  .unwrap();
  let script = format!(
    "use seed.csv\nregress y x\n{SCRIPT}\nuse seed.csv\npredict still_fit, xb\nexport retained.csv\n"
  );
  let events = events(run(path, &script, "--json"));
  let status = &events
    .iter()
    .find(|event| event["result_type"] == "StatusResult")
    .unwrap()["data"];
  assert_eq!(
    status["linear_model"]["predictors"],
    serde_json::json!(["x"])
  );
  let fit = &events
    .iter()
    .find(|event| event["result_type"] == "RegressionResult")
    .unwrap()["data"];
  let a = fit["coefficients"][0]["value"].as_f64().unwrap();
  let b = fit["coefficients"][1]["value"].as_f64().unwrap();
  let csv = fs::read_to_string(path.join("retained.csv")).unwrap();
  for line in csv.lines().skip(1) {
    let values: Vec<f64> = line
      .split(',')
      .map(|field| field.parse().unwrap())
      .collect();
    assert!((values[2] - (a + b * values[1])).abs() < 1e-12);
  }
}
