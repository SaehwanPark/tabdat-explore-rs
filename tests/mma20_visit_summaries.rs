mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, process::Output};

const INPUT: &str = "zper,year,mdvis,logc,idp,lpi,fmde,linc,lfam,xage,female,child,fchild,black,educdec,physlm,disea,hlthg,hlthf,hlthp
10,1,0,0,1,1,0,2,3,17,1,1,1,0,10,0,1,0,0,0
10,2,20,0,1,1,0,2,3,18,1,0,0,0,10,0,1,0,0,0
11,1,100,0,1,1,0,2,3,17,1,1,1,0,,0,1,0,0,0
12,1,21,0,1,1,0,2,3,17,1,1,1,0.5,12,0.25,1.25,0,1,0
13,2,22,0,1,1,0,2,3,17,1,1,1,1,11,1,1,1,0,0
13,3,77,0,1,1,0,2,3,18,1,0,0,1,11,1,1,1,0,0
14,1,21,0,1,1,0,2,3,17,0,1,0,0,11,0,1,0,0,1
";

fn run(dir: &TestDir, mode: &str, input: &str) -> Output {
  // The linked R audit covers original DTA precision. Substitute a local fixture only for I/O.
  let script = include_str!("../examples/mma20p1count/visits.td").replacen(
    "use randdata.dta",
    "use randdata.csv",
    1,
  );
  fs::write(dir.path().join("visits.td"), script).unwrap();
  fs::write(dir.path().join("randdata.csv"), input).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "visits.td"])
    .output()
    .unwrap()
}

#[test]
fn rand_visits_keep_source_positions_boundary_ties_and_fractional_inputs() {
  let json_dir = TestDir::new();
  let text_dir = TestDir::new();
  let out = run(&json_dir, "--json", INPUT);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stdout)
  );
  let text = run(&text_dir, "--text", INPUT);
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(events.len(), 16);
  assert_eq!(events[3]["data"]["rows"], json!([[6, 4, 3]]));
  let tail = &events[6]["data"]["rows"][0];
  assert_eq!(tail[0].as_f64(), Some(161.0));
  assert_eq!(tail[1].as_f64(), Some(77.0));
  assert_eq!(tail[2], 2);
  assert_eq!(tail[3], 2);
  assert!((tail[4].as_f64().unwrap() - 100.0 / 3.0).abs() < 1e-12);
  assert_eq!(tail[5], 4);
  assert!((tail[6].as_f64().unwrap() - 200.0 / 3.0).abs() < 1e-12);
  let frequencies = events[10]["data"]["rows"].as_array().unwrap();
  assert_eq!(frequencies.len(), 5);
  assert_eq!(frequencies[2][0], 21);
  assert_eq!(frequencies[2][1], 2);
  assert_eq!(frequencies[4][3], 100.0);
  let stats = events[14]["data"]["rows"].as_array().unwrap();
  assert_eq!(stats.len(), 18);
  for (i, name) in [(11, "BLACK"), (13, "PHYSLIM"), (14, "NDISEASE")] {
    assert_eq!(stats[i][0], name);
    assert_eq!(stats[i][1], 6);
    assert_eq!(stats[i][6], 1);
  }
  assert_eq!(stats[12][2], 65.0 / 6.0);
  assert!((stats[12][3].as_f64().unwrap() - (17.0_f64 / 30.0).sqrt()).abs() < 1e-14);
  for kind in ["sample", "tail", "frequencies", "statistics"] {
    let path = format!("visit_{kind}.csv");
    let data = fs::read_to_string(json_dir.path().join(&path)).unwrap();
    assert_eq!(
      data,
      fs::read_to_string(text_dir.path().join(&path)).unwrap()
    );
    if kind == "sample" {
      let positions: Vec<_> = data
        .lines()
        .skip(1)
        .map(|s| s.split(',').next().unwrap())
        .collect();
      assert_eq!(positions, ["1", "2", "4", "5", "6", "7"]);
    }
  }
}

#[test]
fn rand_visits_reject_duplicate_keys_invalid_indicators_and_bad_counts_before_export() {
  for (original, replacement) in [
    ("10,2,20,", "10,1,20,"),
    ("10,2,20,", "10,2,20.5,"),
    ("10,2,20,", "10,2,-1,"),
    ("10,2,20,", "10,2,,"),
    (",18,1,0,0,", ",18,1,1,1,"),
    ("1.25,0,1,0", "1.25,0,1,1"),
    (",0.5,12,", ",1.5,12,"),
  ] {
    let dir = TestDir::new();
    let input = INPUT.replacen(original, replacement, 1);
    assert_ne!(input, INPUT);
    let output = run(&dir, "--json", &input);
    assert!(!output.status.success(), "{replacement}");
    assert_eq!(
      fs::read_to_string(dir.path().join("randdata.csv")).unwrap(),
      input
    );
    assert!(!dir.path().join("visit_sample.csv").exists());
  }
  let dir = TestDir::new();
  let file = dir.path().join("visit_tail.csv");
  fs::write(&file, "previous").unwrap();
  assert!(!run(&dir, "--text", INPUT).status.success());
  assert_eq!(fs::read_to_string(file).unwrap(), "previous");
  assert!(dir.path().join("visit_sample.csv").exists());
  assert!(!dir.path().join("visit_frequencies.csv").exists());
}
