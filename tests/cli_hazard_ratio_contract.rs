mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{
  fs,
  path::Path,
  process::{Command, Output},
};

const SCRIPT: &str = include_str!("../examples/mma17p4duration/hazard_ratios.td");
fn run(dir: &TestDir, mode: &str, code: &str) -> Output {
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("analysis.td"), code).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "analysis.td"])
    .output()
    .unwrap()
}

fn ok(out: Output) -> String {
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  String::from_utf8(out.stdout).unwrap()
}

#[test]
fn all_four_ratio_tables_match_960_independent_r_fields_and_fit_the_terminal() {
  let dir = TestDir::new();
  let log = ok(run(&dir, "--json", SCRIPT));
  fs::write(dir.path().join("tables.json"), log).unwrap();
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
  let check = Command::new("python3")
    .current_dir(dir.path())
    .arg("-B")
    .arg(repo.join("examples/mma17p4duration/check_hazard_ratios.py"))
    .arg("tables.json")
    .arg(repo.join("tests/fixtures"))
    .arg("--fixture")
    .output()
    .unwrap();
  assert!(ok(check).contains("960 R comparisons"));
  let text = ok(run(&dir, "--text", SCRIPT));
  assert_eq!(text.matches("Hazard ratios for").count(), 4);
  assert_eq!(text.matches("two-sided log-scale z for HR = 1").count(), 4);
  assert!(!text.contains("PH coefficient"));
  for table in text.split("two-sided log-scale z for HR = 1").skip(1) {
    let rows: Vec<_> = table.lines().skip(2).take(40).collect();
    assert_eq!(rows.len(), 40);
    assert!(rows[0].starts_with("reprate ") && rows[39].starts_with("pacific "));
    for row in rows {
      assert_eq!(row.split_whitespace().count(), 7, "{row}");
      assert!(row.chars().count() <= 80, "{row}");
    }
  }
}

#[test]
fn only_requested_reports_add_ratios_and_frailty_is_explicitly_conditional() {
  let dir = TestDir::new();
  let base = "streg spell reprate age, failure(censor1) dist(weibull) frailty(invgauss)";
  let script = format!("use duration.csv\n{base}\n{base} nohr\n{base} hr\npredict h, hazard\n");
  let log = ok(run(&dir, "--json", &script));
  let events: Vec<Value> = log
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  let standard = &events[1]["data"];
  assert_eq!(standard, &events[2]["data"]);
  assert!(standard.get("hazard_ratios").is_none());
  let mut hr = events[3]["data"].clone();
  let obj = hr.as_object_mut().unwrap();
  assert_eq!(
    obj.remove("hazard_ratio_scale").unwrap(),
    "one_unit_at_fixed_other_predictors_and_frailty"
  );
  assert_eq!(
    obj
      .remove("hazard_ratios")
      .unwrap()
      .as_array()
      .unwrap()
      .len(),
    2
  );
  assert_eq!(hr, *standard);
  let text = ok(run(&dir, "--text", &script));
  assert!(text.contains("Conditional on fixed frailty"));
  assert!(text.contains("predictions are marginal"));
  let bad = run(
    &dir,
    "--json",
    &format!("use duration.csv\n{base} nohr hr\nexport later.csv\n"),
  );
  assert!(!bad.status.success() && !dir.path().join("later.csv").exists());
  for model in ["streg", "stcox"] {
    for flag in ["--help-topic", "--describe-command"] {
      let info = ok(tabdat_bin().args(["--json", flag, model]).output().unwrap());
      assert!(info.contains("[hr | nohr]"), "{model} {flag} {info}");
    }
  }
}
