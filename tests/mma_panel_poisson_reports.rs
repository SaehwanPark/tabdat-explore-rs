mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const PATENTS: &str = "examples/mma23p1pannonlin/mixed_poisson.td";
const VISITS: &str = "examples/mma24p2poiscluster/individual_mixed_poisson.td";
const INDIVIDUALS: &str = include_str!("fixtures/mma24_individual_gamma_re/input.csv");

fn prepare_patents(dir: &TestDir) {
  fs::write(
    dir.path().join("source.asc"),
    include_str!("fixtures/mma23_conditional_fe/source.asc"),
  )
  .unwrap();
  let run = Command::new("sh")
    .current_dir(dir.path())
    .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mma23p1pannonlin/prepare.sh"))
    .args(["source.asc", "patents.csv"])
    .output()
    .unwrap();
  assert!(
    run.status.success(),
    "{}",
    String::from_utf8_lossy(&run.stderr)
  );
}

fn replay(dir: &TestDir, script: &str, format: &str, success: bool) -> String {
  let run = tabdat_bin()
    .current_dir(dir.path())
    .args([format, "-f"])
    .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(script))
    .output()
    .unwrap();
  let stdout = String::from_utf8(run.stdout).unwrap();
  assert_eq!(
    run.status.success(),
    success,
    "{stdout}\n{}",
    String::from_utf8_lossy(&run.stderr)
  );
  stdout
}

fn table(dir: &TestDir, script: &str, order: &[&str]) -> Value {
  let text = replay(dir, script, "--json", true);
  let rows: Vec<Value> = text
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert!(
    rows
      .iter()
      .all(|r| r["schema_version"] == 1 && r.get("error").is_none())
  );
  let stores = rows
    .iter()
    .filter(|r| r["result_type"] == "EstimateStoreResult")
    .collect::<Vec<_>>();
  assert_eq!(stores.len(), order.len());
  let last = rows.last().unwrap();
  assert_eq!(last["result_type"], "EstimateTableResult");
  let models = last["data"]["models"].as_array().unwrap();
  assert_eq!(models.len(), order.len());
  for (i, m) in models.iter().enumerate() {
    assert_eq!(m["name"], order[i]);
    assert_eq!(
      stores[i]["data"],
      json!({"name":order[i],"estimator":m["estimator"],"stored_count":i+1})
    );
    assert_eq!(m["reference_distribution"], "asymptotic_standard_normal");
    for key in [
      "log_likelihood_convention",
      "log_likelihood",
      "r_squared",
      "root_mse",
      "df_residual",
      "inference_degrees_of_freedom",
    ] {
      if key.starts_with("log_likelihood")
        && m["panel_poisson"]["method"] != "exchangeable_gee"
        && m.get("gaussian_log_gee").is_none()
      {
        assert!(!m[key].is_null());
      } else {
        assert_eq!(m.get(key), Some(&Value::Null), "{key}");
      }
    }
    let names = m["coefficients"]
      .as_array()
      .unwrap()
      .iter()
      .map(|c| &c["name"])
      .collect::<Vec<_>>();
    assert_eq!(json!(names), m["covariance_parameter_names"]);
    assert_eq!(
      m["covariance_matrix"].as_array().unwrap().len(),
      names.len()
    );
    let n = m["observation_count"].as_u64().unwrap() as usize;
    for key in ["cluster_groups", "retained_indices"] {
      assert_eq!(m["sample"][key].as_array().unwrap().len(), n);
    }
  }
  last["data"].clone()
}

// Independent R scripts listed in mixed_poisson.md, run on the existing
// synthetic source files. 1e-9 allows for the different optimizer stops.
fn close(value: &Value, target: f64) {
  let actual = value.as_f64().unwrap();
  assert!((actual - target).abs() <= 1e-9, "{actual} != {target}");
}

