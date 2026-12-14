use serde_json::Value;
use std::process::Command;

const DATA: &str = "use tests/fixtures/heckman_script_data.csv";

fn cli(args: &[&str]) -> String {
  let out = Command::new(env!("CARGO_BIN_EXE_tabdat-explore-rs"))
    .args(args)
    .output()
    .unwrap();
  assert!(out.status.success(), "{out:?}");
  String::from_utf8(out.stdout).unwrap()
}

#[test]
fn alias_schema_and_json_matrix_respect_listwise_filter_and_nulls() {
  for name in ["corr", "correlate"] {
    let schema: Value =
      serde_json::from_str(&cli(&["--json", "--describe-command", name])).unwrap();
    assert_eq!(
      schema["data"]["syntax"],
      format!("{name} varlist [if expr] [, covariance]")
    );
    assert_eq!(
      schema["data"]["options"],
      serde_json::json!([{"name":"covariance","required":false}])
    );
    assert!(cli(&["--json", "--help-topic", name]).contains("same rows"));
  }
  let text = cli(&[
    "--json",
    "-c",
    DATA,
    "-c",
    "corr lnwage ytrunc dy",
    "-c",
    "correlate lnwage ytrunc dy if dy == 1, covariance",
  ]);
  let out: Vec<Value> = text
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(out.len(), 3);
  for e in &out[1..] {
    assert_eq!(e["schema_version"], 1);
    assert_eq!(e["result_type"], "CorrelateResult");
    let d = &e["data"];
    assert_eq!(
      d["variables"],
      serde_json::json!(["lnwage", "ytrunc", "dy"])
    );
    assert_eq!(d["total_rows"], 24);
    assert_eq!(d["observation_count"], 12);
    assert_eq!(d["degrees_of_freedom"], 11);
    assert_eq!(d["matrix"][0][1], d["matrix"][1][0]);
  }
  let r = &out[1]["data"];
  let c = &out[2]["data"];
  assert_eq!(r["covariance"], false);
  assert_eq!(r["eligible_rows"], 24);
  assert_eq!(r["excluded_incomplete"], 12);
  assert_eq!(r["matrix"][2], serde_json::json!([null, null, null]));
  assert_eq!(c["covariance"], true);
  assert_eq!(c["eligible_rows"], 12);
  assert_eq!(c["excluded_incomplete"], 0);
  assert_eq!(c["matrix"][2], serde_json::json!([0., 0., 0.]));
  // R cor and cov on na.omit(read.csv("tests/fixtures/heckman_script_data.csv")).
  assert!((r["matrix"][0][1].as_f64().unwrap() - 0.8220074274595549).abs() < 1e-14);
  assert!((c["matrix"][0][1].as_f64().unwrap() - 1.0867278271794372).abs() < 1e-14);
}

#[test]
fn lower_triangle_pages_include_every_row_and_readable_failure() {
  let text = cli(&[
    "--text",
    "-c",
    DATA,
    "-c",
    "correlate lnwage ytrunc dy e ystar ycens source_row",
  ]);
  assert!(
    text.contains("Pearson correlation  N = 12  df = 11  eligible = 24 of 24  incomplete = 12")
  );
  assert!(text.contains("0.8220"));
  assert_eq!(
    text
      .lines()
      .filter(|line| line.starts_with("source_row "))
      .count(),
    2
  );
  assert!(
    text
      .lines()
      .any(|line| line.split_whitespace().eq(["dy", ".", ".", "."]))
  );
  let failed = Command::new(env!("CARGO_BIN_EXE_tabdat-explore-rs"))
    .args([
      "--json",
      "-c",
      DATA,
      "-c",
      "corr ystar e if source_row < 2",
      "-c",
      "count",
    ])
    .output()
    .unwrap();
  assert!(!failed.status.success());
  let text = String::from_utf8(failed.stdout).unwrap();
  assert_eq!(text.lines().count(), 2);
  assert!(text.contains("at least two complete rows"));
}

