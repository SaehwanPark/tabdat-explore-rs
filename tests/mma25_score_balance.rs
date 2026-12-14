mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use tabdat_domain::{Command, CommandEffect, ExecutionResult};
use tabdat_execution::Session;
use tabdat_language::parse_command;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap()).unwrap()
}

fn load(d: &TestDir, data: &str) -> Session {
  let path = d.path().join("observations.csv");
  fs::write(&path, data).unwrap();
  let mut session = Session::new();
  run(&mut session, &format!("use {}", path.display()));
  session
}

#[test]
fn score_parser_discovery_and_strict_option_boundaries() {
  let parsed = parse_command("psbalance t p x z").unwrap();
  let mut session = Session::new();
  assert!(
    session
      .execute(parsed.clone())
      .unwrap_err()
      .to_string()
      .contains("psbalance")
  );
  assert_eq!(parsed.effects(), &[CommandEffect::Read]);
  let Command::PsBalance { command } = parsed else {
    panic!()
  };
  assert_eq!(command.blocks, 5);
  assert_eq!(command.alpha, "0.005");
  assert_eq!(command.covariates, ["x", "z"]);
  assert!(!command.detail && !command.common_support);
  for bad in [
    "t p",
    "t p x if t == 1",
    "t p x,",
    "t p x, detail(1)",
    "t p x, comsup comsup",
    "t p x, blocks(0)",
    "t p x, blocks(257)",
    "t p x, blocks(1 2)",
    "t p x, blocks(2.5)",
    "t p x, alpha(0)",
    "t p x, alpha(1)",
    "t p x, alpha(0.05) alpha(0.05)",
    "t p x, alpha(0.0 5)",
    "t p x, alpha(\"0.02\")",
    "t p x, blocks(1)=2",
    "t p x, unknown",
  ] {
    assert!(parse_command(&format!("psbalance {bad}")).is_err(), "{bad}");
  }
  for flag in ["--describe-command", "--help-topic"] {
    let out = tabdat_bin()
      .args(["--json", flag, "psbalance"])
      .output()
      .unwrap();
    assert!(out.status.success());
    let row: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
      row["data"]
        .to_string()
        .contains("psbalance treatment score covariates")
    );
    if flag == "--describe-command" {
      assert_eq!(row["data"]["options"].as_array().unwrap().len(), 4);
    }
  }
}

#[test]
fn complete_sample_is_row_aligned_and_diagnostics_preserve_models_even_on_error() {
  let d = TestDir::new();
  let mut s = load(
    &d,
    "t,p,x,y,g\n1,0.5,8,6,a\n0,0.4,1,1,a\n2,5,,5,x\n0,0.5,4,3,a\n1,0.7,9,6,b\n0,0.6,7,5,b\n1,0.6,13,8,b\n0,0.6,5,1,b\n1,,0,3,c\n",
  );
  run(&mut s, "regress y x");
  run(&mut s, "estimates store baseline");
  let initial = s.state();
  let result = run(&mut s, "psbalance t p x, blocks(1) alpha(0.05) detail");
  let row: Value = serde_json::from_str(
    &tabdat_reporting::json_results::serialize_execution_result(&result).unwrap(),
  )
  .unwrap();
  assert_eq!(row["result_type"], "PsBalanceResult");
  let b = &row["data"];
  assert_eq!(b["candidate_rows"], 9);
  assert_eq!(b["complete_indices"], json!([0, 1, 3, 4, 5, 6, 7]));
  assert_eq!(b["block_by_observation"], json!([1, 1, 1, 1, 1, 1, 1]));
  assert_eq!(b["blocks"][0]["covariates"][0]["rejected"], true);
  let ExecutionResult::PsBalance(restricted) = run(&mut s, "psbalance t p x, blocks(1) comsup")
  else {
    panic!()
  };
  assert_eq!(
    restricted.balance.block_by_observation,
    [Some(1), None, Some(1), Some(1), Some(1), Some(1), Some(1)]
  );
  assert_eq!(s.state(), initial);
  for (line, reason) in [
    ("t p y", "treatment"),
    ("t p g", "numeric"),
    ("t p nope", "unknown"),
    ("t p t", "repeated"),
    ("t p x x", "repeated"),
    ("t x y p", "[0,1]"),
  ] {
    let e = s
      .execute(parse_command(&format!("psbalance {line}")).unwrap())
      .unwrap_err();
    assert!(e.to_string().contains(reason), "{line} {e}");
    assert_eq!(s.state(), initial);
  }
  run(&mut s, "predict fitted");
  run(&mut s, "estimates table baseline");
}

