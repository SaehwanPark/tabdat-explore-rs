mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path, process::Output};

const SCRIPT: &str = include_str!("../examples/mma21p1panel/gee_comparison.td");
const INPUT: &str = include_str!("fixtures/mma21_gaussian_pa/negative_inputs.csv");
const PREDICTIONS: &str = "panel_gee_comparison_predictions.csv";

fn run(dir: &Path, mode: &str) -> Output {
  fs::write(dir.join("comparison.td"), SCRIPT).unwrap();
  tabdat_bin()
    .current_dir(dir)
    .args([mode, "-f", "comparison.td"])
    .output()
    .unwrap()
}

#[test]
fn comparison_reports_all_covariances_and_preserves_prediction_order() {
  let json = TestDir::new();
  fs::write(json.path().join("MOM.csv"), INPUT).unwrap();
  let output = run(json.path(), "--json");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let tables = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .filter(|event| event["result_type"] == "EstimateTableResult")
    .map(|event| event["data"].clone())
    .collect::<Vec<_>>();
  let expected = [
    ["ind_work", "ind_raw", "exch_work", "exch_raw"],
    ["ar1_work", "ar1_raw", "unstr_work", "unstr_raw"],
  ];
  assert_eq!(tables.len(), expected.len());
  for (table, names) in tables.iter().zip(expected) {
    assert_eq!(
      table["parameter_names"],
      serde_json::json!(["intercept", "lnwg"])
    );
    let models = table["models"].as_array().unwrap();
    assert_eq!(models.len(), names.len());
    for (model, name) in models.iter().zip(names) {
      assert_eq!(model["name"], name);
      assert_eq!(model["observation_count"], 320);
      assert_eq!(model["panel"]["group_count"], 32);
      assert_eq!(
        model["reference_distribution"],
        "asymptotic_standard_normal"
      );
      assert!(model["log_likelihood"].is_null() && model["inference_degrees_of_freedom"].is_null());
      if name.ends_with("_raw") {
        assert_eq!(model["covariance"], "unit_sandwich_uncorrected");
      }
    }
  }
  let exported = fs::read_to_string(json.path().join(PREDICTIONS)).unwrap();
  assert!(exported.lines().next().unwrap().ends_with(
    ",ind_mean,ind_residual,exch_mean,exch_residual,ar1_mean,ar1_residual,unstr_mean,unstr_residual",
  ));
  assert_eq!(exported.lines().count(), INPUT.lines().count());
  for (original, actual) in INPUT.lines().skip(1).zip(exported.lines().skip(1)) {
    let original = original
      .split(',')
      .take(9)
      .map(|cell| cell.parse::<f64>().unwrap());
    let actual = actual
      .split(',')
      .take(9)
      .map(|cell| cell.parse::<f64>().unwrap());
    assert!(original.eq(actual));
  }

  let text = TestDir::new();
  fs::write(text.path().join("MOM.csv"), INPUT).unwrap();
  let output = run(text.path(), "--text");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let readable = String::from_utf8(output.stdout).unwrap();
  assert!(readable.contains("effects.\nStored fit report ind_work"));
  assert!(readable.contains("effects.\nStored fit report exch_work"));
  assert!(readable.contains("Estimate\tar1_work\tar1_raw\tunstr_work\tunstr_raw"));
  assert_eq!(
    fs::read_to_string(text.path().join(PREDICTIONS)).unwrap(),
    exported
  );

  fs::write(text.path().join(PREDICTIONS), "existing file").unwrap();
  let collision = run(text.path(), "--text");
  assert!(!collision.status.success());
  assert_eq!(
    fs::read_to_string(text.path().join(PREDICTIONS)).unwrap(),
    "existing file"
  );
}

#[test]
fn incomplete_panel_fails_before_any_model_or_export() {
  let dir = TestDir::new();
  let (remaining, _) = INPUT.trim_end().rsplit_once('\n').unwrap();
  fs::write(dir.path().join("MOM.csv"), remaining).unwrap();
  let output = run(dir.path(), "--json");
  assert!(!output.status.success());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(!stdout.contains("GaussianGee"));
  assert!(!stdout.contains("EstimateStoreResult"));
  assert!(!dir.path().join(PREDICTIONS).exists());
}