#[test]
fn condition_discovery_design_provenance_and_deficiency_are_visible() {
  let schema: Value =
    serde_json::from_str(&cli(&["--json", "--describe-command", "condition"])).unwrap();
  assert_eq!(
    schema["data"]["syntax"],
    "condition varlist [if expr] [, noconstant]"
  );
  assert_eq!(
    schema["data"]["options"],
    serde_json::json!([{"name":"noconstant","required":false}])
  );
  assert!(cli(&["--json", "--describe-command", "estat"]).contains("estat condition"));
  assert!(cli(&["--json", "--help-topic", "condition"]).contains("variance shares"));
  let args = [
    "-c",
    DATA,
    "-c",
    "condition lnwage dy if dy == 1",
    "-c",
    "regress ytrunc lnwage",
    "-c",
    "estat condition",
  ];
  let events = cli(&[&["--json"][..], &args].concat());
  let results = events
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(results.len(), 4);
  for i in [1, 3] {
    assert_eq!(results[i]["schema_version"], 1);
    assert_eq!(results[i]["result_type"], "ConditionResult");
    let d = &results[i]["data"];
    assert_eq!(d["observation_count"], 12);
    assert_eq!(d["rank"], 2);
    assert_eq!(d["retained_indices"].as_array().unwrap().len(), 12);
  }
  let d = &results[1]["data"];
  assert_eq!(d["source"], "current");
  assert_eq!(d["condition_number"], Value::Null);
  assert_eq!(d["condition_indices"][2], Value::Null);
  assert_eq!(d["variance_proportions"], Value::Null);
  let r = &results[3]["data"];
  assert_eq!(r["source"], "retained");
  assert_eq!(r["estimator"], "ols");
  assert_eq!(
    r["parameter_names"],
    serde_json::json!(["intercept", "lnwage"])
  );
  assert!(r["condition_number"].as_f64().unwrap() >= 1.);
  assert_eq!(r["retained_indices"], d["retained_indices"]);
  let text = cli(&[&["--text"][..], &args].concat());
  for part in [
    "Condition indices  current design",
    "rank = 2 of 3",
    "Condition number undefined",
    "Condition indices  retained design  ols",
    "Condition number =",
  ] {
    assert!(text.contains(part), "{part} in {text}");
  }
}

#[test]
fn distribution_tests_show_sample_and_reference_in_json_and_text() {
  for (name, options) in [
    ("hettest", vec!["rhs", "iid", "fstat"]),
    ("sktest", vec!["noadjust"]),
  ] {
    let schema: Value =
      serde_json::from_str(&cli(&["--json", "--describe-command", name])).unwrap();
    assert_eq!(schema["data"]["help_topic"], name);
    let flags = schema["data"]["options"].as_array().unwrap();
    assert_eq!(
      flags
        .iter()
        .map(|o| o["name"].as_str().unwrap())
        .collect::<Vec<_>>(),
      options
    );
    assert!(cli(&["--json", "--help-topic", name]).contains(options[0]));
  }
  let estat: Value =
    serde_json::from_str(&cli(&["--json", "--describe-command", "estat"])).unwrap();
  assert!(
    estat["data"]["syntax"]
      .as_str()
      .unwrap()
      .contains("estat hettest")
  );
  for flag in ["rhs", "fstat", "iid"] {
    assert!(
      estat["data"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["name"] == flag)
    );
  }
  let args = [
    "-c",
    DATA,
    "-c",
    "regress ytrunc source_row lnwage",
    "-c",
    "hettest",
    "-c",
    "estat hettest, iid rhs",
    "-c",
    "estat hettest, fstat",
    "-c",
    "sktest ytrunc lnwage",
    "-c",
    "sktest ytrunc, noadjust",
  ];
  let events = cli(&[&["--json"][..], &args].concat());
  let e = events
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(e.len(), 7);
  for (i, method) in [(2, "normal"), (3, "iid"), (4, "fstat")] {
    assert_eq!(e[i]["result_type"], "HetTestResult");
    let d = &e[i]["data"];
    assert_eq!(d["method"], method);
    assert_eq!(d["rhs"], i == 3);
    assert_eq!(d["df_numerator"], if i == 3 { 2 } else { 1 });
    assert_eq!(
      d["sample"]["retained_indices"].as_array().unwrap().len(),
      12
    );
    assert_eq!(d["observation_count"], 12);
    assert!(d["p_value"].as_f64().unwrap() >= 0.);
    assert_eq!(
      d["df_denominator"],
      if i == 4 { Value::from(10) } else { Value::Null }
    );
  }
  let d = &e[5]["data"];
  assert_eq!(e[5]["result_type"], "SkTestResult");
  assert_eq!(d["adjusted"], true);
  assert_eq!(d["eligible_rows"], 24);
  assert_eq!(d["degrees_of_freedom"], 2);
  assert_eq!(d["rows"][0]["excluded_incomplete"], 12);
  assert_eq!(d["rows"][1]["observation_count"], 24);
  assert_eq!(e[6]["data"]["adjusted"], false);
  assert_eq!(
    e[6]["data"]["rows"][0]["chi_squared"],
    d["rows"][0]["raw_chi_squared"]
  );
  let text = cli(&[&["--text"][..], &args].concat());
  for token in [
    "Breusch-Pagan",
    "Koenker",
    "F(1, 10)",
    "Retained OLS",
    "Royston adjusted",
    "unadjusted",
    "p(skew)",
    "p(joint)",
  ] {
    assert!(text.contains(token), "{token}");
  }
}