#[test]
fn exact_decimal_and_nonfinite_values_are_checked_on_complete_rows() {
  let d = TestDir::new();
  let mut s = load(&d, "t,p,x\n1,0.2,4\n1,0.2,5\n0,0.2,6\n0,0.2,7\n0,0.4,8\n");
  run(
    &mut s,
    "sql SELECT *, '1.00000000000000000001'::DECIMAL(23,20) AS invalid, CASE WHEN x=8 THEN 'Infinity'::DOUBLE ELSE x END AS z FROM active into expanded",
  );
  for (line, reason) in [("invalid p x", "treatment"), ("t invalid x", "[0,1]")] {
    let e = s
      .execute(parse_command(&format!("psbalance {line}")).unwrap())
      .unwrap_err();
    assert!(e.to_string().contains(reason), "{line} {e}");
  }
  let ExecutionResult::PsBalance(b) = run(&mut s, "psbalance t p z") else {
    panic!()
  };
  assert_eq!(b.complete_indices, [0, 1, 2, 3]);
  assert_eq!(b.balance.blocks[0].index, 2);
  assert_eq!(b.balance.blocks[0].score.p_value, None);
}

fn synthetic() -> String {
  let mut state = 3701_u32;
  let mut draw = |limit: u32| {
    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    (state >> 8) % limit
  };
  let mut csv =
    "source_row,treat,age,educ,black,hisp,marr,re74,re75,re78,u74_source,u75_source\n".to_owned();
  for i in 1..=340 {
    let t = draw(2);
    let age = 18 + draw(42);
    let educ = 6 + draw(12);
    let black = draw(2);
    let hisp = draw(2);
    let marr = draw(2);
    let a = draw(3).min(1) * draw(30000);
    let b = draw(3).min(1) * draw(20000);
    let y = draw(50000);
    csv.push_str(&format!(
      "{i},{t},{age},{educ},{black},{hisp},{marr},{a},{b},{y},{},{}\n",
      u32::from(b == 0),
      u32::from(a == 0)
    ));
  }
  csv
}

fn example(d: &TestDir, mode: &str) -> std::process::Output {
  run_example(d, mode, "score_balance.td")
}

fn run_example(d: &TestDir, mode: &str, script: &str) -> std::process::Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f"])
    .arg(
      PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/mma25p2matching")
        .join(script),
    )
    .output()
    .unwrap()
}

#[test]
fn score_example_exports_sorted_rows_and_reports_both_designs() {
  for mode in ["--text", "--json"] {
    let d = TestDir::new();
    fs::write(d.path().join("nswpsid.csv"), synthetic()).unwrap();
    let out = example(&d, mode);
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
      out.status.success(),
      "{}\n{}",
      String::from_utf8_lossy(&out.stderr),
      stdout
    );
    let scores = fs::read_to_string(d.path().join("nsw_scores.csv")).unwrap();
    assert_eq!(scores.lines().count(), 341);
    assert!(scores.lines().next().unwrap().ends_with(",p02,p99"));
    for (i, line) in scores.lines().skip(1).enumerate() {
      assert_eq!(line.split(',').next().unwrap(), (i + 1).to_string());
    }
    if mode == "--text" {
      assert_eq!(stdout.matches("Propensity score balance").count(), 4);
      assert!(stdout.contains("missing arm"));
      assert_eq!(
        stdout
          .matches("Non-rejection does not establish balance.\n")
          .count(),
        4
      );
      assert_eq!(stdout.matches("unavailable tests").count(), 4);
      continue;
    }
    let rows: Vec<Value> = stdout
      .lines()
      .map(|s| serde_json::from_str(s).unwrap())
      .collect();
    let results: Vec<_> = rows
      .iter()
      .filter(|row| row["result_type"] == "PsBalanceResult")
      .map(|r| &r["data"])
      .collect();
    assert_eq!(results.len(), 4);
    for (i, b) in results.iter().enumerate() {
      assert_eq!(b["initial_blocks"], if i < 2 { 5 } else { 200 });
      assert_eq!(b["common_support"], i % 2 == 0);
      assert_eq!(
        b["covariates"].as_array().unwrap().len(),
        if i < 2 { 14 } else { 13 }
      );
      assert_eq!(b["complete_indices"], json!((0..340).collect::<Vec<_>>()));
    }
    let table = rows
      .iter()
      .find(|row| row["result_type"] == "EstimateTableResult")
      .unwrap();
    assert_eq!(table["data"]["models"][0]["name"], "dw02");
    assert_eq!(table["data"]["models"][1]["name"], "dw99");
  }
}

#[test]
fn score_example_rejects_reordered_or_incomplete_sources_and_existing_export() {
  for bad in ["order", "missing", "output"] {
    let d = TestDir::new();
    let mut csv = synthetic();
    let path = d.path().join("nsw_scores.csv");
    match bad {
      "order" => csv = csv.replacen("\n1,", "\n400,", 1),
      "missing" => {
        let mut row = csv.lines().nth(1).unwrap().split(',').collect::<Vec<_>>();
        row[2] = "";
        csv = csv.replacen(csv.lines().nth(1).unwrap(), &row.join(","), 1);
      }
      _ => fs::write(&path, "existing").unwrap(),
    }
    fs::write(d.path().join("nswpsid.csv"), csv).unwrap();
    let out = example(&d, "--json");
    assert!(!out.status.success());
    if bad == "output" {
      assert_eq!(fs::read_to_string(path).unwrap(), "existing");
    } else {
      assert!(!path.exists());
    }
  }
}