#[test]
fn pooled_pivot_example_exposes_different_score_periods_without_losing_predictions() {
  let mut exports = Vec::new();
  for mode in ["--text", "--json"] {
    let d = TestDir::new();
    fs::write(d.path().join("MOM.csv"), INPUT).unwrap();
    let program =
      Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mma21p1panel/pooled_pivot.td");
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f"])
      .arg(program)
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    if mode == "--json" {
      let events: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
      let find = |name: &str| {
        events
          .iter()
          .rev()
          .find(|e| e["result_type"] == name)
          .unwrap()["data"]
          .clone()
      };
      let period = find("UnstructuredGaussianGeeResult");
      assert!(period.get("pooled_pivot").is_none());
      let pivot = find("PooledPivotGaussianGeeResult");
      assert_eq!(pivot["observation_count"], 320);
      assert_eq!(pivot["scale"], "pearson_rss_over_n");
      let d = &pivot["pooled_pivot"];
      assert_eq!(d["candidate_matrix"].as_array().unwrap().len(), 10);
      assert_eq!(d["score_observation_count"], 192);
      assert_eq!(
        d["zero_weight_time_values"],
        serde_json::json!([1982.0, 1983.0, 1985.0, 1986.0])
      );
      assert_eq!(pivot["correlation_matrix"].as_array().unwrap().len(), 6);
      let table = find("EstimateTableResult");
      for i in 0..4 {
        let panel = &table["models"][i]["panel"];
        if i < 2 {
          assert!(panel.get("pooled_pivot").is_none())
        } else {
          assert_eq!(&panel["pooled_pivot"], d)
        }
      }
    } else {
      assert!(text.contains("Positive pivots give 192 score rows"));
      assert!(text.contains("Zero score weight at [1982.0, 1983.0, 1985.0, 1986.0]"));
      assert!(text.contains("GEE score rows\tNA\tNA\t192\t192"));
    }
    let csv = fs::read_to_string(d.path().join("panel_pooled_pivot_predictions.csv")).unwrap();
    assert_eq!(csv.lines().count(), 321);
    for (original, line) in INPUT.lines().skip(1).zip(csv.lines().skip(1)) {
      let fields: Vec<_> = line.split(',').collect();
      assert_eq!(fields[0], original.split(',').next().unwrap());
      let n = fields.len();
      let a = |j: usize| fields[j].parse::<f64>().unwrap();
      assert!((a(n - 1) + a(n - 2) - a(1)).abs() < 1e-12);
    }
    exports.push(csv);
  }
  assert_eq!(exports[0], exports[1]);
}

