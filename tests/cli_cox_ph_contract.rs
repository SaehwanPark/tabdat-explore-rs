mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};
const SCRIPT: &str = include_str!("../examples/mma17p4duration/ph.td");
#[test]
fn four_time_transforms_match_r_and_fit_an_ordinary_terminal() {
  let dir = TestDir::new();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("test.td"), SCRIPT).unwrap();
  let run = |mode: &str| {
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "test.td"])
      .output()
      .unwrap()
  };
  let json = run("--json");
  assert!(
    json.status.success(),
    "{}",
    String::from_utf8_lossy(&json.stderr)
  );
  fs::write(dir.path().join("ph.json"), json.stdout).unwrap();
  let out = Command::new("python3")
    .arg("-B")
    .arg(root.join("examples/mma17p4duration/check_ph.py"))
    .arg("ph.json")
    .arg(root.join("tests/fixtures/cox/ph.csv"))
    .current_dir(dir.path())
    .output()
    .unwrap();
  assert!(out.status.success(), "{out:?}");
  assert!(String::from_utf8_lossy(&out.stdout).contains("164 tests"));
  let text = run("--text");
  assert!(text.status.success());
  let body = String::from_utf8_lossy(&text.stdout);
  assert_eq!(body.matches("Time transform").count(), 4);
  for block in body.split("Cox proportional hazards score test").skip(1) {
    assert!(block.contains("Global") && block.contains("multiple comparisons"));
    assert!(block.lines().all(|l| l.chars().count() <= 80));
  }
  for flag in ["--help-topic", "--describe-command"] {
    let info = tabdat_bin()
      .args(["--json", flag, "estat"])
      .output()
      .unwrap();
    assert!(info.status.success() && String::from_utf8_lossy(&info.stdout).contains("phtest"));
  }
}
#[test]
fn a_sandwich_fit_cannot_be_silently_reinterpreted_as_model_based() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("bad.td"),
    "use duration.csv\nstcox spell age, failure(censor1) robust\nestat phtest\nexport later.csv\n",
  )
  .unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "bad.td"])
    .output()
    .unwrap();
  assert!(!out.status.success());
  assert!(!dir.path().join("later.csv").exists());
  let message = format!(
    "{}{}",
    String::from_utf8_lossy(&out.stdout),
    String::from_utf8_lossy(&out.stderr)
  );
  assert!(message.contains("model-based"), "{message}");
}
