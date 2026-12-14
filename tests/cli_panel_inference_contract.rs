mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

const SCRIPT: &str = include_str!("../examples/mma24p1olscluster/profiles.td");
const INPUT: &str = include_str!("fixtures/mma24_household_re/interior_input.csv");

#[test]
fn eight_panel_designs_match_r_and_predict_current_household_profiles() {
  let dir = TestDir::new();
  fs::write(dir.path().join("vietnam.csv"), INPUT).unwrap();
  fs::write(dir.path().join("run.td"), SCRIPT).unwrap();
  let run = |mode: &str| {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "run.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
  };
  let report = dir.path().join("panel_profiles.csv");
  fs::write(dir.path().join("events"), run("--json")).unwrap();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  let audit = Command::new("python3")
    .current_dir(dir.path())
    .arg("-B")
    .arg(root.join("examples/mma24p1olscluster/check_profiles.py"))
    .args(["events", "panel_profiles.csv"])
    .arg(root.join("tests/fixtures/panel-inference"))
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  assert!(String::from_utf8_lossy(&audit.stdout).contains("6336 R checks"));
  let json_rows = fs::read(&report).unwrap();
  fs::remove_file(&report).unwrap();
  let body = String::from_utf8(run("--text")).unwrap();
  assert_eq!(
    body.matches("asymptotic standard-normal reference").count(),
    10
  );
  assert_eq!(body.matches("t reference; residual df").count(), 6);
  assert_eq!(fs::read(report).unwrap(), json_rows);
}

#[test]
fn report_the_missing_fe_intercept_variance_before_export() {
  let dir = TestDir::new();
  fs::write(dir.path().join("vietnam.csv"), INPUT).unwrap();
  fs::write(dir.path().join("bad.td"),"use vietnam.csv\npanel commune source_row\nxtreg lnexp12m lnhhexp age sex hhsize farm educ, fe robust\npredict bad, xb interval\nexport later.csv\n").unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "bad.td"])
    .output()
    .unwrap();
  assert!(!out.status.success() && !dir.path().join("later.csv").exists());
  let error = String::from_utf8_lossy(&out.stderr);
  assert!(
    error.contains("bad.td:4") && error.contains("intercept"),
    "{error}"
  );
  for topic in ["xtreg", "lincom", "predict", "test"] {
    let out = tabdat_bin()
      .args(["--json", "--help-topic", topic])
      .output()
      .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("xtreg"));
  }
}