#[test]
fn p4_reports_adjust_each_unit_sandwich_and_preserve_exports_and_failure_boundaries() {
  let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mma21p1panel/gee_p4.td");
  let run_p4 = |d: &Path, mode: &str| {
    tabdat_bin()
      .current_dir(d)
      .args([mode, "-f"])
      .arg(&script)
      .output()
      .unwrap()
  };
  let file = "panel_gee_p4_predictions.csv";
  let mut exports = vec![];
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("MOM.csv"), INPUT).unwrap();
    let output = run_p4(d.path(), mode);
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    if mode == "--json" {
      let events: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
      let fits = events
        .iter()
        .filter(|e| {
          e["result_type"]
            .as_str()
            .unwrap()
            .ends_with("GaussianGeeResult")
        })
        .map(|e| &e["data"])
        .collect::<Vec<_>>();
      assert_eq!(fits.len(), 4);
      let models = events
        .iter()
        .filter(|e| e["result_type"] == "EstimateTableResult")
        .flat_map(|e| e["data"]["models"].as_array().unwrap())
        .collect::<Vec<_>>();
      assert_eq!(models.len(), 8);
      for (i, name) in ["ind", "exch", "ar1", "unstr"].iter().enumerate() {
        let b = fits[i];
        let w = models[2 * i];
        let a = models[2 * i + 1];
        assert_eq!(w["name"], *name);
        assert_eq!(a["name"], format!("{name}rob"));
        assert_eq!(a["covariance"], "unit_sandwich_G_over_G_minus_1");
        assert_eq!(a["covariance"], b["sandwich_covariance"]);
        assert_eq!(b["covariance_correction"], 32. / 31.);
        assert_eq!(b["sandwich"]["group_adjustment"], 32. / 31.);
        assert_eq!(a["panel"]["sandwich_adjustment"], 32. / 31.);
        assert!(w["panel"].get("sandwich_adjustment").is_none());
        assert_eq!(a["covariance_matrix"], b["sandwich"]["covariance"]);
        assert_eq!(w["covariance_matrix"], b["working"]["covariance"]);
        assert_eq!(a["sample"], w["sample"]);
        assert_eq!(a["observation_count"], 320);
      }
    } else {
      assert_eq!(
        text
          .matches("Unit sandwich covariance uses G/(G-1)")
          .count(),
        4
      );
      assert_eq!(
        text
          .matches("GEE sandwich multiplier\tNA\t1.032258\tNA\t1.032258")
          .count(),
        2
      );
      assert!(!text.contains("is uncorrected"));
    }
    let csv = fs::read_to_string(d.path().join(file)).unwrap();
    assert_eq!(csv.lines().count(), 321);
    exports.push(csv);
    fs::write(d.path().join(file), "existing").unwrap();
    assert!(!run_p4(d.path(), mode).status.success());
    assert_eq!(fs::read_to_string(d.path().join(file)).unwrap(), "existing");
  }
  assert_eq!(exports[0], exports[1]);
  for input in [
    INPUT.trim_end().rsplit_once('\n').unwrap().0.to_owned(),
    INPUT.replacen(",57,", ",,", 1),
  ] {
    let d = TestDir::new();
    fs::write(d.path().join("MOM.csv"), input).unwrap();
    let out = run_p4(d.path(), "--json");
    assert!(!out.status.success());
    assert!(
      !String::from_utf8(out.stdout)
        .unwrap()
        .contains("GaussianGeeResult")
    );
    assert!(!d.path().join(file).exists());
  }
}

#[test]
fn p4_joins_every_selected_draw_and_reports_three_standard_error_matrices() {
  let script = include_str!("../examples/mma21p1panel/gee_bootstrap_matrices.td")
    .replace("reps(500)", "reps(4)")
    .replace("AND 500", "AND 4")
    .replace("!=1500", "!=12")
    .replace("!=5320", "!=320");
  let mut exported = None;
  for mode in ["--json", "--text"] {
    let d = TestDir::new();
    fs::write(d.path().join("MOM.csv"), INPUT).unwrap();
    fs::write(
      d.path().join("gee_p4.td"),
      include_str!("../examples/mma21p1panel/gee_p4.td"),
    )
    .unwrap();
    fs::write(d.path().join("draws.td"), &script).unwrap();
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "draws.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("unstrbootse was not estimated"));
    let files = [
      "panel_gee_bootstrap_draws.csv",
      "panel_gee_bootstrap_matrices.csv",
    ]
    .map(|f| fs::read_to_string(d.path().join(f)).unwrap());
    if mode == "--text" {
      assert_eq!(Some(files), exported);
      assert_eq!(text.matches("Saved 8 coefficient rows").count(), 3);
      continue;
    }
    let events: Vec<Value> = text
      .lines()
      .map(|s| serde_json::from_str(s).unwrap())
      .collect();
    let draws = files[0].lines().skip(1).collect::<Vec<_>>();
    let matrices = files[1].lines().skip(1).collect::<Vec<_>>();
    assert_eq!((draws.len(), matrices.len()), (12, 3));
    assert_eq!(
      events[32]["data"]["replicate_cluster_indices"],
      events[33]["data"]["replicate_cluster_indices"]
    );
    for (i, (prefix, kind)) in [
      ("ind", "ClusterBootstrapOlsResult"),
      ("exch", "ExchangeableGaussianGeeBootstrapResult"),
      ("ar1", "Ar1GaussianGeeBootstrapResult"),
    ]
    .iter()
    .enumerate()
    {
      let e = &events[31 + i];
      assert_eq!(e["result_type"], *kind);
      let report = &e["data"];
      let meta = &report["coefficient_draws"];
      assert_eq!(meta["table_name"], format!("{prefix}_draws"));
      assert_eq!(meta["dataset"]["row_count"], 8);
      assert_eq!(meta["coefficient_index_base"], 0);
      assert_eq!(meta["replicate_base"], 1);
      for r in 0..4 {
        let row = draws[4 * i + r];
        assert!(row.starts_with(&format!("{},{prefix}bootse,{},320,lnwg,", i + 1, r + 1)));
        if i > 0 {
          let cols: Vec<_> = row.split(',').collect();
          for (j, c) in [6, 5].into_iter().enumerate() {
            let actual = cols[c].parse::<f64>().unwrap();
            let expected = report["replicate_coefficients"][r][j].as_f64().unwrap();
            assert!((actual - expected).abs() < 2e-14);
          }
        }
      }
      let row = matrices[i];
      assert!(row.starts_with(&format!("{prefix}bootse,")) && row.ends_with(",lnwg,320,4"));
      for (j, c) in [2, 1].into_iter().enumerate() {
        let actual = row.split(',').nth(c).unwrap().parse::<f64>().unwrap();
        let expected = report["coefficients"][j]["standard_error"]
          .as_f64()
          .unwrap();
        assert!((actual - expected).abs() < 2e-14);
      }
    }
    exported = Some(files);
  }
}

