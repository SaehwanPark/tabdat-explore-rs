mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};
const SCRIPT: &str = include_str!("../examples/mma17p4duration/ui_contrasts.td");
#[test]
fn run_original_four_designs_and_match_r_profile_and_joint_wald_references() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("run.td"), SCRIPT).unwrap();
  let run = |mode: &str| {
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "run.td"])
      .output()
      .unwrap()
  };
  let json = run("--json");
  assert!(
    json.status.success(),
    "{}",
    String::from_utf8_lossy(&json.stderr)
  );
  fs::write(dir.path().join("out.json"), json.stdout).unwrap();
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
  let audit = Command::new("python3")
    .current_dir(dir.path())
    .arg("-B")
    .arg(repo.join("examples/mma17p4duration/check_ui_contrasts.py"))
    .arg("out.json")
    .arg(repo.join("tests/fixtures/duration_contrasts/expected.csv"))
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  assert!(String::from_utf8_lossy(&audit.stdout).contains("56 R checks"));
  let text = run("--text");
  assert!(text.status.success());
  let body = String::from_utf8_lossy(&text.stdout);
  for key in [
    "Hazard ratio contrast",
    "Test of HR = 1",
    "Delta SE on ratio scale",
    "Log ratio",
    "chi-square(3)",
    "chi-square(2)",
  ] {
    assert_eq!(body.matches(key).count(), 4, "{key}");
  }
}
#[test]
fn discover_and_reject_unsupported_ratios_before_later_commands() {
  for flag in ["--describe-command", "--help-topic"] {
    let output = tabdat_bin()
      .args(["--json", flag, "lincom"])
      .output()
      .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(", hr"));
  }
  let dir = TestDir::new();
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("bad.td"),"use duration.csv\nstreg spell age, failure(censor1) dist(weibull)\nlincom age + lnshape, hr\nexport later.csv\n").unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "bad.td"])
    .output()
    .unwrap();
  assert!(!out.status.success() && !dir.path().join("later.csv").exists());
}
