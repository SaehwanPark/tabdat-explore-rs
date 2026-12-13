mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

fn data(t: usize, n: usize) -> String {
  let mut d = "treat,age,edu,black,hisp,married,nodegree,re74,re75,re78,u74,u75\n".to_string();
  for i in 0..n {
    let y = 100 + 3 * t + (1 + t) * (i % 5);
    d.push_str(&format!("{t},28,11,0,0,1,1,0,41,{y},0,1\n"));
  }
  d
}

fn trial(controls: &str, treated: &str) -> TestDir {
  let d = TestDir::new();
  fs::write(d.path().join("nswre74_control.csv"), controls).unwrap();
  fs::write(d.path().join("nswre74_treated.csv"), treated).unwrap();
  // The public DTA inputs are verified out of tree. Only swap file extensions
  // for these synthetic fixtures, retaining all table names and transformations.
  let program = include_str!("../examples/mma25p3extra/experiment.td").replace(".dta", ".csv");
  fs::write(d.path().join("trial.td"), program).unwrap();
  d
}

fn run(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", "trial.td"])
    .output()
    .unwrap()
}

#[test]
fn trial_checks_group_means_covariance_and_source_positions() {
  let d = trial(&data(0, 260), &data(1, 185));
  let out = run(&d, "--json");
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
  let result = |name: &str| {
    rows
      .iter()
      .filter(|r| r["result_type"] == name)
      .map(|r| &r["data"])
      .collect::<Vec<_>>()
  };
  let stats = result("SummarizeResult");
  assert_eq!(stats.len(), 3);
  for (b, n) in stats.iter().zip([445, 260, 185]) {
    assert_eq!(b["rows"][9]["count"], n);
  }
  let models = &result("EstimateTableResult")[0]["models"];
  let classic = (260. * 2. + 185. * 8.) / 443. * (1. / 260. + 1. / 185.);
  let hc1 = 445. / 443. * (2. / 260. + 8. / 185.);
  for (j, v) in [classic, hc1].into_iter().enumerate() {
    let m = &models[j];
    assert_eq!(
      m["sample"]["retained_indices"],
      json!((0..445).collect::<Vec<_>>())
    );
    assert_eq!(m["inference_degrees_of_freedom"], 443);
    assert!((m["coefficients"][1]["value"].as_f64().unwrap() - 5.).abs() < 1e-10);
    assert!((m["covariance_matrix"][1][1].as_f64().unwrap() - v).abs() < 1e-10);
  }
  let path = d.path().join("trial_predictions.csv");
  let csv = fs::read_to_string(&path).unwrap();
  assert_eq!(csv.lines().count(), 446);
  for (i, line) in csv.lines().skip(1).enumerate() {
    let v: Vec<f64> = line.split(',').map(|v| v.parse().unwrap()).collect();
    let t = usize::from(i >= 260);
    assert_eq!(v[0], (i + 1 - 260 * t) as f64);
    assert_eq!(v[1], t as f64);
    assert!((v[13] - (102. + 5. * t as f64)).abs() < 1e-10);
  }
  assert!(!run(&d, "--text").status.success());
  assert_eq!(fs::read_to_string(path).unwrap(), csv);
}

#[test]
fn trial_rejects_reversed_arms_bad_indicators_and_missing_income_before_fitting() {
  for (a, b) in [
    (data(0, 259), data(1, 185)),
    (data(1, 260), data(0, 185)),
    (data(0, 260).replacen(",0,1\n", ",1,1\n", 1), data(1, 185)),
    (data(0, 260), data(1, 185).replacen(",103,", ",,", 1)),
  ] {
    let d = trial(&a, &b);
    let out = run(&d, "--json");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success());
    assert!(!stdout.contains("RegressionResult"));
    let stop: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(stop["error"]["line"], 7);
    assert_eq!(stop["error"]["message"], "sql failed");
    assert!(!d.path().join("trial_predictions.csv").exists());
  }
}