#[test]
fn pooled_gls_comparison_keeps_the_unreported_fourth_se_empty_and_audits_refits() {
  let bootstrap = include_str!("../examples/mma21p1panel/gee_bootstrap_matrices.td")
    .replace("reps(500)", "reps(4)")
    .replace("AND 500", "AND 4")
    .replace("!=1500", "!=12")
    .replace("!=5320", "!=320");
  let script = include_str!("../examples/mma21p1panel/pooled_gls.td")
    .replace("reps(500)", "reps(4)")
    .replace("replications=500", "replications=4");
  let mut exports = Vec::new();
  for mode in ["--json", "--text"] {
    let dir = TestDir::new();
    for (name, contents) in [
      ("MOM.csv", INPUT),
      (
        "gee_p4.td",
        include_str!("../examples/mma21p1panel/gee_p4.td"),
      ),
      ("gee_bootstrap_matrices.td", &bootstrap),
      ("pooled_gls.td", &script),
    ] {
      fs::write(dir.path().join(name), contents).unwrap();
    }
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "pooled_gls.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let export = fs::read_to_string(dir.path().join("pooled_gls.csv")).unwrap();
    assert_eq!(export.lines().count(), 5);
    for (line, name) in export.lines().skip(1).zip(["ind", "exch", "ar1", "unstr"]) {
      let fields = line.split(',').collect::<Vec<_>>();
      assert_eq!(fields.len(), 10);
      assert_eq!(fields[0], name);
      assert_eq!(fields[4].is_empty(), name == "unstr");
      assert_eq!(fields[7..9], ["320", "32"]);
      assert_eq!(fields[9], if name == "unstr" { "" } else { "4" });
    }
    exports.push(export);
    if mode == "--text" {
      assert!(text.contains("Attempts = 4, converged = "));
      assert!(text.contains("No redraws, bootstrap SEs or intervals"));
      continue;
    }
    let events = text
      .lines()
      .map(|r| serde_json::from_str::<Value>(r).unwrap())
      .collect::<Vec<_>>();
    let report = &events
      .iter()
      .find(|r| r["result_type"] == "PooledPivotStabilityResult")
      .unwrap()["data"];
    let ar = &events
      .iter()
      .find(|r| r["result_type"] == "Ar1GaussianGeeBootstrapResult")
      .unwrap()["data"];
    assert_eq!(
      report["replicate_cluster_indices"],
      ar["replicate_cluster_indices"]
    );
    assert_eq!(report["attempts"].as_array().unwrap().len(), 4);
    assert_eq!(report["cluster_count"], 32);
    assert_eq!(report["seed"], "10001");
    assert_eq!(report["bootstrap_inference"], false);
    assert!(report.get("covariance_matrix").is_none());
    let table = &events[events.len() - 2]["data"]["rows"];
    assert_eq!(table[3][4], Value::Null);
    assert_eq!(table[3][9], Value::Null);
    assert_eq!(report["original"]["coefficients"][1], table[3][2]);
    assert_eq!(
      report["successful"].as_u64().unwrap() + report["failed"].as_u64().unwrap(),
      4
    );
  }
  assert_eq!(exports[0], exports[1]);
}
