mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fmt::Write as _, fs, path::PathBuf, process::Output};

fn history() -> String {
  let mut rows = "id,year,cusip,ardssic,scisect,logk,sumpat,logr,pat\n".to_owned();
  for i in 1..=346 {
    for y in 0..10 {
      let x = f64::from(i % 10) / 10. + f64::from(i * 19 + y * y * 43 + i * y * 13).sin() * 0.4;
      let count = if i <= 22 {
        0
      } else {
        1 + (i % 10) * (i % 10) / 3 + (i * 31 + y * y * 7) % 5
      };
      writeln!(
        rows,
        "{i},{},{},11,1,1,0,{x:.7},{count}",
        1970 + y,
        1000 + i
      )
      .unwrap();
    }
  }
  rows
}
fn run(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f"])
    .arg(
      PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/mma23p1pannonlin/distributed_lags.td"),
    )
    .output()
    .unwrap()
}
fn near(v: &Value, b: f64) {
  let a = v.as_f64().unwrap();
  assert!((a - b).abs() < 1e-9 * (1. + b.abs()), "{a} vs {b}");
}

#[test]
fn six_period_elasticity_and_five_lag_exclusions_match_independent_r() {
  // distributed_lags.R, including firm scores and the full RE covariance.
  let d = TestDir::new();
  let input = history();
  fs::write(d.path().join("patents_decade.csv"), &input).unwrap();
  let out = run(&d, "--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let events: Vec<Value> = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert!(
    events
      .iter()
      .all(|e| e["schema_version"] == 1 && e.get("error").is_none())
  );
  let all = |kind: &str| {
    events
      .iter()
      .filter(|e| e["result_type"] == kind)
      .map(|e| &e["data"])
      .collect::<Vec<_>>()
  };
  let (sums, tests, tables) = (
    all("LincomResult"),
    all("TestResult"),
    all("EstimateTableResult"),
  );
  assert_eq!((sums.len(), tests.len(), tables.len()), (4, 4, 1));
  let models = tables[0]["models"].as_array().unwrap();
  assert_eq!(models.len(), 4);
  for (i, (name, b, se, w)) in [
    (
      "dl_pool",
      2.15789721510261,
      0.0584180096359182,
      1241.41744012339,
    ),
    (
      "dl_gee",
      0.325803178372377,
      0.0460557810448032,
      49.9833818209055,
    ),
    (
      "dl_gamma",
      1.16765260661873,
      0.10552189488577,
      115.287293507985,
    ),
    (
      "dl_fe",
      -0.00613592247735069,
      0.12373467115486,
      0.0103227689538139,
    ),
  ]
  .into_iter()
  .enumerate()
  {
    assert_eq!(models[i]["name"], name);
    let start = if i == 3 { 110 } else { 0 };
    assert_eq!(
      models[i]["sample"]["retained_indices"],
      serde_json::json!((start..1730).collect::<Vec<_>>())
    );
    near(&sums[i]["estimate"], b);
    near(&sums[i]["standard_error"], se);
    near(&sums[i]["statistic"], b / se);
    assert!(sums[i]["df_residual"].is_null());
    let t = tests[i];
    assert!(t["is_chi2"] == true && t["df"] == 5 && t["df_residual"].is_null());
    near(&t["statistic"], w);
    assert_eq!(t["constraints"][0], "logrl1 = 0");
    assert_eq!(t["constraints"][4], "logrl5 = 0");
  }
  let files = [
    "patents_decade_prepared.csv",
    "patents_decade_analysis.csv",
    "lag_predictions.csv",
    "lag_sums.csv",
  ];
  let outputs = files.map(|f| fs::read_to_string(d.path().join(f)).unwrap());
  let predicted: Vec<_> = outputs[2].lines().skip(1).collect();
  assert_eq!(predicted.len(), 1730);
  let raw: Vec<_> = input.lines().skip(1).collect();
  for (i, line) in predicted.iter().enumerate() {
    assert_eq!(line.ends_with(','), i < 110);
    let cells = line.split(',').collect::<Vec<_>>();
    let source = raw[i / 5 * 10 + i % 5].split(',').nth(7).unwrap();
    assert_eq!(
      cells[8].parse::<f64>().unwrap(),
      source.parse::<f64>().unwrap()
    );
  }
  assert_eq!(outputs[3].lines().count(), 5);
  for f in files {
    fs::remove_file(d.path().join(f)).unwrap();
  }
  let text = run(&d, "--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  let reports = String::from_utf8_lossy(&text.stdout);
  assert_eq!(reports.matches("chi-square(5) = ").count(), 4);
  assert!(reports.contains("dl_pool\tdl_gee\tdl_gamma\tdl_fe"));
  for (f, output) in files.iter().zip(&outputs) {
    assert_eq!(&fs::read_to_string(d.path().join(f)).unwrap(), output);
  }
  assert_eq!(
    fs::read_to_string(d.path().join("patents_decade.csv")).unwrap(),
    input
  );
}

#[test]
fn lag_history_and_existing_outputs_are_protected() {
  let d = TestDir::new();
  let input = history();
  let path = d.path().join("patents_decade.csv");
  fs::write(
    &path,
    input.lines().take(3451).collect::<Vec<_>>().join("\n"),
  )
  .unwrap();
  let out = run(&d, "--json");
  assert!(!out.status.success());
  let failed: Value =
    serde_json::from_str(String::from_utf8_lossy(&out.stdout).lines().last().unwrap()).unwrap();
  assert_eq!(failed["error"]["type"], "ScriptError");
  assert_eq!(failed["error"]["message"], "sql failed");
  assert_eq!(failed["error"]["line"], 3);
  assert!(d.path().join("patents_decade_analysis.csv").exists());
  assert!(!d.path().join("lag_predictions.csv").exists());
  let d = TestDir::new();
  fs::write(d.path().join("patents_decade.csv"), input).unwrap();
  let protected = d.path().join("lag_predictions.csv");
  fs::write(&protected, "owned\n").unwrap();
  let out = run(&d, "--text");
  assert!(!out.status.success());
  assert!(String::from_utf8_lossy(&out.stderr).contains("export target already exists"));
  assert_eq!(fs::read_to_string(protected).unwrap(), "owned\n");
  assert!(!d.path().join("lag_sums.csv").exists());
}