#[test]
fn distribution_compares_eight_logits_on_every_key_including_unmatched_rows() {
  let mut outputs = Vec::new();
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("nswpsid.csv"), synthetic()).unwrap();
    let out = run_example(&d, mode, "distribution.td");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
      out.status.success(),
      "{stdout}\n{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let csv = fs::read_to_string(d.path().join("nsw_distribution.csv")).unwrap();
    let mut lines = csv.lines();
    assert_eq!(
      lines.next().unwrap(),
      "model,source_row,treat,score,in_range,in_both,printed_block"
    );
    for name in [
      "dw02",
      "dw02extra",
      "dw02extraraw",
      "dw02raw",
      "dw99",
      "dw99cross",
      "dw99crossraw",
      "dw99raw",
    ] {
      let rows: Vec<_> = lines
        .by_ref()
        .take(340)
        .map(|s| s.split(',').collect::<Vec<_>>())
        .collect();
      assert_eq!(rows.len(), 340);
      let mut lo = [1.0_f64; 2];
      let mut hi = [0.0_f64; 2];
      for (i, row) in rows.iter().enumerate() {
        assert_eq!(row[0], name);
        assert_eq!(row[1], (i + 1).to_string());
        let arm = row[2].parse::<usize>().unwrap();
        let p = row[3].parse::<f64>().unwrap();
        lo[arm] = lo[arm].min(p);
        hi[arm] = hi[arm].max(p);
      }
      for row in rows {
        let score = row[3].parse::<f64>().unwrap();
        let kept = (lo[1]..=hi[1]).contains(&score);
        assert_eq!(row[4], kept.to_string());
        assert_eq!(
          row[5],
          (kept && (lo[0]..=hi[0]).contains(&score)).to_string()
        );
        let group = [0.1, 0.2, 0.4, 0.6, 0.8].partition_point(|&v| score >= v) + 1;
        assert_eq!(
          row[6],
          if kept {
            group.to_string()
          } else {
            String::new()
          }
        );
      }
    }
    assert!(lines.next().is_none());
    if mode == "--json" {
      let data: Vec<Value> = stdout
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
      let balance: Vec<_> = data
        .iter()
        .filter(|r| r["result_type"] == "PsBalanceResult")
        .collect();
      assert_eq!(balance.len(), 8);
      assert!(
        balance
          .iter()
          .all(|r| r["data"]["common_support"] == true && r["data"]["initial_blocks"] == 5)
      );
      let cells = data.last().unwrap()["data"]["rows"].as_array().unwrap();
      assert_eq!(cells.len(), 48);
      assert!(cells.iter().any(|r| r[4] == 0));
    } else {
      assert_eq!(stdout.matches("Propensity score balance").count(), 8);
      assert!(stdout.contains("intersection_treated"));
    }
    outputs.push(csv);
  }
  assert_eq!(outputs[0], outputs[1]);
}

#[test]
fn distribution_rejects_bad_year_coding_and_preserves_existing_exports() {
  for existing in [false, true] {
    let d = TestDir::new();
    let path = d.path().join("nsw_distribution.csv");
    let mut csv = synthetic();
    if existing {
      fs::write(&path, "keep").unwrap();
    } else {
      let first = csv.lines().nth(1).unwrap();
      let mut row = first.split(',').collect::<Vec<_>>();
      row[10] = if row[10] == "1" { "0" } else { "1" };
      csv = csv.replacen(first, &row.join(","), 1);
    }
    fs::write(d.path().join("nswpsid.csv"), csv).unwrap();
    let out = run_example(&d, "--json", "distribution.td");
    assert!(!out.status.success());
    if existing {
      assert_eq!(fs::read_to_string(path).unwrap(), "keep");
    } else {
      let log = String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr);
      assert!(log.contains("score_inputs.td:3: sql failed"), "{log}");
      assert!(!log.contains("BinaryLogitResult") && !path.exists());
    }
  }
}