#[test]
fn patent_fixed_random_and_both_gee_reports_match_frozen_r_on_the_same_design() {
  let dir = TestDir::new();
  prepare_patents(&dir);
  let report = table(
    &dir,
    PATENTS,
    &["poisfe", "poisre", "poisrenormal", "poispa", "poispapan"],
  );
  assert_eq!(
    report["parameter_names"],
    json!(["logr", "intercept", "lnalpha", "lnsigma2"])
  );
  let m = report["models"].as_array().unwrap();
  assert_eq!(m[0]["include_intercept"], false);
  assert_eq!(m[0]["observation_count"], 50);
  assert_eq!(m[0]["panel_poisson"]["zero_total_observation_count"], 10);
  close(&m[0]["log_likelihood"], -74.0060101993979);
  close(&m[0]["coefficients"][0]["value"], -0.0258006695219626);
  close(
    &m[0]["coefficients"][0]["standard_error"],
    0.350619911784076,
  );
  close(&m[1]["covariance_matrix"][0][2], -0.00725516927755088);
  close(&m[1]["coefficients"][2]["statistic"], -0.633336080442811);
  close(&m[1]["log_likelihood"], -116.026985879338);
  close(&m[2]["covariance_matrix"][0][2], -0.070216207734873);
  close(&m[2]["coefficients"][2]["statistic"], -0.282519318707564);
  close(&m[2]["log_likelihood"], -118.087556651929);
  for col in &m[1..] {
    assert_eq!(col["panel"]["group_count"], 12);
    assert_eq!(col["observation_count"], 60);
    assert_eq!(col["panel_poisson"]["zero_total_group_count"], 2);
    assert_eq!(col["sample"], m[1]["sample"]);
  }
  for (i, se, z) in [
    (3, 0.208183679488682, -0.30518282309384),
    (4, 0.278111876218752, -0.2284479321496),
  ] {
    close(&m[i]["coefficients"][1]["value"], -0.0635340830284192);
    close(&m[i]["coefficients"][1]["standard_error"], se);
    close(&m[i]["coefficients"][1]["statistic"], z);
    close(&m[i]["panel_poisson"]["rho"], 0.2918543423005);
  }
  assert!(m[3]["cluster_variable"].is_null());
  assert_eq!(m[4]["cluster_variable"], "id");
  close(&m[4]["poisson_covariance_correction"], 12.0 / 11.0);
  let text_dir = TestDir::new();
  prepare_patents(&text_dir);
  let text = replay(&text_dir, PATENTS, "--text", true);
  assert!(text.contains("Rows removed by conditioning\t10\t0\t0\t0\t0"));
  assert!(text.contains("intercept coefficient\tNA\t0.957740\t0.669290\t0.997130\t0.997130"));
  assert!(text.contains("Group sandwiches use G/(G-1)"));
  assert!(!text.contains("GEE unit-sandwich is uncorrected"));
  for name in ["conditional_fe", "gamma_re", "normal_re", "poisson_gee"] {
    let csv = format!("native_{name}_predictions.csv");
    assert_eq!(
      fs::read(dir.path().join(&csv)).unwrap(),
      fs::read(text_dir.path().join(csv)).unwrap()
    );
  }
}

#[test]
fn pharmacy_report_keeps_the_conditional_exclusions_and_the_re_joint_ancillary() {
  let dir = TestDir::new();
  fs::write(dir.path().join("vietnam_individual.csv"), INDIVIDUALS).unwrap();
  let report = table(&dir, VISITS, &["poisre", "poisfe"]);
  let m = report["models"].as_array().unwrap();
  assert_eq!(m[0]["observation_count"], 278);
  assert_eq!(m[0]["panel"]["group_count"], 48);
  close(&m[0]["log_likelihood"], -465.412114366569);
  close(&m[0]["coefficients"][11]["value"], -0.0987234058533792);
  close(&m[0]["covariance_matrix"][11][0], -3.9656252158819e-5);
  assert_eq!(m[1]["observation_count"], 261);
  assert_eq!(m[1]["panel"]["group_count"], 44);
  assert_eq!(m[1]["panel_poisson"]["candidate_group_count"], 48);
  assert_eq!(m[1]["panel_poisson"]["zero_total_observation_count"], 17);
  close(&m[1]["log_likelihood"], -295.865259198364);
  close(&m[1]["coefficients"][0]["value"], 0.190236558873133);
  close(
    &m[1]["coefficients"][0]["standard_error"],
    0.0503300226011891,
  );
  close(&m[1]["coefficients"][0]["p_value"], 0.000156965159345882);
  let retained = m[1]["sample"]["retained_indices"].as_array().unwrap();
  let groups = m[1]["sample"]["cluster_groups"].as_array().unwrap();
  let all = m[0]["sample"]["cluster_groups"].as_array().unwrap();
  for (i, group) in retained.iter().zip(groups) {
    assert_eq!(&all[i.as_u64().unwrap() as usize], group);
  }
}

#[test]
fn failed_source_or_later_export_stops_in_order_without_partial_comparison() {
  for bad_key in [true, false] {
    let dir = TestDir::new();
    let source = if bad_key {
      INDIVIDUALS.replacen("273,0,", "266,0,", 1)
    } else {
      INDIVIDUALS.to_owned()
    };
    let path = dir.path().join("vietnam_individual.csv");
    fs::write(&path, &source).unwrap();
    let occupied = dir.path().join("individual_conditional_fe_predictions.csv");
    fs::write(&occupied, "existing").unwrap();
    let out = replay(&dir, VISITS, "--json", false);
    assert!(!out.contains("EstimateTableResult"));
    assert_eq!(out.contains("EstimateStoreResult"), !bad_key);
    assert_eq!(
      dir
        .path()
        .join("individual_gamma_re_predictions.csv")
        .exists(),
      !bad_key
    );
    assert_eq!(fs::read_to_string(path).unwrap(), source);
    assert_eq!(fs::read_to_string(occupied).unwrap(), "existing");
  }
}

