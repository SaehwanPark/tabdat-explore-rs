mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

const HEADER: &str =
  "COMPED98,SEX,AGE,MARRIED,ILLDUM,INJDUM,ILLDAYS,ACTDAYS,PHARVIS,HLTHINS,lnhhinc,commune";
const BLANK: &str = ",,,,,,,,,,,";

fn row(visits: &str) -> String {
  format!("4,1,3.5,0,1,0,5,0,{visits},0,2.5,1")
}

fn prepare(rows: &[String]) -> TestDir {
  let d = TestDir::new();
  // Use the same physical positions and column names with a small numeric
  // CSV fixture. The independent audit uses the authors' original binary.
  let source = include_str!("../examples/mma24p2poiscluster/individual_source.td")
    .replace("vietnam_ex2.dta", "input.csv");
  fs::write(
    d.path().join("input.csv"),
    format!("{HEADER}\n{}\n", rows.join("\n")),
  )
  .unwrap();
  fs::write(d.path().join("individual_source.td"), source).unwrap();
  fs::write(
    d.path().join("visit_counts.td"),
    include_str!("../examples/mma24p2poiscluster/visit_counts.td"),
  )
  .unwrap();
  d
}

fn run(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", "visit_counts.td"])
    .output()
    .unwrap()
}

#[test]
fn visit_counts_use_observed_denominators_and_preserve_the_separator() {
  let mut runs = vec![];
  for mode in ["--text", "--json"] {
    let d = prepare(&[
      row("10"),
      row("0"),
      BLANK.into(),
      row("31"),
      row("2"),
      row("0"),
    ]);
    let out = run(&d, mode);
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
      out.status.success(),
      "{stdout}\n{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let positions = fs::read_to_string(d.path().join("visit_positions.csv")).unwrap();
    assert_eq!(
      positions,
      "source_row,segment,pharvis,visit_group\n1,before,10,10\n2,before,0,0\n3,blank,,\n4,after,31,10\n5,after,2,2\n6,after,0,0\n"
    );
    let bins = fs::read_to_string(d.path().join("visit_groups.csv")).unwrap();
    assert_eq!(bins.lines().count(), 12);
    runs.push((positions, bins));
    if mode == "--text" {
      assert!(stdout.contains("before_share") && stdout.contains("after_share"));
      continue;
    }
    let data: Vec<Value> = stdout
      .lines()
      .map(|s| serde_json::from_str(s).unwrap())
      .collect();
    assert_eq!(data[2]["data"]["rows"], json!([[6, 3]]));
    assert_eq!(
      data[7]["data"]["rows"],
      json!([
        ["before", 2, 2, 1, 0.5, 0.5],
        ["blank", 1, 0, 0, null, null],
        ["after", 3, 3, 2, 2. / 3., 2. / 3.]
      ])
    );
    let cells = &data[9]["data"]["rows"];
    assert_eq!(cells.as_array().unwrap().len(), 11);
    assert_eq!(cells[0], json!([0, 1, 1, 2, 0.5, 1. / 3., 0.4, 0.5, 0.4]));
    assert_eq!(cells[1], json!([1, 0, 0, 0, 0.0, 0.0, 0.0, 0.5, 0.4]));
    assert_eq!(cells[10], json!([10, 1, 1, 2, 0.5, 1. / 3., 0.4, 1.0, 1.0]));
    assert_eq!(data.last().unwrap()["data"]["table_name"], "individuals");
    assert_eq!(data.last().unwrap()["data"]["dataset"]["row_count"], 6);
  }
  assert_eq!(runs[0], runs[1]);
}

#[test]
fn visit_counts_fail_before_export_for_ambiguous_breaks_or_invalid_records() {
  for rows in [
    vec![row("0"), row("1"), row("2")],
    vec![BLANK.into(), row("1"), row("2")],
    vec![row("1"), row("2"), BLANK.into()],
    vec![row("0"), BLANK.into(), BLANK.into(), row("2")],
    vec![row("0"), BLANK.into(), row("")],
    vec![row("0"), BLANK.into(), row("-1")],
    vec![row("0.5"), BLANK.into(), row("1")],
    vec![row("0"), BLANK.into(), row("2").replace("2.5", "")],
  ] {
    let d = prepare(&rows);
    let out = run(&d, "--json");
    assert!(!out.status.success(), "{rows:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("ScriptError"));
    for f in ["visit_positions.csv", "visit_groups.csv"] {
      assert!(!d.path().join(f).exists());
    }
  }
}

#[test]
fn visit_counts_never_overwrite_or_roll_back_an_earlier_export() {
  for name in ["visit_positions.csv", "visit_groups.csv"] {
    let d = prepare(&[row("1"), BLANK.into(), row("2")]);
    fs::write(d.path().join(name), "keep").unwrap();
    let out = run(&d, "--json");
    assert!(!out.status.success());
    assert_eq!(fs::read_to_string(d.path().join(name)).unwrap(), "keep");
    if name == "visit_positions.csv" {
      assert!(!d.path().join("visit_groups.csv").exists());
    } else {
      assert_eq!(
        fs::read_to_string(d.path().join("visit_positions.csv"))
          .unwrap()
          .lines()
          .count(),
        4
      );
    }
  }
}