#[test]
fn matching_requires_one_method_and_exposes_supported_options() {
  let parsed = parse_command("psmatch y t p, alpha(0.01) strata(200) detail comsup").unwrap();
  assert_eq!(parsed.effects(), &[CommandEffect::Read]);
  let Command::PsMatch { command } = parsed else {
    panic!()
  };
  assert!(command.detail && command.common_support);
  assert_eq!(
    command.method,
    tabdat_domain::PsMatchMethod::Strata {
      initial_blocks: 200,
      alpha: "0.01".into()
    }
  );
  for bad in [
    "y t p",
    "y t p, detail",
    "y t, nearest",
    "y t p z, nearest",
    "y t p if t == 0, nearest",
    "y t p, nearest nearest",
    "y t p, nearest comsup comsup",
    "y t p, nearest radius(0.1)",
    "y t p, nearest alpha(0.05)",
    "y t p, kernel(0)",
    "y t p, kernel(0. 1)",
    "y t p, radius(1.1)",
    "y t p, strata(257)",
    "y t p, strata(2.5)",
    "y t p, strata(3) alpha(1)",
    "y t p, kernel(\"1\")",
    "y t p, radius(1)=0.5",
    "y t p, method(nearest)",
    "y t p, nearest boot",
  ] {
    assert!(parse_command(&format!("psmatch {bad}")).is_err(), "{bad}");
  }
  for flag in ["--describe-command", "--help-topic"] {
    let out = tabdat_bin()
      .args(["--json", flag, "psmatch"])
      .output()
      .unwrap();
    assert!(out.status.success());
    let row: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
      row["data"]
        .to_string()
        .contains("psmatch outcome treatment score")
    );
    if flag == "--describe-command" {
      assert_eq!(row["data"]["options"].as_array().unwrap().len(), 9);
    }
  }
}

#[test]
fn nearest_fallback_requires_one_radius_and_is_visible_in_both_help_surfaces() {
  let Command::PsMatch { command } =
    parse_command("psmatch y t p, fallback(NEAREST) comsup radius(1e-4) detail").unwrap()
  else {
    panic!()
  };
  assert!(command.common_support && command.detail);
  assert_eq!(
    parse_command("psmatch y t p, nearest ties(all)").unwrap(),
    parse_command("psmatch y t p, nearest").unwrap()
  );
  assert!(parse_command("bootstrap y t x, model(psmatch) seed(1) nearest ties(first)").is_err());
  assert_eq!(
    command.method,
    tabdat_domain::PsMatchMethod::RadiusWithNearestFallback {
      radius: "1e-4".into(),
      ties: tabdat_domain::NearestTies::All
    }
  );
  for bad in [
    "fallback(nearest)",
    "ties(first)",
    "radius(0.1) ties(first)",
    "radius(0.1) fallback(nearest) ties(first) ties(all)",
    "nearest ties(random)",
    "nearest ties(1)",
    "kernel(0.1) ties(first)",
    "nearest ties(all first)",
    "nearest fallback(nearest)",
    "kernel(0.2) fallback(nearest)",
    "strata(2) fallback(nearest)",
    "radius(0.1) fallback(nearest) fallback(nearest)",
    "radius(0.1) fallback",
    "radius(0.1) fallback(1)",
    "radius(0.1) fallback(outside)",
    "radius(0.1) fallback(\"nearest\")",
    "radius(0.1) fallback(near est)",
    "radius(0.1) fallback(nearest) alpha(0.3)",
    "radius(0) fallback(nearest)",
    "radius(0.1) fallback(nearest) nearest",
    "fallback(nearest) radius(1.1)",
  ] {
    assert!(
      parse_command(&format!("psmatch y t p, {bad}")).is_err(),
      "{bad}"
    );
  }
  assert!(
    parse_command("bootstrap y t x, model(psmatch) seed(1) radii(0.1) fallback(nearest)").is_err()
  );
  for option in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", option, "psmatch"])
      .output()
      .unwrap();
    assert!(out.status.success());
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(r["data"].to_string().contains("fallback(nearest)"));
  }
}

#[test]
fn nearest_fallback_reports_complete_case_links_without_changing_the_old_radius_shape() {
  let d = TestDir::new();
  let mut s = load(
    &d,
    "t,p,y,x\n1,0.25,10,1\n2,5,,5\n1,0.8125,30,2\n0,0.125,2,3\n0,0.375,4,4\n0,0.8125,10,5\n0,0.875,14,6\n0,0.9375,16,7\n",
  );
  run(&mut s, "regress y x");
  run(&mut s, "estimates store saved");
  let state = s.state();
  let json_result = |r: ExecutionResult| -> Value {
    serde_json::from_str(&tabdat_reporting::json_results::serialize_execution_result(&r).unwrap())
      .unwrap()
  };
  let plain = json_result(run(&mut s, "psmatch y t p, radius(0.125)"));
  let b = &plain["data"];
  assert_eq!(b["method"], json!({"kind":"radius","radius":0.125}));
  assert_eq!(b["matched_treated"], 1);
  assert!(
    b.get("fallback_treated").is_none() && b["observations"][0].get("nearest_fallback").is_none()
  );
  let line = "psmatch y t p, radius(0.125) fallback(nearest) detail";
  let result = json_result(run(&mut s, line));
  let b = &result["data"];
  assert_eq!(
    b["method"],
    json!({"kind":"radius_with_nearest_fallback","radius":0.125,"ties":"all"})
  );
  assert_eq!(b["complete_indices"], json!([0, 2, 3, 4, 5, 6, 7]));
  assert_eq!(b["matched_treated"], 2);
  assert_eq!(b["fallback_treated"], 1);
  assert_eq!(b["observations"][0]["nearest_fallback"], true);
  assert_eq!(b["observations"][0]["control_indices"], json!([2, 3]));
  assert_eq!(b["observations"][1]["nearest_fallback"], false);
  assert_eq!(b["observations"][1]["control_indices"], json!([4, 5]));
  assert!(b["observations"][2].get("nearest_fallback").is_none());
  assert_eq!(b["equal_treated"]["difference"], 12.5);
  assert_eq!(s.state(), state);
  assert!(
    s.execute(parse_command("psmatch y t x, radius(0.1) fallback(nearest)").unwrap())
      .is_err()
  );
  assert_eq!(s.state(), state);
  run(&mut s, "predict fit");
  run(&mut s, "estimates table saved");
  let input = d.path().join("observations.csv");
  fs::write(
    d.path().join("sample.td"),
    format!("use {}\n{line}\n", input.display()),
  )
  .unwrap();
  let out = tabdat_bin()
    .current_dir(d.path())
    .args(["--text", "-f", "sample.td"])
    .output()
    .unwrap();
  assert!(out.status.success());
  let display = String::from_utf8(out.stdout).unwrap();
  for text in [
    "Treated using nearest fallback 1 of 2",
    "1   treated   matched (nearest fallback)",
    "3   treated   matched   2",
    "difference 12.500000",
  ] {
    assert!(display.contains(text), "{text}\n{display}");
  }
}

