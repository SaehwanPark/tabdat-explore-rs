mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn native_joint_quantile_bootstrap_reports_r_covariance_and_preserves_predictions() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/quantile-bootstrap/inputs.csv"),
  )
  .unwrap();
  let mut comparisons = 0;
  for (case, seed, option, prepare) in [
    ("joint", "18446744073709551615", "", ""),
    ("noconstant", "7", " noconstant", ""),
    ("shifted", "7", "", "replace y = y + 100\n"),
    ("rescaled", "7", "", "replace x = x * 100\n"),
  ] {
    fs::write(d.path().join("fit.td"),format!("use data.csv\n{prepare}regress y x z\npredict original\nestimates store original\nbootstrap y x z, quantiles(.2 .5 .8) seed({seed}) reps(40){option}\npredict preserved\nexport predictions.csv, replace\n")).unwrap();
    let run = |mode| {
      tabdat_bin()
        .current_dir(d.path())
        .args([mode, "-f", "fit.td"])
        .output()
        .unwrap()
    };
    let o = run("--json");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let events: Vec<Value> = String::from_utf8(o.stdout)
      .unwrap()
      .lines()
      .map(|l| serde_json::from_str(l).unwrap())
      .collect();
    let r = &events
      .iter()
      .find(|e| e["result_type"] == "QuantileBootstrapResult")
      .unwrap()["data"];
    assert_eq!(r["seed"], seed);
    assert_eq!(r["estimator"], "iid_pairs_bootstrap_joint_quantiles");
    assert_eq!(r["covariance_convention"], "common_iid_pairs_b_minus_1");
    assert_eq!(r["simultaneous_coverage"], false);
    assert_eq!(
      r["sample"],
      serde_json::json!({"total_observations":120,"dropped_observations":0})
    );
    assert_eq!(
      r["coefficients"][0]["name"],
      if case == "noconstant" {
        "q0.2:x"
      } else {
        "q0.2:intercept"
      }
    );
    for line in
      include_str!("../crates/tabdat-stats/tests/fixtures/quantile-bootstrap/reference.csv")
        .lines()
        .skip(1)
    {
      let row: Vec<_> = line.split(',').collect();
      if row[0] != case {
        continue;
      }
      let a = r.pointer(row[1]).unwrap().as_f64().unwrap();
      let e: f64 = row[2].parse().unwrap();
      assert!((a - e).abs() <= 1e-8, "{row:?}: {a} != {e}");
      comparisons += 1;
    }
    let csv = fs::read(d.path().join("predictions.csv")).unwrap();
    let csv_text = String::from_utf8(csv.clone()).unwrap();
    let header: Vec<_> = csv_text.lines().next().unwrap().split(',').collect();
    let original = header.iter().position(|v| *v == "original").unwrap();
    let preserved = header.iter().position(|v| *v == "preserved").unwrap();
    for line in csv_text.lines().skip(1) {
      let row: Vec<_> = line.split(',').collect();
      assert_eq!(row[original], row[preserved]);
    }
    let t = run("--text");
    assert!(t.status.success(), "{}", String::from_utf8_lossy(&t.stderr));
    let text = String::from_utf8(t.stdout).unwrap();
    assert!(text.contains("no simultaneous coverage"));
    assert!(text.contains(seed));
    assert_eq!(fs::read(d.path().join("predictions.csv")).unwrap(), csv);
  }
  assert_eq!(comparisons, 477);
}

