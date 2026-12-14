mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

const SCRIPT: &str = include_str!("../examples/mma04p2qreg/inference.td");
const INPUT: &str = include_str!("fixtures/quantile-inference/input.csv");

#[test]
fn nine_conditional_fits_and_every_current_quantile_interval_match_r() {
  let dir = TestDir::new();
  fs::write(dir.path().join("input.csv"), INPUT).unwrap();
  fs::write(
    dir.path().join("run.td"),
    SCRIPT.replace("vietnam_ex1.dta", "input.csv"),
  )
  .unwrap();
  let run = |mode: &str| {
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "run.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
  };
  let report = dir.path().join("quantile_profiles.csv");
  fs::write(dir.path().join("events"), run("--json")).unwrap();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  let audit = Command::new("python3")
    .current_dir(dir.path())
    .arg("-B")
    .arg(root.join("examples/mma04p2qreg/check_inference.py"))
    .args(["events", "quantile_profiles.csv"])
    .arg(root.join("tests/fixtures/quantile-inference"))
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  assert!(String::from_utf8_lossy(&audit.stdout).contains("3204 R checks"));
  let json_rows = fs::read(&report).unwrap();
  fs::remove_file(&report).unwrap();
  let body = String::from_utf8(run("--text")).unwrap();
  assert_eq!(
    body.matches("asymptotic standard-normal reference").count(),
    18
  );
  for key in ["chi-square(2)", "chi-square(1)"] {
    assert_eq!(body.matches(key).count(), 9);
  }
  assert_eq!(fs::read(report).unwrap(), json_rows);
}

#[test]
fn help_explains_pointwise_limits_and_failed_contrasts_stop_the_script() {
  for (topic, key) in [
    ("qreg", "xb interval"),
    ("lincom", "qreg"),
    ("test", "qreg"),
    ("predict", "qreg"),
  ] {
    let result = tabdat_bin()
      .args(["--json", "--help-topic", topic])
      .output()
      .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains(key));
  }
  let dir = TestDir::new();
  fs::write(dir.path().join("input.csv"), INPUT).unwrap();
  fs::write(dir.path().join("bad.td"),"use input.csv\nqreg lhhex12m lhhexp1 farm hhsize, cluster(commune)\nlincom farm - farm\nexport later.csv\n").unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "bad.td"])
    .output()
    .unwrap();
  assert!(!out.status.success() && !dir.path().join("later.csv").exists());
  let error = String::from_utf8_lossy(&out.stderr);
  assert!(
    error.contains("bad.td:3") && error.contains("variance"),
    "{error}"
  );
}