#[test]
fn matching_keeps_complete_positions_and_fits_across_success_and_errors() {
  let d = TestDir::new();
  let mut s = load(
    &d,
    "t,p,y,x,tag\n1,0.125,10,1,a\n2,1.1,,0,b\n1,0.75,30,7,c\n0,0,2,3,d\n0,0.625,20,3,e\n0,0.875,40,5,f\n",
  );
  run(&mut s, "regress y x");
  run(&mut s, "estimates store saved");
  let before = s.state();
  let result = run(&mut s, "psmatch y t p, radius(0.25) detail");
  let row: Value = serde_json::from_str(
    &tabdat_reporting::json_results::serialize_execution_result(&result).unwrap(),
  )
  .unwrap();
  assert_eq!(row["result_type"], "PsMatchResult");
  let data = &row["data"];
  assert_eq!(data["candidate_rows"], 6);
  assert_eq!(data["complete_indices"], json!([0, 2, 3, 4, 5]));
  assert_eq!(data["observations"][1]["control_indices"], json!([3, 4]));
  assert_eq!(data["observations"][1]["control_mean"], 30.);
  assert_eq!(data["observations"][2]["weight"], 0.5);
  assert_eq!(data["equal_treated"]["difference"], 4.);
  assert!(data["pair_frequency"]["difference"].as_f64().unwrap() < 0.);
  assert_eq!(s.state(), before);
  for line in [
    "x t p, nearest",
    "tag t p, nearest",
    "y t x, nearest",
    "y t nope, nearest",
    "y t y, nearest",
    "y t p, radius(0.125)",
    "y t p, kernel(0.00001)",
  ] {
    assert!(
      s.execute(parse_command(&format!("psmatch {line}")).unwrap())
        .is_err(),
      "{line}"
    );
    assert_eq!(s.state(), before);
  }
  run(&mut s, "predict fitted");
  run(&mut s, "estimates table saved");
}

#[test]
fn matching_detail_labels_unmatched_people_and_zero_uncertainty_omissions() {
  let d = TestDir::new();
  fs::write(
    d.path().join("x.csv"),
    "t,p,y\n1,0.125,10\n1,0.75,30\n0,0,2\n0,0.625,20\n0,0.875,40\n",
  )
  .unwrap();
  fs::write(d.path().join("run.td"),
    "use x.csv\npsmatch y t p, radius(0.25) comsup detail\npsmatch y t p, kernel(0.2)\npsmatch y t p, strata(2) detail\n").unwrap();
  let out = tabdat_bin()
    .current_dir(d.path())
    .args(["--text", "-f", "run.td"])
    .output()
    .unwrap();
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let text = String::from_utf8(out.stdout).unwrap();
  for part in [
    "Matched treated 1 of 2   distinct matched controls 1 of 1",
    "Equal weight per matched treated unit",
    "Control weights by raw pair frequency",
    "1   treated   unmatched",
    "3   control   outside",
    "Fixed-weight SE -",
    "Kernel uncertainty is unavailable",
    "Full-sample grid 2 intervals",
  ] {
    assert!(text.contains(part), "{part}\n{text}");
  }
  assert_eq!(text.matches("further assumptions.\n").count(), 3);
}

fn paired_training_rows() -> String {
  let source = synthetic();
  let mut data = format!("{}\n", source.lines().next().unwrap());
  // Identical baseline predictors in each pair force exact ties, including
  // for the narrowest radius. Outcomes differ by ten in each pair.
  for (i, line) in source.lines().skip(1).take(80).enumerate() {
    for t in 0..2 {
      let mut fields: Vec<_> = line.split(',').map(str::to_string).collect();
      fields[0] = (2 * i + t + 1).to_string();
      fields[1] = t.to_string();
      fields[9] = (fields[9].parse::<usize>().unwrap() + 10 * t).to_string();
      data.push_str(&(fields.join(",") + "\n"));
    }
  }
  data
}