const GEE: &str = "examples/mma23p1pannonlin/gee_comparison.td";

#[test]
fn both_links_keep_their_own_working_scale_and_the_same_cluster_correction() {
  let dir = TestDir::new();
  prepare_patents(&dir);
  let report = table(&dir, GEE, &["poisgee", "poisgeepan", "nls", "nlspan"]);
  assert_eq!(report["parameter_names"], json!(["intercept", "logr"]));
  let m = report["models"].as_array().unwrap();
  for (i, se, z, ab) in [
    (0, 0.208183679488682, -0.30518282309384, -0.0873633960701503),
    (1, 0.278111876218752, -0.2284479321496, -0.148800135043494),
    (2, 0.240204571059591, -0.348618239880084, -0.115153518656757),
    (3, 0.316072397260459, -0.26493833532999, -0.194203693141068),
  ] {
    assert_eq!(m[i]["sample"], m[0]["sample"]);
    assert_eq!(m[i]["panel"]["group_count"], 12);
    assert_eq!(m[i]["observation_count"], 60);
    close(&m[i]["coefficients"][1]["standard_error"], se);
    close(&m[i]["coefficients"][1]["statistic"], z);
    close(&m[i]["covariance_matrix"][0][1], ab);
    let adjustment = if i % 2 == 0 { 1.0 } else { 12.0 / 11.0 };
    if i < 2 {
      assert_eq!(m[i]["panel_poisson"]["working_scale"], 1.0);
      assert!(m[i].get("gaussian_log_gee").is_none());
      close(&m[i]["poisson_covariance_correction"], adjustment);
    } else {
      assert_eq!(m[i]["estimator"], "gaussian_log_independent_gee");
      assert!(m[i].get("panel_poisson").is_none());
      close(
        &m[i]["gaussian_log_gee"]["working_scale"],
        269.646132953781 / 60.0,
      );
      close(
        &m[i]["gaussian_log_gee"]["covariance_correction"],
        adjustment,
      );
      close(&m[i]["coefficients"][0]["value"], 1.03801915837463);
      close(&m[i]["coefficients"][1]["value"], -0.0837396947739453);
    }
  }
  let csv = fs::read_to_string(dir.path().join("gee_comparison_predictions.csv")).unwrap();
  let targets = include_str!("fixtures/mma23_exponential_nls/predictions.csv");
  assert_eq!(csv.lines().count(), 61);
  for (row, target) in csv.lines().skip(1).zip(targets.lines().skip(1)) {
    let actual = row.split(',').collect::<Vec<_>>();
    let expected = target.split(',').collect::<Vec<_>>();
    assert_eq!(&actual[..2], &expected[..2]);
    for (index, reference) in [(14, 4), (16, 5)] {
      let y = actual[index].parse::<f64>().unwrap();
      assert!((y - expected[reference].parse::<f64>().unwrap()).abs() < 1e-9);
    }
  }
  let text_dir = TestDir::new();
  prepare_patents(&text_dir);
  let text = replay(&text_dir, GEE, "--text", true);
  assert!(text.contains("Gaussian log-link independent GEE"));
  assert!(text.contains("Gaussian GEE covariance correction\tNA\tNA\t1.000000\t1.090909"));
  assert!(text.contains("logr standard error\t0.208184\t0.278112\t0.240205\t0.316072"));
  assert!(!text.contains("unit-sandwich is uncorrected"));
  assert_eq!(
    csv,
    fs::read_to_string(text_dir.path().join("gee_comparison_predictions.csv")).unwrap()
  );
}

#[test]
fn log_gee_comparison_stops_before_the_table_on_a_protected_final_export() {
  let dir = TestDir::new();
  prepare_patents(&dir);
  let final_file = dir.path().join("gee_comparison_predictions.csv");
  fs::write(&final_file, "protected").unwrap();
  let output = replay(&dir, GEE, "--json", false);
  assert!(output.contains("GaussianLogGeeResult"));
  assert!(!output.contains("EstimateTableResult"));
  assert!(
    dir
      .path()
      .join("native_poisson_gee_predictions.csv")
      .is_file()
  );
  assert_eq!(fs::read_to_string(final_file).unwrap(), "protected");
}
