mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

#[test]
fn exactp_script_matches_independent_fourier_coefficients_and_predictions() {
  let dir = TestDir::new();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("fit.td"),
    include_str!("../examples/mma17p4duration/exactp.td"),
  )
  .unwrap();
  let output = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "fit.td"])
    .output()
    .unwrap();
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  fs::write(dir.path().join("results"), output.stdout).unwrap();
  let audit = Command::new("python3")
    .arg("-B")
    .arg(root.join("examples/mma17p4duration/check_strata.py"))
    .args(["duration.csv", "results", "exactp.csv"])
    .arg(root.join("tests/fixtures/cox/exactp"))
    .arg("exactp")
    .current_dir(dir.path())
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  assert!(String::from_utf8_lossy(&audit.stdout).contains("400 rows 28 pooled knots"));
}

#[test]
fn exactp_reports_conditional_odds_and_separate_breslow_predictions() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/cox_intervals/observations.csv"),
  )
  .unwrap();
  let run = |flag: &str, text: &str| {
    fs::write(dir.path().join("fit.td"), format!("use data.csv\n{text}\n")).unwrap();
    tabdat_bin()
      .current_dir(dir.path())
      .args([flag, "-f", "fit.td"])
      .output()
      .unwrap()
  };
  let commands = "stcox stop x z, failure(event) enter(start) exactp hr\nlincom x, hr\nestat phtest, detail\npredict m, martingale\nexport points.csv";
  let out = run("--text", commands);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let output = String::from_utf8(out.stdout).unwrap();
  for phrase in [
    "Exact conditional (exactp) ties",
    "Conditional odds ratios",
    "Odds ratio contrast",
    "Breslow exposure",
    "hazjump returns the Breslow increment",
  ] {
    assert!(output.contains(phrase), "{phrase}: {output}");
  }
  assert!(!output.contains("Efron") && !output.contains("Hazard ratio contrast"));
  let points = dir.path().join("points.csv");
  let original = fs::read(&points).unwrap();
  fs::remove_file(&points).unwrap();
  assert!(run("--json", commands).status.success());
  assert_eq!(fs::read(&points).unwrap(), original);
  for flag in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", flag, "stcox"])
      .output()
      .unwrap();
    assert!(
      out.status.success()
        && String::from_utf8_lossy(&out.stdout).contains("breslow | efron | exactp")
    );
  }
  for option in ["efron", "breslow", "robust", "cluster(id)", "exactp"] {
    let bad = format!("stcox stop x, failure(event) exactp {option}\nexport bad.csv");
    assert!(!run("--json", &bad).status.success());
    assert!(!dir.path().join("bad.csv").exists());
  }
}