#[test]
fn printed_matching_reuses_the_original_score_for_each_selected_key() {
  let mut data = paired_training_rows();
  // Extra controls move the endpoints. The original exact pairs supply
  // matches even inside the smallest radius.
  for i in 161..=170 {
    data.push_str(&format!("{i},0,60,22,0,0,1,30000,20000,40000,0,0\n"));
  }
  let d = TestDir::new();
  fs::write(d.path().join("nswpsid.csv"), data).unwrap();
  let out = run_example(&d, "--json", "printed_matching.td");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let full = fs::read_to_string(d.path().join("matching_scores.csv")).unwrap();
  let scored: Vec<_> = full
    .lines()
    .skip(1)
    .map(|l| l.split(',').collect::<Vec<_>>())
    .collect();
  assert_eq!(scored.len(), 170);
  let matches: Vec<_> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|l| serde_json::from_str::<Value>(l).unwrap())
    .filter(|r| r["result_type"] == "PsMatchResult")
    .collect();
  assert_eq!(matches.len(), 20);
  assert_eq!(matches[17]["data"]["score"], "p99");
  assert_eq!(matches[17]["data"]["candidate_rows"], 170);
  for (i, (name, back)) in [("02", 3), ("99", 1)].into_iter().enumerate() {
    let col = scored[0].len() - back;
    let probs: Vec<_> = scored
      .iter()
      .filter(|r| r[1] == "1")
      .map(|r| r[col].parse::<f64>().unwrap())
      .collect();
    let lo = probs.iter().copied().fold(1.0, f64::min);
    let hi = probs.iter().copied().fold(0.0, f64::max);
    let kept: Vec<_> = scored
      .iter()
      .filter(|r| (lo..=hi).contains(&r[col].parse().unwrap()))
      .collect();
    assert!(kept.len() < 170);
    let csv = fs::read_to_string(d.path().join(format!("dw{name}_range.csv"))).unwrap();
    let mut lines = csv.lines();
    assert_eq!(
      lines.next().unwrap(),
      format!("source_row,treat,re78,p{name}")
    );
    let b = &matches[18 + i]["data"];
    assert_eq!(b["score"], format!("p{name}"));
    assert_eq!(b["candidate_rows"], kept.len());
    assert_eq!(b["method"]["initial_blocks"], 5);
    assert_eq!(b["matched_treated"], 80);
    assert_eq!(b["matched_controls"], 80);
    for row in kept {
      assert_eq!(
        lines.next().unwrap(),
        [row[0], row[1], row[9], row[col]].join(",")
      );
    }
    assert!(lines.next().is_none());
  }
}

#[test]
fn printed_matching_protects_earlier_exports_and_stops_at_a_conflict() {
  let d = TestDir::new();
  fs::write(d.path().join("nswpsid.csv"), paired_training_rows()).unwrap();
  fs::write(d.path().join("dw02_range.csv"), "keep").unwrap();
  let out = run_example(&d, "--text", "printed_matching.td");
  assert!(!out.status.success());
  assert_eq!(
    fs::read_to_string(d.path().join("dw02_range.csv")).unwrap(),
    "keep"
  );
  assert!(d.path().join("matching_scores.csv").is_file());
  assert!(!d.path().join("dw99_range.csv").exists());
}

#[test]
fn nearest_first_preserves_members_inside_each_radius_and_replays_study_guards() {
  let d = TestDir::new();
  let csv = paired_training_rows();
  fs::write(d.path().join("nswpsid.csv"), &csv).unwrap();
  let out = run_example(&d, "--json", "study.td");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let rows: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  let fits: Vec<_> = rows
    .iter()
    .filter(|r| r["result_type"] == "BinaryLogitResult")
    .collect();
  assert_eq!(fits.len(), 4);
  for (i, r) in fits.iter().enumerate() {
    assert_eq!(r["data"]["include_intercept"], i >= 2);
    assert_eq!(r["data"]["sample"]["total_observations"], 160);
  }
  let matches: Vec<_> = rows
    .iter()
    .filter(|r| r["result_type"] == "PsMatchResult")
    .map(|r| &r["data"])
    .collect();
  assert_eq!(matches.len(), 29);
  for (i, r) in matches.iter().enumerate() {
    assert_eq!(r["matched_treated"], 80);
    if i < 20 && i % 5 == 0 {
      assert_eq!(r["method"]["kind"], "nearest_first");
      assert_eq!(r["matched_controls"], 1);
      assert_eq!(r["observations"][1]["nearest_candidates"], 80);
      assert_eq!(r["observations"][1]["control_indices"], json!([0]));
      assert!(r["equal_treated"]["fixed_weight_se"].is_null());
    } else {
      assert_eq!(r["matched_controls"], 80);
      assert_eq!(r["pairs"], 6400);
      assert!((r["equal_treated"]["difference"].as_f64().unwrap() - 10.).abs() < 1e-9);
      if i < 25 && i % 5 != 0 {
        assert_eq!(r["fallback_treated"], 0);
        assert_eq!(r["method"]["ties"], if i < 20 { "first" } else { "all" });
        assert_eq!(r["observations"][1]["nearest_fallback"], false);
      }
    }
  }
  let export = d.path().join("study_scores.csv");
  let original = fs::read_to_string(&export).unwrap();
  assert_eq!(original.lines().count(), 161);
  assert!(
    original
      .lines()
      .next()
      .unwrap()
      .ends_with("p_raw,p_corrected,p_raw_int,p_corrected_int")
  );
  let out = run_example(&d, "--text", "study.td");
  assert!(!out.status.success());
  assert_eq!(fs::read_to_string(export).unwrap(), original);
}

