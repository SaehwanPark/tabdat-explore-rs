mod common;

use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

#[test]
fn stratified_duration_script_checks_two_fits_and_all_current_rows() {
  let dir = TestDir::new();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("fit.td"),
    include_str!("../examples/mma17p4duration/strata.td"),
  )
  .unwrap();
  let run = |mode: &str| {
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap()
  };
  let output = run("--json");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  fs::write(dir.path().join("results"), output.stdout).unwrap();
  let csv = dir.path().join("stratified.csv");
  let check = || {
    Command::new("python3")
      .arg("-B")
      .arg(root.join("examples/mma17p4duration/check_strata.py"))
      .args(["duration.csv", "results", "stratified.csv"])
      .arg(root.join("tests/fixtures/cox/strata"))
      .current_dir(dir.path())
      .output()
      .unwrap()
  };
  let verified = check();
  assert!(verified.status.success(), "{verified:?}");
  assert!(String::from_utf8_lossy(&verified.stdout).contains("400 rows 50 stratum knots"));
  let bytes = fs::read(&csv).unwrap();
  let mut swapped = String::from_utf8_lossy(&bytes)
    .lines()
    .map(str::to_owned)
    .collect::<Vec<_>>();
  swapped.swap(10, 11);
  fs::write(&csv, swapped.join("\n")).unwrap();
  assert!(!check().status.success());
  fs::remove_file(&csv).unwrap();
  let out = run("--text");
  assert!(out.status.success());
  assert_eq!(bytes, fs::read(&csv).unwrap());
  let text = String::from_utf8(out.stdout).unwrap();
  for s in [
    "Stratified by ui   2 strata",
    r#"Stratum "0"   Rows 207   Failures 59"#,
    r#"Stratum "1"   Rows 193   Failures 61"#,
    "Hazard ratios compare profiles within a stratum.",
  ] {
    assert_eq!(text.matches(s).count(), 2, "{s}");
  }
  assert_eq!(
    text
      .matches("Kalbfleisch–Prentice product-limit baseline within stratum")
      .count(),
    4
  );
  for flag in ["--help-topic", "--describe-command"] {
    let out = tabdat_bin()
      .args(["--json", flag, "stcox"])
      .output()
      .unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("strata(group)"));
  }
}

#[test]
fn unseen_stratum_stops_script_before_publication_and_terminal_escapes_key() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    "t,d,g\n1,1,a\n1,0,b\n2,1,b\n3,0,a\n",
  )
  .unwrap();
  let run = |script: &str, mode: &str| {
    fs::write(dir.path().join("fit.td"), script).unwrap();
    tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap()
  };
  let out = run(
    "use data.csv\nstcox t, failure(d) strata(g) kp\nreplace g = \"unknown\" if t == 3\npredict prob, kpsurvival interval\nexport later.csv\n",
    "--json",
  );
  assert!(!out.status.success());
  assert!(!dir.path().join("later.csv").exists());
  let diagnostic = format!(
    "{}{}",
    String::from_utf8_lossy(&out.stdout),
    String::from_utf8_lossy(&out.stderr)
  );
  assert!(diagnostic.contains("unseen stratum"), "{diagnostic}");
  let out = run(
    r#"use data.csv
sql """SELECT t,d,g||chr(27)||'[31m' AS g FROM active""" into data2
stcox t, failure(d) strata(g)
"#,
    "--text",
  );
  assert!(out.status.success(), "{out:?}");
  let text = String::from_utf8(out.stdout).unwrap();
  assert!(!text.contains('\u{1b}'));
  assert!(text.contains(r#"Stratum "a\u{1b}[31m""#), "{text}");
}
