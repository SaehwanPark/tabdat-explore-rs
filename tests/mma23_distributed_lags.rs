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

// Reuse the actual model and reporting commands. The five expensive draw
// producers have their own tests. Give each slope two copies here so the
// B−1 calculation would change if a long file were treated as independent.
fn patent_report(d: &TestDir, b: i32) -> Output {
  let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma23p1pannonlin");
  fs::write(d.path().join("patents_decade.csv"), history()).unwrap();
  for part in [
    "distributed_lags.td",
    "decade_preparation.td",
    "patent_table.td",
  ] {
    fs::copy(p.join(part), d.path().join(part)).unwrap();
  }
  for (group, names) in [
    (
      "bootstrap_matrices",
      vec![
        ("pooled_poisson", 2),
        ("conditional_fe", 5),
        ("gamma_re", 4),
        ("exchangeable_gee", 3),
      ],
    ),
    ("exponential_nls_bootstrap", vec![("exponential_nls", 1)]),
  ] {
    let mut commands = String::new();
    for (name, mult) in names {
      let (firms, column) = if name == "conditional_fe" {
        (324, "replicate_beta")
      } else {
        (346, "replicate_slope")
      };
      let count = if mult == 1 { b } else { 500 };
      writeln!(commands,"sql SELECT i AS replicate, {firms} AS firms_per_draw, j AS position, (i*{mult})::DOUBLE AS {column} FROM range(1,{}) r(i) CROSS JOIN range(1,3) p(j) into {name}_bootstrap_draws",count+1).unwrap();
    }
    fs::write(d.path().join(format!("{group}.td")), commands).unwrap();
  }
  tabdat_bin()
    .current_dir(d.path())
    .args(["--json", "-f", "patent_table.td"])
    .output()
    .unwrap()
}

#[test]
fn five_model_table_preserves_empty_cells_and_the_two_model_based_panel_ses() {
  let d = TestDir::new();
  let output = patent_report(&d, 500);
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let events: Vec<Value> = String::from_utf8_lossy(&output.stdout)
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  let tables: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "EstimateTableResult")
    .collect();
  assert_eq!(tables.len(), 2);
  let named = tables[1]["data"]["models"].as_array().unwrap();
  assert_eq!(named.len(), 8);
  let lag = events
    .iter()
    .find(|e| e["data"]["headers"][2] == "current_slope")
    .unwrap();
  let view = &events[events.len() - 2]["data"];
  let csv = fs::read_to_string(d.path().join("patent_table.csv")).unwrap();
  let lines: Vec<_> = csv.lines().collect();
  assert_eq!(lines.len(), 6);
  assert_eq!(
    lines[0],
    "method,intercept,elasticity,panel_se,bootstrap_se,usual_se,six_term_sum,n,panel_covariance"
  );
  assert_eq!(view["rows"].as_array().unwrap().len(), 5);
  let unit = (500.0_f64 * 501.0 / 12.).sqrt();
  for (i, name) in ["nls", "pool", "gee", "gamma", "fe"].iter().enumerate() {
    let a = &view["rows"][i];
    let slope = usize::from(i != 4);
    let j = (i * 2).min(7);
    let model = &named[j];
    let usual = &named[j + usize::from(i < 3)];
    assert_eq!(a[0], *name);
    assert_eq!(a[1].is_null(), i == 4);
    if i != 4 {
      assert_eq!(a[1], model["coefficients"][0]["value"]);
    }
    assert_eq!(a[2], model["coefficients"][slope]["value"]);
    assert_eq!(a[3], model["coefficients"][slope]["standard_error"]);
    near(&a[4], unit * ((i + 1) as f64));
    assert_eq!(a[5], usual["coefficients"][slope]["standard_error"]);
    assert_eq!(a[6].is_null(), i == 0);
    if i > 0 {
      assert_eq!(a[6], lag["data"]["rows"][i - 1][3]);
    }
    assert_eq!(a[7], if i == 4 { 1620 } else { 1730 });
    assert_eq!(a[8], model["covariance"]);
    let fields: Vec<_> = lines[i + 1].split(',').collect();
    assert_eq!(fields.len(), 9);
    assert_eq!(fields[0], *name);
    assert_eq!(fields[1].is_empty(), i == 4);
    assert_eq!(fields[6].is_empty(), i == 0);
    assert_eq!(fields[8], a[8].as_str().unwrap());
    for k in 1..8 {
      if !a[k].is_null() {
        near(&a[k], fields[k].parse().unwrap());
      }
    }
  }
}

#[test]
fn missing_bootstrap_fit_stops_the_patent_report_before_publication() {
  let d = TestDir::new();
  let output = patent_report(&d, 499);
  assert!(!output.status.success());
  let err: Value = serde_json::from_str(
    String::from_utf8_lossy(&output.stdout)
      .lines()
      .last()
      .unwrap(),
  )
  .unwrap();
  assert_eq!(err["error"]["type"], "ScriptError");
  assert_eq!(err["error"]["message"], "sql failed");
  assert!(d.path().join("lag_sums.csv").exists());
  assert!(!d.path().join("patent_table.csv").exists());
}
