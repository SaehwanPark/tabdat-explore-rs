mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

#[test]
fn efron_script_reproduces_coefficients_martingales_and_four_score_tests() {
  let dir = TestDir::new();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("fit.td"),
    include_str!("../examples/mma17p4duration/efron.td"),
  )
  .unwrap();
  let run = |mode: &str| {
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap()
  };
  let out = run("--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  fs::write(dir.path().join("results"), out.stdout).unwrap();
  let audit = Command::new("python3")
    .arg("-B")
    .arg(root.join("examples/mma17p4duration/check_strata.py"))
    .args(["duration.csv", "results", "efron.csv"])
    .arg(root.join("tests/fixtures/cox/efron"))
    .arg("efron")
    .current_dir(dir.path())
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  assert!(String::from_utf8_lossy(&audit.stdout).contains("400 rows 28 pooled knots"));
  let csv = dir.path().join("efron.csv");
  let bytes = fs::read(&csv).unwrap();
  fs::remove_file(&csv).unwrap();
  let out = run("--text");
  assert!(out.status.success());
  assert_eq!(fs::read(&csv).unwrap(), bytes);
  let text = String::from_utf8(out.stdout).unwrap();
  assert_eq!(
    text.matches("Cox proportional hazards (Efron ties").count(),
    2
  );
  assert_eq!(text.matches("score test   Efron ties").count(), 4);
  assert!(text.contains("fractional exposure") && !text.contains("Breslow"));
  for flag in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", flag, "stcox"])
      .output()
      .unwrap();
    assert!(
      out.status.success() && String::from_utf8_lossy(&out.stdout).contains("breslow | efron")
    );
  }
}

#[test]
fn breslow_default_preserves_report_and_cannot_mix_with_efron() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    "t,d\n1,1\n1,1\n1,0\n2,1\n3,1\n",
  )
  .unwrap();
  let run = |option: &str| {
    fs::write(
      dir.path().join("base.td"),
      format!("use data.csv\nstcox t, failure(d) {option}\n"),
    )
    .unwrap();
    tabdat_bin()
      .current_dir(dir.path())
      .args(["--json", "-f", "base.td"])
      .output()
      .unwrap()
  };
  let out = run("");
  assert!(out.status.success());
  let last = |bytes: Vec<u8>| {
    serde_json::from_str::<serde_json::Value>(
      String::from_utf8(bytes).unwrap().lines().last().unwrap(),
    )
    .unwrap()["data"]
      .clone()
  };
  let fit = last(out.stdout);
  assert_eq!(fit, last(run("breslow").stdout));
  assert!(fit["baseline"][0].get("log_failure_increment").is_none());
  assert_eq!(fit["estimator"], "stcox_breslow");
  let e = last(run("efron").stdout);
  assert_eq!(e["estimator"], "stcox_efron");
  assert!(
    (e["baseline"][0]["log_failure_increment"]
      .as_f64()
      .unwrap()
      .exp()
      - 0.325)
      .abs()
      < 1e-14
  );
  assert!(!run("efron breslow").status.success());
}
