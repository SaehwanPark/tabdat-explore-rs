mod common;

use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Output};

const CELLS: &str = include_str!("../examples/mma25p1treatment/training_cells.td");
const MASTER: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/examples/mma25p1treatment/training.td"
);

fn cell_data(bad: &str) -> String {
  let mut data = String::from(
    "coding,source_row,treat,re78,score,kept,stratum,cell,age_s,age_sq,educ_s,nodegree,black,hisp,re74_s,re75_s\n",
  );
  let mut state = 121_u64;
  let mut draw = || {
    state = state * 16807 % 2_147_483_647;
    state as i32
  };
  for cell in 1..=20 {
    let coding = if cell <= 10 { "original" } else { "corrected" };
    let bin = (cell - 1) % 10 + 1;
    for i in 0..40 {
      let id = (bin - 1) * 40 + i + 1;
      let a = draw() % 30 + 18;
      let e = if cell == 10 {
        12 + draw() % 6
      } else {
        7 + draw() % 11
      };
      let black = draw() % 2;
      let hisp = if bin >= 7 {
        1 - black
      } else if cell == 14 {
        0
      } else {
        (1 - black) * (draw() % 2)
      };
      let y74 = if matches!(cell, 10 | 20) {
        0
      } else {
        draw() % 37
      };
      let y75 = if cell == 10 { 0 } else { draw() % 43 };
      let mut t = if cell == 19 { 1 } else { i % 2 };
      if bad == "support" && cell == 19 && i == 2 {
        t = 0;
      }
      if bad == "identified" && cell == 2 {
        t = black;
      }
      let no_degree = i32::from(e < 12 || (bad == "omitted" && cell == 10 && i == 0));
      // A separate intercept and all controls. Adjusted treatment effects
      // are known exactly, including the supported zero for the first bin.
      let y = 7 * cell + 3 * a + a * a - 2 * e + no_degree + 2 * black - hisp + 3 * y74 - y75
        + (bin - 1) * t;
      let score = (f64::from(bin) - 0.5) / 10.;
      data.push_str(&format!("{coding},{id},{t},{y},{score},true,{bin},{cell},{a},{},{e},{no_degree},{black},{hisp},{y74},{y75}\n",a*a));
    }
  }
  data
}

fn cells(path: &Path, bad: &str) -> Output {
  fs::write(path.join("grouped.csv"), cell_data(bad)).unwrap();
  fs::write(path.join("test.td"), format!("use grouped.csv\n{CELLS}")).unwrap();
  tabdat_bin()
    .current_dir(path)
    .args(["--json", "-f", "test.td"])
    .output()
    .unwrap()
}

#[test]
fn controls_and_treated_counts_recover_known_slopes_including_a_zero() {
  let dir = TestDir::new();
  let path = dir.path();
  let output = cells(path, "");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let bins = fs::read_to_string(path.join("training_bins.csv")).unwrap();
  assert_eq!(bins.lines().count(), 21);
  for (i, r) in bins.lines().skip(1).enumerate() {
    let fields: Vec<_> = r.split(',').collect();
    if i == 18 {
      assert_eq!(fields[4], "no_control");
      assert_eq!(fields[9], "");
      assert_eq!(fields[10], "0");
      continue;
    }
    assert_eq!(fields[4], "supported");
    // Residualization and summation of outcomes up to a few thousand.
    assert!((fields[9].parse::<f64>().unwrap() - (i % 10) as f64).abs() < 1e-8);
    assert_eq!(fields[10], "20");
  }
  let summary = fs::read_to_string(path.join("training_totals.csv")).unwrap();
  assert_eq!(summary.lines().count(), 3);
  for (line, expected) in summary.lines().skip(1).zip([4.5, 37. / 9.]) {
    let row: Vec<_> = line.split(',').collect();
    assert!((row[7].parse::<f64>().unwrap() - expected).abs() < 1e-8);
    assert_eq!(row[8], "");
  }
  let members = fs::read_to_string(path.join("training_members.csv")).unwrap();
  assert_eq!(
    members.lines().skip(1).filter(|l| l.ends_with(',')).count(),
    40
  );
}

#[test]
fn changed_support_control_spans_and_unidentified_treatment_are_rejected() {
  for bad in ["support", "omitted", "identified"] {
    let dir = TestDir::new();
    let output = cells(dir.path(), bad);
    assert!(!output.status.success(), "{bad}");
    assert!(!dir.path().join("training_totals.csv").exists());
  }
  let dir = TestDir::new();
  let path = dir.path();
  let file = path.join("training_totals.csv");
  fs::write(&file, "owner").unwrap();
  assert!(!cells(path, "").status.success());
  assert_eq!(fs::read_to_string(file).unwrap(), "owner");
  assert!(!path.join("training_bins.csv").exists());
}

#[test]
fn invalid_people_stop_the_combined_workflow_before_any_export() {
  let dir = TestDir::new();
  let path = dir.path();
  let input = "source_row,treat,age,educ,black,hisp,marr,re74,re75,re78,u74_source,u75_source\n1,1,40,12,1,0,0,0,0,1000,1,1\n1,0,20,8,0,1,0,0,0,2000,1,1\n";
  let file = path.join("nswpsid.csv");
  fs::write(&file, input).unwrap();
  let output = tabdat_bin()
    .current_dir(path)
    .args(["--json", "-f", MASTER])
    .output()
    .unwrap();
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("comparison.td"));
  assert_eq!(fs::read_to_string(file).unwrap(), input);
  assert_eq!(fs::read_dir(path).unwrap().count(), 1);
}
