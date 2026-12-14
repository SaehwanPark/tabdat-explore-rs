mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

const INPUT: &str =
  include_str!("../crates/tabdat-stats/tests/fixtures/gaussian_log_gee/input.csv");
const FIT: &str = "xtgee y x z, family(gaussian) link(log) corr(independent) id(id)";

#[test]
fn reports_and_predictions_use_the_selected_block_and_keep_legacy_fits_unselected() {
  let dir = TestDir::new();
  fs::write(dir.path().join("input.csv"), INPUT).unwrap();
  fs::write(
    dir.path().join("run.td"),
    format!(
      "use input.csv\n{FIT}\n{FIT} covariance(sandwich)
estimates store separate, covariance(working)
lincom _cons + 1.25 * x - 0.5 * z - 1
test (_cons + 1.25 * x - 0.5 * z = 1) (x - z = 0.5)
predict eta, xb interval level(90)
predict m, mu interval level(90)
predict se, mu se
export result.csv\n"
    ),
  )
  .unwrap();
  let run = |mode: &str| {
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "run.td"])
      .output()
      .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
  };
  let events: Vec<Value> = run("--json")
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  let fits: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "GaussianLogGeeResult")
    .collect();
  assert_eq!(fits.len(), 2);
  let mut selected = fits[1].clone();
  let choice = selected["data"]
    .as_object_mut()
    .unwrap()
    .remove("postestimation_covariance")
    .unwrap();
  assert_eq!(choice, "sandwich");
  assert_eq!(&selected, fits[0]);
  let result = |name: &str| &events.iter().find(|e| e["result_type"] == name).unwrap()["data"];
  let c = result("LincomResult");
  let w = result("TestResult");
  assert!(c["df_residual"].is_null() && w["df_residual"].is_null());
  assert!((c["standard_error"].as_f64().unwrap() - 0.123591970932531).abs() < 1e-10);
  assert!(w["is_chi2"] == true && w["df"] == 2);
  assert!((w["statistic"].as_f64().unwrap() - 82.2694194912563).abs() < 1e-8);
  let target = dir.path().join("result.csv");
  let csv = fs::read_to_string(&target).unwrap();
  assert_eq!(csv.lines().count(), 40);
  assert!(csv.starts_with("id,y,x,z,eta,eta_lower,eta_upper,m,m_lower,m_upper,se"));
  fs::remove_file(&target).unwrap();
  let report = run("--text");
  assert_eq!(
    report
      .matches("Postestimation covariance = sandwich")
      .count(),
    1
  );
  assert!(report.contains("chi2(2)") && report.contains("82.269"));
  assert_eq!(fs::read_to_string(target).unwrap(), csv);
}

#[test]
fn selection_is_discoverable_and_missing_selection_stops_the_batch() {
  for topic in ["xtgee", "predict", "lincom", "test", "estimates"] {
    let report = tabdat_bin()
      .args(["--json", "--help-topic", topic])
      .output()
      .unwrap();
    assert!(report.status.success());
    assert!(
      String::from_utf8_lossy(&report.stdout).contains("covariance(sandwich)"),
      "{topic}"
    );
  }
  let dir = TestDir::new();
  fs::write(dir.path().join("input.csv"), INPUT).unwrap();
  fs::write(
    dir.path().join("missing.td"),
    format!("use input.csv\n{FIT}\npredict nope, mu interval\nexport blocked.csv\n"),
  )
  .unwrap();
  let output = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "missing.td"])
    .output()
    .unwrap();
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stdout).contains("covariance(working)"));
  assert!(!dir.path().join("blocked.csv").exists());
}