#[test]
fn matching_script_runs_all_source_variants_on_paired_synthetic_rows() {
  let d = TestDir::new();
  fs::write(d.path().join("nswpsid.csv"), paired_training_rows()).unwrap();
  let script =
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma25p2matching/matching.td");
  let out = tabdat_bin()
    .current_dir(d.path())
    .args(["--json", "-f"])
    .arg(script)
    .output()
    .unwrap();
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let rows: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  let results: Vec<_> = rows
    .iter()
    .filter(|r| r["result_type"] == "PsMatchResult")
    .map(|r| &r["data"])
    .collect();
  assert_eq!(results.len(), 17);
  for (i, r) in results.iter().enumerate() {
    assert_eq!(
      r["score"],
      if i < 6 {
        "p02"
      } else if i < 11 {
        "p02extra"
      } else {
        "p99"
      }
    );
    assert_eq!(r["matched_treated"], 80);
    assert_eq!(r["matched_controls"], 80);
    assert_eq!(r["pairs"], 6400);
    assert!((r["equal_treated"]["difference"].as_f64().unwrap() - 10.).abs() < 1e-9);
    assert_eq!(
      r["pair_frequency"].is_object(),
      r["method"]["kind"] == "radius"
    );
  }
  let csv = fs::read_to_string(d.path().join("matching_scores.csv")).unwrap();
  assert_eq!(csv.lines().count(), 161);
  assert!(csv.lines().next().unwrap().ends_with(",p02,p02extra,p99"));
}

#[test]
fn matching_bootstrap_requires_explicit_methods_and_literal_draw_options() {
  use tabdat_domain::{Capability, PsMatchMethod};
  let line = "bootstrap y t x z, model(psmatch) seed(18446744073709551615) alpha(0.01) nearest radii(1e-3 0.1) kernel(0.06) strata(200) comsup";
  let parsed = parse_command(line).unwrap();
  assert_eq!(parsed.effects(), &[CommandEffect::Read]);
  assert!(
    parsed
      .requirements()
      .contains(&Capability::ClassicalStatistics)
  );
  assert!(
    Session::new()
      .execute(parsed.clone())
      .unwrap_err()
      .to_string()
      .contains("bootstrap")
  );
  let Command::PsMatchBootstrap { command } = parsed else {
    panic!()
  };
  assert_eq!(command.seed, u64::MAX);
  assert_eq!(command.replications, 200);
  assert!(command.common_support);
  assert_eq!(command.predictors, ["x", "z"]);
  assert_eq!(
    command.methods,
    [
      PsMatchMethod::Nearest,
      PsMatchMethod::Radius {
        radius: "1e-3".into()
      },
      PsMatchMethod::Radius {
        radius: "0.1".into()
      },
      PsMatchMethod::Kernel {
        bandwidth: "0.06".into()
      },
      PsMatchMethod::Strata {
        initial_blocks: 200,
        alpha: "0.01".into()
      },
    ]
  );
  for bad in [
    "y t, model(psmatch) seed(1) nearest",
    "y t x, model(psmatch) seed(1)",
    "y t x, model(psmatch) nearest",
    "y t x, seed(1) nearest",
    "y t x, seed(1) model(psmatch) model(psmatch) nearest",
    "y t x if x, model(psmatch) nearest seed(1)",
    "y t x, model(psmatch) nearest seed(1 2)",
    "y t x, model(psmatch) nearest seed(1)=2",
    "y t x, model(psmatch) nearest seed(\"1\")",
  ] {
    assert!(parse_command(&format!("bootstrap {bad}")).is_err(), "{bad}");
  }
  for bad in [
    "alpha(.1)",
    "nearest",
    "comsup(1)",
    "cluster(t)",
    "time(t)",
    "noconstant",
    "quantiles(.1 .2)",
    "reps(501)",
    "reps(1)",
    "radii(0)",
    "radii(1.0001)",
    "radii(NaN)",
    "radii(0.1 1e-1)",
    "radii(0.1,0.2)",
    "radii(\"0.1\")",
    "radii(0.1 0.2 0.3 0.4 0.5 0.6)",
    "radius(0.05)",
    "kernel(0)",
    "kernel(1e999)",
    "strata(257)",
    "strata(2 0)",
    "strata(1) alpha(0)",
  ] {
    assert!(
      parse_command(&format!(
        "bootstrap y t x, model(psmatch) nearest seed(1) {bad}"
      ))
      .is_err(),
      "{bad}"
    );
  }
}

