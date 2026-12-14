mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

const HOUSEHOLDS: &str = "sex,age,comped98,farm,hhsize,commune,lhhexp1,lhhex12m\n\
  1,40,2,0,3,8,2,0\n2,41,4,1,5,8,3,\n2,42,3,1,6,9,1,5\n";
const SCHOOLING: &str = "sex,age,educyr98,farm,urban98,hhsize,lhhexp1,lhhex12m\n\
  1,40,5.75,0,0,3,2,0\n2,41,12,1,1,5,3,\n2,42,8,1,0,6,1,5\n";
const PEOPLE: &str = "COMPED98,SEX,AGE,MARRIED,ILLDUM,INJDUM,ILLDAYS,ACTDAYS,PHARVIS,HLTHINS,lnhhinc,commune\n\
   2,1,3,0,2,0,4,0,1,0,2,8\n,,,,,,,,,,,\n3,0,2.5,1,0,1,0,2,3,1,1,9\n";

fn run(h: &str, q: &str, p: &str, mode: &str) -> (TestDir, Output) {
  let dir = TestDir::new();
  let root = dir.path();
  for (name, input) in [("h.csv", h), ("q.csv", q), ("p.csv", p)] {
    fs::write(root.join(name), input).unwrap();
  }
  fs::create_dir(root.join("hh")).unwrap();
  fs::create_dir(root.join("mma24p2poiscluster")).unwrap();
  for (name, script, file, input) in [
    (
      "hh/summary_comparison.td",
      include_str!("../examples/mma24p1olscluster/summary_comparison.td"),
      "qreg0902.dta",
      "q.csv",
    ),
    (
      "hh/household_source.td",
      include_str!("../examples/mma24p1olscluster/household_source.td"),
      "vietnam_ex1.dta",
      "h.csv",
    ),
    (
      "mma24p2poiscluster/individual_source.td",
      include_str!("../examples/mma24p2poiscluster/individual_source.td"),
      "vietnam_ex2.dta",
      "p.csv",
    ),
  ] {
    fs::write(root.join(name), script.replace(file, input)).unwrap();
  }
  let out = tabdat_bin()
    .current_dir(root)
    .args([mode, "-f", "hh/summary_comparison.td"])
    .output()
    .unwrap();
  (dir, out)
}

const FILES: [&str; 3] = [
  "individual_positions.csv",
  "household_positions.csv",
  "source_moments.csv",
];

#[test]
fn summaries_compare_original_definitions_samples_and_missingness_in_both_modes() {
  let mut reports = vec![];
  for mode in ["--json", "--text"] {
    let (dir, out) = run(HOUSEHOLDS, SCHOOLING, PEOPLE, mode);
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
      out.status.success(),
      "{stdout}\n{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let files = FILES.map(|f| fs::read_to_string(dir.path().join(f)).unwrap());
    assert_eq!(files[0].lines().nth(2), Some("2,blank,,,,,,,,,,,,,"));
    assert!(files[1].contains("2,8,,3.0,41.0,2,1,5,1,4,1,12.0,"));
    assert_eq!(files[2].lines().count(), 47);
    reports.push(files);
    if mode == "--text" {
      assert!(stdout.contains("urban_farms") && stdout.contains("before_blank"));
      continue;
    }
    let r: Vec<Value> = stdout
      .lines()
      .map(|l| serde_json::from_str(l).unwrap())
      .collect();
    assert_eq!(r[3]["data"]["rows"], json!([[3, 2, 1, 2]]));
    assert_eq!(r[9]["data"]["rows"], json!([[3, 1, 1]]));
    assert_eq!(r[13]["data"]["rows"], json!([[3, 2]]));
    assert_eq!(r[26]["data"]["unique_groups"], 46);
    let rows = r[27]["data"]["rows"].as_array().unwrap();
    let has = |cohort: &str, variable: &str, n: u32, mean: f64| {
      rows
        .iter()
        .any(|a| a[1] == cohort && a[2] == variable && a[3] == n && a[4] == mean)
    };
    assert!(has("available", "sex", 3, 5. / 3.));
    assert!(has("available", "female", 3, 2. / 3.));
    assert!(has("available", "lnexp12m", 2, 2.5));
    assert!(has("observed_log", "educ_years", 2, 6.875));
    assert!(has("observed_log", "farm", 2, 0.5));
    assert!(has("observed_log", "urban", 2, 0.0));
    assert!(has("available", "pharvis", 2, 2.0));
    assert!(rows.iter().any(|x| x
      == &json!([
        "individual",
        "before_blank",
        "pharvis",
        1,
        1.0,
        null,
        1.0,
        1.0
      ])));
  }
  assert_eq!(reports[0], reports[1]);
}

fn fail(h: &str, q: &str, p: &str) {
  let (dir, out) = run(h, q, p, "--json");
  let stdout = String::from_utf8(out.stdout).unwrap();
  assert!(
    !out.status.success() && stdout.contains("ScriptError"),
    "{stdout}"
  );
  assert!(FILES.iter().all(|f| !dir.path().join(f).exists()));
}

#[test]
fn positional_checks_reject_changes_to_each_shared_field_extra_rows_and_malformed_codes() {
  for change in [
    "2,40,5.75,0,0,3,2,0",
    "1,42,5.75,0,0,3,2,0",
    "1,40,5.75,1,0,3,2,0",
    "1,40,5.75,0,0,4,2,0",
    "1,40,5.75,0,0,3,2.01,0",
    "1,40,5.75,0,0,3,2,",
    "1,40,-1,0,0,3,2,0",
    "1,40,5.75,0,2,3,2,0",
  ] {
    fail(
      HOUSEHOLDS,
      &SCHOOLING.replace("1,40,5.75,0,0,3,2,0", change),
      PEOPLE,
    );
  }
  fail(
    HOUSEHOLDS,
    &format!("{SCHOOLING}1,41,9,0,0,4,3,0\n"),
    PEOPLE,
  );
  fail(
    HOUSEHOLDS,
    &SCHOOLING.replace("2,42,8,1,0,6,1,5\n", ""),
    PEOPLE,
  );
  fail(
    &format!("{HOUSEHOLDS}1,40,4,0,3,5,2,0\n"),
    &format!("{SCHOOLING}1,40,7,0,1,3,2,0\n"),
    PEOPLE,
  );
}

#[test]
fn invalid_household_or_individual_values_fail_before_either_export() {
  for change in [
    "0,40,2,0,3,8,2,0",
    "1,40,2,0,3,0,2,0",
    "1,40,2,0,3,8,800,0",
    "1,40,2,0,3,8,-900,0",
    "1,40,2,0,3,8,2,inf",
  ] {
    fail(
      &HOUSEHOLDS.replace("1,40,2,0,3,8,2,0", change),
      SCHOOLING,
      PEOPLE,
    );
  }
  fail(
    HOUSEHOLDS,
    SCHOOLING,
    &PEOPLE.replace("2,1,3,0", "2,1,900,0"),
  );
}
