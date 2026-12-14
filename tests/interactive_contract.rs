#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::{
  fs,
  io::Write,
  path::PathBuf,
  process::{Command, Output, Stdio},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-interactive-{}-{}",
      std::process::id(),
      NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    fs::write(path.join("data.csv"), "x,y\n1,2\n3,\n").unwrap();
    Self(path)
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

fn run(fixture: &Fixture, input: &[u8]) -> Output {
  let mut child = Command::new(env!("CARGO_BIN_EXE_tabdat-explore-rs"))
    .current_dir(&fixture.0)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
  child.stdin.take().unwrap().write_all(input).unwrap();
  child.wait_with_output().unwrap()
}

#[test]
fn interactive_help_aliases_topics_and_errors_preserve_session_data() {
  let fixture = Fixture::new();
  let output = run(&fixture, b"help\n?\nuse data.csv\nhelp SUMMARIZE\n?lincom\nhelp test\nhelp no_such_topic\nhelp summarize extra\ncount\nexit\n");
  assert!(output.status.success());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert_eq!(stdout.matches("Interactive core workflow\n").count(), 2);
  assert!(stdout.contains("to start a multiline query"));
  assert!(stdout.contains("Load local eager CSV/Parquet/Stata: use <path>"));
  assert!(stdout.contains(
    "local use/run paths, bare use/append/join registered names, and basic bare/backtick EDA variable lists"
  ));
  assert!(stdout.contains("Bare `by ...: summarize` reports native grouped means in CLI JSON"));
  assert!(!stdout.contains("not variables/paths"));
  assert!(stdout.contains("parser-only or future syntax"));
  assert!(stdout.contains("# summarize\n"));
  assert!(stdout.contains("# lincom\n"));
  assert!(stdout.contains("# test\n"));
  assert!(stdout.ends_with("2 rows\n"));
  assert!(!stdout.contains("tabdat>"));
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 2);
  assert!(stderr.contains("unknown help topic: no_such_topic"));
  assert!(stderr.contains("help expects at most one command name"));
}

#[test]
fn piped_tabs_remain_whitespace_and_do_not_complete_prefixes() {
  let fixture = Fixture::new();
  fs::write(fixture.0.join("child.td"), "drop y\nexport never.csv\n").unwrap();
  let output = run(
    &fixture,
    b"use data.csv\ngenerate known_column = x\nsummarize known_c\t\nsumm\t y\nhelp summ\t\nuse dat\t\nrun chi\t\ncount\t\nexit\n",
  );
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 5, "{stderr}");
  assert!(stderr.contains("unknown help topic: summ"));
  assert!(!fixture.0.join("never.csv").exists());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.ends_with("2 rows\n"));
  assert!(!stdout.contains("tabdat>"));
  assert!(!stdout.contains("Variable\tN\tMean"));
}

#[test]
fn piped_backtick_prefixes_do_not_complete_and_full_names_recover() {
  let fixture = Fixture::new();
  fs::write(fixture.0.join("quoted.csv"), "annual income\n1\n3\n").unwrap();
  let output = run(
    &fixture,
    b"use quoted.csv\nsummarize `annual i\t\nsummarize `annual income`\ncount\nexit\n",
  );
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 1, "{stderr}");
  assert!(stderr.contains("unterminated quoted identifier"));
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert_eq!(
    stdout.matches("annual income\t2\t2\t").count(),
    1,
    "{stdout}"
  );
  assert!(stdout.ends_with("2 rows\n"));
  assert!(!stdout.contains("tabdat>"));
}

#[test]
fn persistent_eda_session_reports_schema_statistics_and_previews() {
  let fixture = Fixture::new();
  let output = run(&fixture, b"# analyst session\n\nuse data.csv\ndescribe\nsummarize y\nhead 2\ncount\nexit\nnot_a_command\n");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  assert!(output.stderr.is_empty());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.contains("Loaded 2 rows, 2 columns from data.csv\n"));
  assert!(stdout.contains("Variable\tType\nx\tBIGINT\ny\tBIGINT\n"));
  assert!(stdout.contains("Variable\tN\tMean\tStd. dev.\tMin\tMax\ny\t1\t2\tNA\t2\t2\n"));
  assert!(stdout.contains("x\ty\n1\t2\n3\tNA\n(2 rows shown)\n"));
  assert!(stdout.ends_with("2 rows\n"));
  assert!(!stdout.contains("tabdat>"));
  assert!(!stdout.contains("Hello, world!"));
}