fn groups(n: usize) -> String {
  let mut data = "t,x,y,tag\n2,0,,a\n".to_string();
  for i in 0..n {
    let x = 2 * i / n;
    let t = usize::from(i % (n / 2) < n / 8 + n / 4 * x);
    let y = i % 7 + 6 * x + t * (5 + 3 * x);
    data.push_str(&format!("{t},{x},{y},a\n"));
  }
  data
}

#[test]
fn matching_bootstrap_preserves_sample_and_state_on_refit_and_input_errors() {
  let d = TestDir::new();
  let mut s = load(&d, &groups(8));
  run(
    &mut s,
    "sql SELECT *, y::DECIMAL(10,2) AS income, '1.00000000000000000001'::DECIMAL(23,20) AS almost, CASE WHEN y IS NULL THEN 'Infinity'::DOUBLE ELSE y END AS amount FROM active into sample",
  );
  run(&mut s, "regress y x");
  run(&mut s, "estimates store saved");
  let before = s.state();
  for outcome in ["income", "amount"] {
    let result = run(
      &mut s,
      &format!("bootstrap {outcome} t x, model(psmatch) seed(0) reps(2) strata(2) comsup"),
    );
    let ExecutionResult::PsMatchBootstrap(b) = result else {
      panic!()
    };
    assert_eq!(b.candidate_rows, 9);
    assert_eq!(b.complete_indices, (1..=8).collect::<Vec<_>>());
    assert_eq!(b.bootstrap.draws[0].indices, [7, 7, 4, 2, 2, 2, 6, 1]);
    assert!(b.bootstrap.draws.iter().all(|d| d.refitted_logit.is_none()));
    assert_eq!(s.state(), before);
  }
  for (vars, why) in [
    ("y t x", "replication 2:"),
    ("y almost x", "treatment"),
    ("x t x", "repeated"),
    ("y t bad", "unknown"),
    ("y t tag", "numeric"),
  ] {
    let parsed = parse_command(&format!(
      "bootstrap {vars}, model(psmatch) seed(1) reps(2) nearest"
    ))
    .unwrap();
    let message = s.execute(parsed).unwrap_err().to_string();
    assert!(message.contains(why), "{message}");
    assert_eq!(s.state(), before);
  }
  run(&mut s, "predict fitted");
  run(&mut s, "estimates table saved");
}

#[test]
fn matching_bootstrap_cli_labels_spread_and_round_trips_the_seed() {
  let d = TestDir::new();
  fs::write(d.path().join("x.csv"), groups(64)).unwrap();
  fs::write(d.path().join("audit.td"),"use x.csv\nbootstrap y t x, model(psmatch) seed(42) reps(6) nearest radii(0.58) kernel(0.3) strata(2) comsup\nbootstrap y t x, model(psmatch) seed(18446744073709551615) reps(2) nearest\n").unwrap();
  let script = |mode: &str| {
    let out = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "audit.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{} {}",
      String::from_utf8_lossy(&out.stderr),
      String::from_utf8_lossy(&out.stdout)
    );
    String::from_utf8(out.stdout).unwrap()
  };
  let text = script("--text");
  for part in [
    "fixed scores and blocks",
    "refitted logit",
    "Pair frequency",
    "SD 1.303960",
    "p2.5 8.519867",
    "Descriptive draws only",
    "can fail for nearest-neighbor",
  ] {
    assert!(text.contains(part), "{part}: {text}");
  }
  let rows = script("--json");
  assert_eq!(rows, script("--json"));
  let result: Vec<Value> = rows
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .filter(|v: &Value| v["result_type"] == "PsMatchBootstrapResult")
    .collect();
  assert_eq!(result.len(), 2);
  let b = &result[0]["data"];
  assert_eq!(b["seed"], "42");
  assert_eq!(b["sd_denominator"], 5);
  assert_eq!(b["quantile_method"], "type_7");
  assert_eq!(b["comparisons"][1]["method"]["radius"], 0.58);
  assert_eq!(b["draws"][1]["measurements"][1]["pairs"], 334);
  assert_eq!(b["draws"][0]["indices"][0], 31);
  assert_eq!(result[1]["data"]["seed"], u64::MAX.to_string());
  for flag in ["--describe-command", "--help-topic"] {
    let out = tabdat_bin()
      .args(["--json", flag, "bootstrap"])
      .output()
      .unwrap();
    assert!(out.status.success());
    let row: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(row["data"].to_string().contains("model(psmatch)"));
  }
}
