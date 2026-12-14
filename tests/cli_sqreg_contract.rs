mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

const SCRIPT: &str = include_str!("../examples/mma04p2qreg/joint_cluster.td");
const INPUT: &str =
  include_str!("../crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv");

#[test]
fn full_bootstrap_covariance_joint_restrictions_and_current_profiles_match_r() {
  let dir = TestDir::new();
  fs::write(dir.path().join("inputs.csv"), INPUT).unwrap();
  fs::write(dir.path().join("run.td"), SCRIPT).unwrap();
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
  let report = dir.path().join("joint_profiles.csv");
  fs::write(dir.path().join("events"), run("--json")).unwrap();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  let audit = Command::new("python3")
    .current_dir(dir.path())
    .arg("-B")
    .arg(root.join("examples/mma04p2qreg/check_joint.py"))
    .args(["events", "joint_profiles.csv"])
    .arg(root.join("tests/fixtures/sqreg"))
    .output()
    .unwrap();
  assert!(audit.status.success(), "{audit:?}");
  assert!(String::from_utf8_lossy(&audit.stdout).contains("1261 R checks"));
  let json_rows = fs::read(&report).unwrap();
  fs::remove_file(&report).unwrap();
  let text = String::from_utf8(run("--text")).unwrap();
  for key in [
    "N = 100",
    "clusters = 20",
    "q25__x",
    "marginal percentile intervals",
    "Retained equations: q25, q50, q75",
    "approximate t and Wald F",
    "F(1, 19)",
    "F(2, 19)",
    "equation(q25)",
  ] {
    assert!(text.contains(key), "{key}");
  }
  assert!(!text.contains("retained fit unchanged"));
  assert_eq!(fs::read(report).unwrap(), json_rows);
}

#[test]
fn discover_joint_equations_and_stop_a_batch_without_a_prediction_equation() {
  let schema = tabdat_bin()
    .args(["--json", "--describe-command", "sqreg"])
    .output()
    .unwrap();
  assert!(schema.status.success());
  let event: serde_json::Value = serde_json::from_slice(&schema.stdout).unwrap();
  assert_eq!(event["data"]["help_topic"], "sqreg");
  assert_eq!(event["data"]["options"][0]["name"], "quantiles");
  assert_eq!(event["data"]["options"][1]["name"], "seed");
  for name in ["sqreg", "qreg", "bootstrap", "lincom", "test", "predict"] {
    let help = tabdat_bin()
      .args(["--json", "--help-topic", name])
      .output()
      .unwrap();
    assert!(help.status.success());
    assert!(
      String::from_utf8_lossy(&help.stdout).contains("sqreg"),
      "{name}"
    );
  }
  let dir = TestDir::new();
  fs::write(dir.path().join("inputs.csv"), INPUT).unwrap();
  fs::write(
    dir.path().join("missing.td"),
    "use inputs.csv\nsqreg y x z, quantiles(.25 .75) seed(7) reps(4)\npredict value\nexport later.csv\n"
  ).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "missing.td"])
    .output()
    .unwrap();
  assert!(!out.status.success() && !dir.path().join("later.csv").exists());
  let error = String::from_utf8_lossy(&out.stderr);
  assert!(
    error.contains("missing.td:3") && error.contains("equation(name)"),
    "{error}"
  );
  let lines = String::from_utf8(out.stdout).unwrap();
  assert_eq!(lines.lines().count(), 3);
  let failure: serde_json::Value = serde_json::from_str(lines.lines().last().unwrap()).unwrap();
  assert_eq!(failure["error"]["line"], 3);
}