#[test]
fn whole_cluster_pairs_quantiles_report_cluster_contract_and_preserve_predictions() {
  let d = TestDir::new();
  let raw =
    include_str!("../crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv");
  fs::write(d.path().join("data.csv"), raw).unwrap();
  let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("examples/cluster-quantile-bootstrap/cluster_quantiles.td");
  let run = |mode| {
    tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f"])
      .arg(&script)
      .output()
      .unwrap()
  };

  let json = run("--json");
  assert!(
    json.status.success(),
    "{}",
    String::from_utf8_lossy(&json.stderr)
  );
  let events: Vec<Value> = String::from_utf8(json.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let result = &events
    .iter()
    .find(|event| event["result_type"] == "QuantileBootstrapResult")
    .unwrap()["data"];
  assert_eq!(
    result["estimator"],
    "whole_cluster_pairs_bootstrap_joint_quantiles"
  );
  assert_eq!(
    result["covariance_convention"],
    "common_whole_cluster_pairs_b_minus_1"
  );
  assert_eq!(result["cluster_variable"], "group");
  assert_eq!(result["cluster_count"], 20);
  assert_eq!(
    result["cluster_sizes"],
    serde_json::json!([4, 5, 6, 5].repeat(5))
  );
  assert_eq!(result["replications"], 80);
  assert_eq!(
    result["sample"],
    serde_json::json!({"total_observations": 103, "dropped_observations": 3})
  );
  let replicate_counts = result["replicate_observation_counts"].as_array().unwrap();
  assert_eq!(replicate_counts.len(), 80);
  assert_eq!(
    replicate_counts.iter().filter_map(Value::as_u64).min(),
    Some(93)
  );
  assert_eq!(
    replicate_counts.iter().filter_map(Value::as_u64).max(),
    Some(108)
  );

  let csv = fs::read(d.path().join("cluster_quantile_predictions.csv")).unwrap();
  let csv_text = String::from_utf8(csv.clone()).unwrap();
  let headers: Vec<_> = csv_text.lines().next().unwrap().split(',').collect();
  let original = headers
    .iter()
    .position(|name| *name == "original_fit")
    .unwrap();
  let preserved = headers
    .iter()
    .position(|name| *name == "preserved_fit")
    .unwrap();
  for line in csv_text.lines().skip(1) {
    let row: Vec<_> = line.split(',').collect();
    assert_eq!(row[original], row[preserved]);
  }

  fs::remove_file(d.path().join("cluster_quantile_predictions.csv")).unwrap();
  let text = run("--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  let text = String::from_utf8(text.stdout).unwrap();
  assert!(text.contains("Joint whole-cluster pairs-bootstrap quantiles"));
  assert!(text.contains("cluster variable = group"));
  assert!(text.contains("replicate N ranges from 93 to 108"));
  assert!(text.contains("not survey or few-cluster inference"));
  assert_eq!(
    fs::read(d.path().join("cluster_quantile_predictions.csv")).unwrap(),
    csv
  );

  fs::write(
    d.path().join("small.csv"),
    "y,x,g\n1,0,a\n3,1,a\n5,2,a\n2,0,b\n4,1,b\n7,2,b\n",
  )
  .unwrap();
  fs::write(
    d.path().join("failure.td"),
    "use small.csv\nbootstrap y x, quantiles(.5) cluster(g) seed(1) reps(10)\nexport must_not_exist.csv\n",
  )
  .unwrap();
  let failure = tabdat_bin()
    .current_dir(d.path())
    .args(["--json", "-f", "failure.td"])
    .output()
    .unwrap();
  assert!(!failure.status.success());
  assert!(!d.path().join("must_not_exist.csv").exists());
}

#[test]
fn actual_household_script_preserves_median_prediction_and_checks_source_keys() {
  let d = TestDir::new();
  fs::write(
    d.path().join("qreg.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/quantile_workflow/inputs.csv"),
  )
  .unwrap();
  let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("examples/mma04p2qreg/joint_bootstrap.td");
  let run = |mode| {
    tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f"])
      .arg(&script)
      .output()
      .unwrap()
  };
  let o = run("--json");
  assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
  let events: Vec<Value> = String::from_utf8(o.stdout)
    .unwrap()
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  let fit = &events
    .iter()
    .find(|e| e["result_type"] == "QuantileBootstrapResult")
    .unwrap()["data"];
  assert_eq!(fit["quantiles"].as_array().unwrap().len(), 19);
  assert_eq!(fit["replications"], 200);
  let path = d.path().join("quantile_bootstrap_cohort.csv");
  let bytes = fs::read(&path).unwrap();
  let actual = String::from_utf8(bytes.clone()).unwrap();
  let reference =
    include_str!("../crates/tabdat-stats/tests/fixtures/quantile_workflow/predictions.csv");
  let expected_header: Vec<_> = reference.lines().next().unwrap().split(',').collect();
  let headers: Vec<_> = actual.lines().next().unwrap().split(',').collect();
  assert_eq!(actual.lines().count(), reference.lines().count());
  for (a, e) in actual.lines().skip(1).zip(reference.lines().skip(1)) {
    let a: Vec<_> = a.split(',').collect();
    let e: Vec<_> = e.split(',').collect();
    for name in [
      "source_row",
      "lntotal",
      "lnmed",
      "median",
      "median_residual",
    ] {
      let x = a[headers.iter().position(|v| *v == name).unwrap()]
        .parse::<f64>()
        .unwrap();
      let ref_name = if name == "median" { "q50" } else { name };
      let y = e[expected_header.iter().position(|v| *v == ref_name).unwrap()]
        .parse::<f64>()
        .unwrap();
      assert!((x - y).abs() < 1e-8, "{name}: {x} != {y}");
    }
  }
  // The source-key guard fails before any bootstrap or export work.
  let input = include_str!("../crates/tabdat-stats/tests/fixtures/quantile_workflow/inputs.csv");
  let mut invalid = input.to_owned();
  invalid.push_str(input.lines().nth(1).unwrap());
  invalid.push('\n');
  fs::write(d.path().join("qreg.csv"), invalid).unwrap();
  assert!(!run("--json").status.success());
  assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn quantile_coefdraws_add_only_metadata_and_export_identical_paired_rows() {
  for (series, data, options) in [
    (
      "iid",
      include_str!("../crates/tabdat-stats/tests/fixtures/quantile-bootstrap/inputs.csv"),
      "seed(18446744073709551615)",
    ),
    (
      "cluster",
      include_str!("../crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv"),
      "seed(918273) cluster(group)",
    ),
  ] {
    let dir = TestDir::new();
    fs::write(dir.path().join("data.csv"), data).unwrap();
    let base = format!("bootstrap y x z, quantiles(.25 .75) contrast(x) reps(8) {options}");
    fs::write(dir.path().join("draws.td"),
       format!("use data.csv\nregress y x z\n{base}\n{base} coefdraws(pairs)\npredict preserved\nuse pairs\nexport refits.csv, replace\n")).unwrap();
    let mut outputs = vec![];
    for mode in ["--json", "--text"] {
      let out = tabdat_bin()
        .current_dir(dir.path())
        .args([mode, "-f", "draws.td"])
        .output()
        .unwrap();
      assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
      );
      let text = String::from_utf8(out.stdout).unwrap();
      if mode == "--json" {
        let mut reports = text
          .lines()
          .map(|l| serde_json::from_str::<Value>(l).unwrap())
          .filter(|e| e["result_type"] == "QuantileBootstrapResult")
          .collect::<Vec<_>>();
        assert_eq!(reports.len(), 2);
        let table = reports[1]["data"]
          .as_object_mut()
          .unwrap()
          .remove("coefficient_draws")
          .unwrap();
        assert_eq!(reports[0], reports[1]);
        assert_eq!(table["table_name"], "pairs");
        assert_eq!(table["dataset"]["row_count"], 48);
        assert_eq!(table["replicate_base"], 1);
        assert_eq!(table["coefficient_index_base"], 0);
      } else {
        assert_eq!(
          text
            .matches("Saved 48 coefficient rows in pairs. Run use pairs")
            .count(),
          1
        );
        assert_eq!(text.contains("IID complete-row pairs"), series == "iid");
        assert_eq!(text.contains("Joint whole-cluster"), series == "cluster");
      }
      let csv = fs::read_to_string(dir.path().join("refits.csv")).unwrap();
      let mut lines = csv.lines();
      assert_eq!(
        lines.next().unwrap(),
        "replicate,observation_count,coefficient_index,term,estimate"
      );
      for item in
        include_str!("../crates/tabdat-stats/tests/fixtures/quantile-bootstrap/coefficients.csv")
          .lines()
          .filter(|s| s.starts_with(series))
      {
        let cols = item.split(',').collect::<Vec<_>>();
        for (j, expected) in cols[3..].iter().enumerate() {
          let record = lines.next().unwrap().split(',').collect::<Vec<_>>();
          let prefix = if j < 3 { "q0.25" } else { "q0.75" };
          let term = format!("{prefix}:{}", ["intercept", "x", "z"][j % 3]);
          assert_eq!(&record[..2], &cols[1..3]);
          assert_eq!(record[2], j.to_string());
          assert_eq!(record[3], term);
          assert!(
            (record[4].parse::<f64>().unwrap() - expected.parse::<f64>().unwrap()).abs() < 1e-9
          );
        }
      }
      assert!(lines.next().is_none());
      outputs.push(csv);
    }
    assert_eq!(outputs[0], outputs[1]);
  }
}