#[test]
fn errors_recover_and_failed_load_preserves_the_previous_dataset() {
  let fixture = Fixture::new();
  let output = run(
    &fixture,
    b"count\nnot_a_command\nuse data.csv\nuse missing.csv\ncount\nquit\n",
  );
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 3);
  assert!(stderr.contains("missing.csv"));
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.ends_with("2 rows\n"));
}

#[test]
fn frequency_tables_preserve_numeric_order_missingness_and_percent_headers() {
  let fixture = Fixture::new();
  fs::write(
    fixture.0.join("categories.csv"),
    "cat,grp\n10,A\n2,B\n-1,A\n,\n",
  )
  .unwrap();
  let output = run(&fixture, b"use categories.csv\ntabulate cat\ntabulate cat, missing\ntabulate cat grp, missing row col\nexit\n");
  assert!(output.status.success());
  assert!(
    output.stderr.is_empty(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let stdout = String::from_utf8(output.stdout).unwrap();
  let tables: Vec<_> = stdout.split("cat\tCount\tPercent\n").collect();
  assert_eq!(tables.len(), 3);
  let without_missing = tables[1];
  assert!(!without_missing.contains("NA\t"));
  assert!(without_missing.find("-1\t1\t").unwrap() < without_missing.find("2\t1\t").unwrap());
  assert!(without_missing.find("2\t1\t").unwrap() < without_missing.find("10\t1\t").unwrap());
  assert!(tables[2].starts_with("-1\t1\t25\n2\t1\t25\n10\t1\t25\nNA\t1\t25\n(4 rows shown)\n"));
  assert!(stdout.contains("cat\tA Count\tA Row %\tA Col %\tB Count\tB Row %\tB Col %\tmissing Count\tmissing Row %\tmissing Col %\n"));
  assert!(stdout.contains("-1\t1\t100\t50\t0\t0\t0\t0\t0\t0\n"));
}

#[test]
fn transformed_data_reports_outcomes_and_roundtrips_through_save_and_export() {
  let fixture = Fixture::new();
  let output = run(&fixture, b"use data.csv\ngenerate z = x * 2\nreplace z = z + 1\nrename z result\ngsort -x\nsort x\nkeep x y result\ndrop x\nselect result y\nsave result.parquet\nexport result.csv\nuse result.parquet\nhead 2\nuse result.csv\nhead 2\nexit\n");
  assert!(output.status.success());
  assert!(
    output.stderr.is_empty(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let stdout = String::from_utf8(output.stdout).unwrap();
  for message in [
    "Generated: 2 rows, 3 columns",
    "Replaced: 2 rows, 3 columns",
    "Renamed: 2 rows, 3 columns",
    "Sorted: 2 rows, 3 columns",
    "Kept: 2 rows, 3 columns",
    "Dropped: 2 rows, 2 columns",
    "Selected: 2 rows, 2 columns",
    "Saved 2 rows, 2 columns to result.parquet",
    "Exported 2 rows, 2 columns to result.csv",
  ] {
    assert!(stdout.contains(message), "missing {message}: {stdout}");
  }
  assert_eq!(
    stdout
      .matches("result\ty\n3\t2\n7\tNA\n(2 rows shown)\n")
      .count(),
    2
  );
  assert!(fixture.0.join("result.parquet").is_file());
  assert_eq!(
    fs::read_to_string(fixture.0.join("result.csv")).unwrap(),
    "result,y\n3,2\n7,\n"
  );
  assert!(!stdout.contains("terminal details"));
}

#[test]
fn failed_transformations_and_refused_overwrite_do_not_report_success_or_lose_data() {
  let fixture = Fixture::new();
  let path = fixture.0.join("existing.csv");
  fs::write(&path, "sentinel\n").unwrap();
  let output = run(&fixture, b"use data.csv\nreplace absent = x\nkeep absent\nexport existing.csv\nsave invalid.csv\nhead 2\ncount\nexit\n");
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 4, "{stderr}");
  let stdout = String::from_utf8(output.stdout).unwrap();
  for success in ["Replaced:", "Kept:", "Exported", "Saved"] {
    assert!(!stdout.contains(success));
  }
  assert!(stdout.contains("x\ty\n1\t2\n3\tNA\n(2 rows shown)\n"));
  assert!(stdout.ends_with("2 rows\n"));
  assert_eq!(fs::read_to_string(path).unwrap(), "sentinel\n");
  assert!(!fixture.0.join("invalid.csv").exists());
}

#[test]
fn interactive_run_streams_nested_results_in_order_then_reports_completion() {
  let fixture = Fixture::new();
  fs::write(
    fixture.0.join("child.td"),
    "generate z = x * 2\nsql \"\"\"\nselect 42 as answer\n\"\"\"\nsummarize z\ncount\n",
  )
  .unwrap();
  fs::write(
    fixture.0.join("parent.td"),
    "use data.csv\nsummarize y\nrun child.td\ncount\n",
  )
  .unwrap();
  let output = run(&fixture, b"run parent.td\ncount\nexit\n");
  assert!(output.status.success());
  assert!(
    output.stderr.is_empty(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let stdout = String::from_utf8(output.stdout).unwrap();
  let mut remaining = stdout.as_str();
  for expected in [
    "Loaded 2 rows, 2 columns",
    "y\t1\t2\tNA\t2\t2\n",
    "Generated: 2 rows, 3 columns",
    "answer\n42\n(1 rows shown)\n",
    "z\t2\t4\t",
    "2 rows\n",
    "2 rows\n",
    "Executed 7 commands from ",
  ] {
    let index = remaining
      .find(expected)
      .unwrap_or_else(|| panic!("missing/out-of-order {expected}: {stdout}"));
    remaining = &remaining[index + expected.len()..];
  }
  assert!(remaining.ends_with("parent.td\n2 rows\n"));
  assert_eq!(stdout.matches("Executed ").count(), 1);
}

#[test]
fn nested_script_error_keeps_prior_output_and_state_then_returns_to_the_shell() {
  let fixture = Fixture::new();
  fs::write(
    fixture.0.join("child.td"),
    "count\nuse missing.csv\ncount\n",
  )
  .unwrap();
  fs::write(
    fixture.0.join("parent.td"),
    "use data.csv\nrun child.td\nexport must-not-exist.csv\n",
  )
  .unwrap();
  let output = run(&fixture, b"run parent.td\ncount\nexit\n");
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 1);
  assert!(stderr.contains(&format!(
    "{}:2:",
    fixture.0.join("child.td").canonicalize().unwrap().display()
  )));
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.starts_with("Loaded 2 rows, 2 columns"));
  assert!(stdout.ends_with("2 rows\n2 rows\n"));
  assert!(!stdout.contains("Executed "));
  assert!(!fixture.0.join("must-not-exist.csv").exists());
}

fn close_to_reference(actual: &str, expected: &serde_json::Value) {
  let actual: f64 = actual.parse().unwrap();
  let expected = expected.as_f64().unwrap();
  let tolerance = 1e-10_f64.max(1e-9 * expected.abs());
  assert!(
    (actual - expected).abs() <= tolerance,
    "{actual} vs {expected} (tolerance {tolerance})"
  );
}

fn model_fixture() -> Fixture {
  let fixture = Fixture::new();
  fs::write(
    fixture.0.join("model.csv"),
    "x,y\n0,1\n1,2\n2,1.5\n3,4\n4,3\n5,5\n6,\n,8\n",
  )
  .unwrap();
  fixture
}

#[test]
fn packaged_predict_examples_execute_through_inspection_and_export() {
  let fixture = model_fixture();
  fs::write(
    fixture.0.join("charter.csv"),
    "charter,lnrelp\n0,-2\n0,-1\n1,1\n1,2\n0,\n",
  )
  .unwrap();
  let topic = include_str!("../crates/tabdat-reporting/src/help/topics/predict.md");
  let (linear, remaining) = topic.split_once("## Maximum-score example\n").unwrap();
  let (maximum_score, _) = remaining.split_once("Count example:").unwrap();
  let commands = |section: &str| {
    section
      .lines()
      .filter_map(|line| line.strip_circumfix("- `", '`'))
      .collect::<Vec<_>>()
      .join("\n")
  };
  let examples = commands(linear);
  let classification = commands(maximum_score);
  let output = run(
    &fixture,
    format!(
      "use model.csv\nhelp PREDICT\n?predict\n{examples}\nuse charter.csv\n{classification}\nexit\n"
    )
    .as_bytes(),
  );
  assert!(output.status.success());
  assert!(
    output.stderr.is_empty(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let text = String::from_utf8(output.stdout).unwrap();
  assert_eq!(text.matches(topic).count(), 2);
  assert_eq!(text.matches("Predicted: 8 rows,").count(), 5);
  assert!(text.contains(
    "x\ty\tfitted\tfitted_explicit\tfitted_se\tfitted90\tfitted90_lower\tfitted90_upper\tresidual\n"
  ));
  assert!(text.contains("charter\tlnrelp\tpredicted_charter\n"));
  assert!(text.contains("0\t-2\t0\n"));
  assert!(text.contains("1\t2\t1\n"));
  // Reuse the independently validated OLS predictions, with the documented
  // outcome-minus-xb residual definition; row 6 has x but no observed outcome.
  let reference: serde_json::Value =
    serde_json::from_str(include_str!("fixtures/linear-terminal-reference.json")).unwrap();
  let csv = fs::read_to_string(fixture.0.join("predictions.csv")).unwrap();
  let rows: Vec<_> = csv.lines().collect();
  assert_eq!(
    rows[0],
    "x,y,fitted,fitted_explicit,fitted_se,fitted90,fitted90_lower,fitted90_upper,residual"
  );
  assert_eq!(rows.len(), 9);
  for (index, row) in rows[1..].iter().enumerate() {
    let fields: Vec<_> = row.split(',').collect();
    assert_eq!(fields.len(), 9);
    let prediction = &reference["predictions"][index];
    if prediction.is_null() {
      assert!(fields[2..].iter().all(|v| v.is_empty()));
    } else {
      close_to_reference(fields[2], prediction);
      close_to_reference(fields[3], prediction);
      // Independently use the simple-regression leverage at the current x,
      // including x=6 outside the estimation rows. R qt(.95, 4) for the limits.
      let x = fields[0].parse::<f64>().unwrap();
      let leverage = 1. / 6. + (x - 2.5).powi(2) / 17.5;
      let se = reference["root_mse"].as_f64().unwrap() * leverage.sqrt();
      let half = 2.1318467863266495 * se;
      let xb = prediction.as_f64().unwrap();
      close_to_reference(fields[4], &serde_json::json!(se));
      close_to_reference(fields[5], prediction);
      close_to_reference(fields[6], &serde_json::json!(xb - half));
      close_to_reference(fields[7], &serde_json::json!(xb + half));
      if fields[1].is_empty() {
        assert!(fields[8].is_empty());
      } else {
        let expected = fields[1].parse::<f64>().unwrap() - prediction.as_f64().unwrap();
        close_to_reference(fields[8], &serde_json::json!(expected));
      }
    }
  }
  assert!(rows[7].starts_with("6,,"));
  assert!(!rows[7].split(',').nth(2).unwrap().is_empty());
}

#[test]
fn predict_help_recovery_keeps_fit_and_xb_does_not_require_the_outcome() {
  let fixture = model_fixture();
  let output = run(&fixture, b"use model.csv\nregress y x\nhelp predict\npredict x\ndrop y\npredict residual, residuals\npredict fitted\nlincom x\nexport recovered.csv\ncount\nexit\n");
  assert!(output.status.success());
  assert_eq!(
    String::from_utf8(output.stderr).unwrap(),
    "Error: predict target already exists: x\nError: predict unknown variable: y\n"
  );
  let text = String::from_utf8(output.stdout).unwrap();
  assert_eq!(text.matches("Predicted: 8 rows, 2 columns\n").count(), 1);
  assert!(text.ends_with("8 rows\n"));
  let csv = fs::read_to_string(fixture.0.join("recovered.csv")).unwrap();
  assert_eq!(csv.lines().next(), Some("x,fitted"));
  assert_eq!(csv.lines().count(), 9);
}

#[test]
fn linear_workflow_display_matches_independent_statsmodels_scipy_reference() {
  // Checked-in independent values generated by tools/capture_linear_terminal_reference.py.
  // Tolerance allows QR/library floating-point differences, not display rounding.
  let reference: serde_json::Value =
    serde_json::from_str(include_str!("fixtures/linear-terminal-reference.json")).unwrap();
  let fixture = model_fixture();
  let output = run(
    &fixture,
    b"use model.csv\nregress y x\nlincom intercept + x\ntest x\npredict fitted\nhead 8\nexit\n",
  );
  assert!(output.status.success());
  assert!(
    output.stderr.is_empty(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.contains("Estimator: ols; covariance: nonrobust; intercept: true\nN = 6; residual df = 4\nCandidate rows = 8; excluded = 2\n"));
  let fit = stdout
    .lines()
    .find(|line| line.starts_with("R-squared = "))
    .unwrap();
  for (part, key) in fit
    .split("; ")
    .zip(["r_squared", "adjusted_r_squared", "root_mse"])
  {
    close_to_reference(part.split(" = ").nth(1).unwrap(), &reference[key]);
  }
  let coefficients = stdout
    .split("Parameter\tCoefficient\tStd. error\tStatistic\tP(two-sided)\n")
    .nth(1)
    .unwrap();
  for (index, line) in coefficients.lines().take(2).enumerate() {
    let fields: Vec<_> = line.split('\t').collect();
    assert_eq!(
      fields[0],
      reference["coefficient_names"][index].as_str().unwrap()
    );
    for (field, key) in
      fields[1..]
        .iter()
        .zip(["coefficients", "standard_errors", "statistics", "p_values"])
    {
      close_to_reference(field, &reference[key][index]);
    }
  }
  let lincom = stdout
    .split("CI upper (95%)\n")
    .nth(1)
    .unwrap()
    .lines()
    .next()
    .unwrap();
  let fields: Vec<_> = lincom.split('\t').collect();
  assert_eq!(fields.len(), 6);
  for (actual, expected) in fields.iter().zip(reference["lincom"].as_array().unwrap()) {
    close_to_reference(actual, expected);
  }
  let test = stdout
    .lines()
    .find(|line| line.starts_with("F(1, 4) = "))
    .unwrap();
  let fields: Vec<_> = test.split("; ").collect();
  for (part, expected) in fields.iter().zip(reference["test"].as_array().unwrap()) {
    close_to_reference(part.split(" = ").nth(1).unwrap(), expected);
  }
  assert!(stdout.contains("Predicted: 8 rows, 3 columns\n"));
  let preview = stdout.split("x\ty\tfitted\n").nth(1).unwrap();
  for (index, row) in preview.lines().take(8).enumerate() {
    let value = row.split('\t').nth(2).unwrap();
    if reference["predictions"][index].is_null() {
      assert_eq!(value, "NA");
    } else {
      close_to_reference(value, &reference["predictions"][index]);
    }
  }
  assert!(!stdout.contains("terminal details"));

  // Inspect row identity as well as the displayed N: the two missing rows differ.
  let mut session = tabdat_execution::Session::new();
  session
    .execute(
      tabdat_language::parse_command(&format!("use {}", fixture.0.join("model.csv").display()))
        .unwrap(),
    )
    .unwrap();
  session
    .execute(tabdat_language::parse_command("regress y x").unwrap())
    .unwrap();
  let sample = session.last_regression().unwrap().sample.as_ref().unwrap();
  let indices: Vec<usize> = reference["retained_indices"]
    .as_array()
    .unwrap()
    .iter()
    .map(|index| index.as_u64().unwrap() as usize)
    .collect();
  assert_eq!(sample.retained_indices, indices);
}

#[test]
fn conditional_regress_reports_selected_cohort_samples_and_recovery_keeps_full_data() {
  let fixture = model_fixture();
  let output = run(
    &fixture,
    b"use model.csv\nregress y x if x >= 2\nregress y x if x >= 9\nregress y x\npredict fitted\nhead 8\nexit\n",
  );
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 1, "{stderr}");
  assert!(stderr.contains("regress requires at least one complete observation"));
  let stdout = String::from_utf8(output.stdout).unwrap();
  // The conditional fit reports the selected cohort sample, not the full data.
  assert!(stdout.contains("N = 4; residual df = 2\nCandidate rows = 8; excluded = 4\n"));
  // The failed attempted regression cleared the cached model; the bare refit
  // keeps the ordinary sample and prediction stays current-data over all rows.
  assert!(stdout.contains("N = 6; residual df = 4\nCandidate rows = 8; excluded = 2\n"));
  assert!(stdout.contains("Predicted: 8 rows, 3 columns\n"));
}

#[test]
fn failed_estimation_clears_model_but_preserves_data_and_allows_recovery() {
  let fixture = model_fixture();
  let output = run(&fixture, b"use model.csv\nregress y x\nregress y absent\npredict stale\nlincom x\ntest x\ncount\nregress y x\nlincom absent\npredict recovered\ncount\nexit\n");
  assert!(output.status.success());
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert_eq!(stderr.matches("Error:").count(), 5, "{stderr}");
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert_eq!(stdout.matches("Regression: y on x\n").count(), 2);
  assert_eq!(stdout.matches("Predicted: 8 rows, 3 columns\n").count(), 1);
  assert!(stdout.ends_with("8 rows\n"));
}

#[test]
fn eof_executes_the_final_unterminated_line_and_io_errors_are_fatal() {
  let fixture = Fixture::new();
  let output = run(&fixture, b"use data.csv\ncount");
  assert!(output.status.success());
  assert!(
    String::from_utf8(output.stdout)
      .unwrap()
      .ends_with("2 rows\n")
  );
  let output = run(&fixture, &[0xff, b'\n']);
  assert_eq!(output.status.code(), Some(1));
  assert!(
    String::from_utf8(output.stderr)
      .unwrap()
      .contains("interactive I/O failed")
  );
}

#[test]
fn piped_sql_keeps_line_comments_blank_lines_crlf_and_destination() {
  let fixture = Fixture::new();
  let command=b"use data.csv\r\nSqL \"\"\"\r\nSELECT x, -- keep the next line\r\n\r\nx*3 AS z\r\nFROM active ORDER BY x DESC\r\n\"\"\" into saved\r\nsql SELECT x,z FROM active ORDER BY x DESC\r\ncount\r\nexit\r\n";
  let out = run(&fixture, command);
  assert!(out.status.success());
  assert!(
    out.stderr.is_empty(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let stdout = String::from_utf8(out.stdout).unwrap();
  assert!(
    stdout.contains("Created and activated table \"saved\": 2 rows, 2 columns"),
    "{stdout}"
  );
  assert!(stdout.contains("x\tz\n3\t9\n1\t3\n"), "{stdout}");
  assert!(stdout.ends_with("2 rows\n"));
  assert!(!stdout.contains("tabdat>") && !stdout.contains("...>"));
}

#[test]
fn unfinished_sql_is_one_error_and_never_runs_its_lines_as_commands() {
  let fixture = Fixture::new();
  let out = run(
    &fixture,
    b"use data.csv\nsql \"\"\"\nSELECT 1\nexport never.csv\ncount\nexit\n",
  );
  assert!(out.status.success());
  let errors = String::from_utf8(out.stderr).unwrap();
  assert_eq!(errors.lines().count(), 1, "{errors}");
  assert!(errors.contains("sql multiline query is missing closing"));
  assert!(!fixture.0.join("never.csv").exists());
  assert_eq!(String::from_utf8(out.stdout).unwrap().lines().count(), 1);
}

#[test]
fn closed_invalid_sql_recovers_and_one_line_queries_still_execute_immediately() {
  let fixture = Fixture::new();
  let out=run(&fixture,b"use data.csv\nsql \"\"\"\nSELECT absent FROM active\n\"\"\" into broken\nsql \"\"\"SELECT count(*) AS n FROM active\"\"\"\ncount\nexit\n");
  assert!(out.status.success());
  let errors = String::from_utf8(out.stderr).unwrap();
  assert_eq!(errors.matches("Error:").count(), 1, "{errors}");
  let stdout = String::from_utf8(out.stdout).unwrap();
  assert!(
    stdout.ends_with("n\n2\n(1 rows shown)\n2 rows\n"),
    "{stdout}"
  );
}