fn comparison(dir: &TestDir, data: &str, script: &str) -> Output {
  fs::write(dir.path().join("propensity_cps.csv"), data).unwrap();
  fs::write(
    dir.path().join("cps_design.td"),
    include_str!("../examples/mma25p3extra/cps_design.td").replace(".dta", ".csv"),
  )
  .unwrap();
  fs::write(dir.path().join("cps.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "cps.td"])
    .output()
    .unwrap()
}

const CPS: &str = include_str!("../examples/mma25p3extra/cps.td");

fn synthetic_cps() -> String {
  use std::fmt::Write;
  let mut s = "treat,age,edu,black,hisp,married,nodegree,re74,re75,re78,u74,u75\n".to_string();
  let mut state = 17_u64;
  let mut next = |n: u64| {
    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    (state >> 32) % n
  };
  let mut profiles = Vec::new();
  for i in 0..16177 {
    let t = usize::from(i < 185);
    // Repeat each treated profile once among the controls to make the strict
    // radius and nearest matches known. Other controls have higher earnings.
    let (age, edu, black, hisp, married, a, b) = if (185..370).contains(&i) {
      profiles[i - 185]
    } else {
      let high = i >= 370;
      let age = 17 + next(if high { 39 } else { 27 });
      let edu = 5 + next(14);
      let a = if next(if high { 12 } else { 3 }) == 0 {
        0
      } else {
        1 + next(18000)
      };
      let b = if next(if high { 10 } else { 3 }) == 0 {
        0
      } else {
        1 + next(12000)
      };
      (age, edu, next(2), next(2), next(2), a, b)
    };
    if t == 1 {
      profiles.push((age, edu, black, hisp, married, a, b));
    }
    writeln!(
      s,
      "{t},{age},{edu},{black},{hisp},{married},{},{a},{b},{},{},{}",
      u8::from(edu < 12),
      t * 10,
      u8::from(a > 0),
      u8::from(b > 0)
    )
    .unwrap();
  }
  s
}

#[test]
fn cps_runs_all_designs_with_known_treatment_contrasts() {
  let dir = TestDir::new();
  let out = comparison(&dir, &synthetic_cps(), CPS);
  let stdout = String::from_utf8(out.stdout).unwrap();
  assert!(
    out.status.success(),
    "{:?} {}",
    String::from_utf8_lossy(&out.stderr),
    stdout
      .lines()
      .last()
      .unwrap_or("")
      .chars()
      .take(300)
      .collect::<String>()
  );
  let (mut balance, mut outcomes) = (0, 0);
  for line in stdout.lines() {
    let row: Value = serde_json::from_str(line).unwrap();
    let data = &row["data"];
    match row["result_type"].as_str().unwrap() {
      "PsBalanceResult" => {
        assert_eq!(data["initial_blocks"], 5);
        assert_eq!(data["candidate_rows"], 16177);
        assert_eq!(data["common_support"], balance % 2 == 0);
        balance += 1;
      }
      "PsMatchResult" => {
        assert_eq!(data["matched_treated"], 185);
        assert_eq!(data["score"], ["pdw02", "pdw99", "pbi02"][outcomes / 4]);
        assert_eq!(
          data["method"]["kind"],
          ["nearest", "radius", "kernel", "strata"][outcomes % 4]
        );
        assert_eq!(data["equal_treated"]["difference"], 10.);
        if outcomes % 4 == 1 {
          assert_eq!(data["pair_frequency"]["difference"], 10.);
        }
        outcomes += 1;
      }
      _ => {}
    }
  }
  assert_eq!((balance, outcomes), (6, 12));
  let csv = fs::read_to_string(dir.path().join("cps_scores.csv")).unwrap();
  assert_eq!(csv.lines().count(), 16178);
  let header: Vec<_> = csv.lines().next().unwrap().split(',').collect();
  let index = |name: &str| header.iter().position(|col| *col == name).unwrap();
  let (dw02, dw99) = (index("pdw02"), index("pdw99"));
  for (i, line) in csv.lines().skip(1).enumerate() {
    let v: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
    assert_eq!(v[0], (i + 1) as f64);
    assert_eq!(v[1], f64::from(i < 185));
    assert_eq!(v[11] + v[13], 1.);
    assert_eq!(v[12] + v[14], 1.);
    assert!((v[dw02] - v[dw99]).abs() < 1e-11);
  }
}

#[test]
fn cps_rejects_out_of_order_rows_and_missing_earnings_before_logit() {
  let good = synthetic_cps();
  let first = good.lines().nth(1).unwrap();
  let mut missing: Vec<_> = first.split(',').collect();
  missing[9] = "";
  for broken in [
    good.replacen("\n1,", "\n0,", 1),
    good.replacen(first, &missing.join(","), 1),
  ] {
    let d = TestDir::new();
    let out = comparison(&d, &broken, CPS);
    assert!(!out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("sql failed"));
    assert!(!stdout.contains("BinaryLogitResult"));
    assert!(!d.path().join("cps_scores.csv").exists());
  }
}

#[test]
fn cps_resampling_shares_eligible_copies_after_predictor_permutation() {
  let d = TestDir::new();
  let script = include_str!("../examples/mma25p3extra/cps_bootstrap.td");
  assert_eq!(script.matches("reps(200)").count(), 3);
  let out = comparison(
    &d,
    &synthetic_cps(),
    &script.replace("reps(200)", "reps(2)"),
  );
  let stdout = String::from_utf8(out.stdout).unwrap();
  assert!(
    out.status.success(),
    "{:?} {}",
    String::from_utf8_lossy(&out.stderr),
    stdout
      .lines()
      .last()
      .unwrap_or("")
      .chars()
      .take(260)
      .collect::<String>()
  );
  let actual: Vec<_> = stdout
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .filter(|v| v["result_type"] == "PsMatchBootstrapResult")
    .collect();
  assert_eq!(actual.len(), 3);
  let reference = actual[0]["data"]["draws"].as_array().unwrap();
  assert_eq!(reference.len(), 2);
  for (i, r) in actual.iter().enumerate() {
    let b = &r["data"];
    assert_eq!(b["seed"], "10101");
    assert_eq!(b["candidate_rows"], 16177);
    assert_eq!(b["comparisons"].as_array().unwrap().len(), 4);
    for c in b["comparisons"].as_array().unwrap() {
      assert_eq!(c["original"]["equal_treated"], 10.);
      assert_eq!(c["equal_treated"]["sample_sd"], 0.);
      assert!(c["equal_treated"]["original_over_sd"].is_null());
    }
    let draws = b["draws"].as_array().unwrap();
    assert_eq!(draws.len(), reference.len());
    for (draw, base) in draws.iter().zip(reference) {
      assert_eq!(draw["indices"].as_array().unwrap().len(), 16177);
      assert_eq!(draw["indices"], base["indices"]);
      assert_eq!(draw["measurements"][1]["pair_frequency"], 10.);
      if i == 1 {
        assert_eq!(draw["measurements"], base["measurements"]);
      }
    }
  }
}
