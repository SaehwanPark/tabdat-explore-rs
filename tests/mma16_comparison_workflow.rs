mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn original_simulation_produces_four_ordered_comparisons_and_all_row_predictions() {
  let mut previous = None;
  for mode in ["--json", "--text"] {
    let dir = TestDir::new();
    for (name, data) in [
      (
        "mma16_seed.csv",
        include_str!("../examples/mma16p1tobit/mma16_seed.csv"),
      ),
      (
        "simulation.td",
        include_str!("../examples/mma16p1tobit/simulation.td"),
      ),
      (
        "comparisons.td",
        include_str!("../examples/mma16p1tobit/comparisons.td"),
      ),
    ] {
      fs::write(dir.path().join(name), data).unwrap();
    }
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "comparisons.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let screen = String::from_utf8(output.stdout).unwrap();
    let csv = fs::read_to_string(dir.path().join("mma16_comparison_predictions.csv")).unwrap();
    assert_eq!(csv.lines().count(), 201);
    for row in csv.lines().skip(1) {
      let cells: Vec<_> = row.split(',').collect();
      assert_eq!(cells.len(), 20);
      assert!(
        cells[7..]
          .iter()
          .all(|v| v.parse::<f64>().unwrap().is_finite())
      );
    }
    if mode == "--text" {
      assert_eq!(Some(csv), previous);
      assert_eq!(screen.matches("Stored fit comparison").count(), 4);
      for token in [
        "Tobit sigma standard error\t59.149933\tNA",
        "Select lnwage coefficient\t1.173851",
        "Selected rows\t130",
        "Selection exclusions\tnone",
        "Log likelihood (descriptive)\tNA",
        "mills_coefficient standard error\t760.501135",
        "no joint likelihood or cross-equation test",
      ] {
        assert!(screen.contains(token), "missing {token}");
      }
      continue;
    }
    previous = Some(csv);
    let events: Vec<Value> = screen
      .lines()
      .map(|l| serde_json::from_str(l).unwrap())
      .collect();
    assert_eq!(events.len(), 45);
    for (i, names) in [
      "ols censols truncols",
      "censtobit probit",
      "heck2step heck2srobust",
      "heckman",
    ]
    .iter()
    .enumerate()
    {
      let e = &events[40 + i];
      assert_eq!(e["result_type"], "EstimateTableResult");
      let labels: Vec<_> = e["data"]["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
      assert_eq!(labels.join(" "), *names);
    }
    let tobit = &events[41]["data"]["models"][0];
    assert_eq!(
      tobit["log_likelihood_convention"],
      events[17]["data"]["log_likelihood_convention"]
    );
    assert_eq!(
      tobit["covariance_matrix"],
      events[17]["data"]["covariance_matrix"]
    );
    assert_eq!(
      tobit["limited_outcome"]["scale"],
      events[17]["data"]["scale"]
    );
    assert_eq!(tobit["limited_outcome"]["left_censored_count"], 70);
    assert_eq!(tobit["covariance_parameter_names"][2], "lnsigma");
    assert!(
      events[41]["data"]["models"][1]
        .get("limited_outcome")
        .is_none()
    );
    let heck = &events[43]["data"]["models"][0];
    let detail = &heck["limited_outcome"];
    assert_eq!(heck["observation_count"], 200);
    assert_eq!(detail["selected_count"], 130);
    assert_eq!(
      detail["selected_sample"],
      events[40]["data"]["models"][2]["sample"]
    );
    assert_eq!(
      detail["selection_covariance_matrix"],
      events[20]["data"]["covariance_matrix"]
    );
    assert_eq!(
      heck["covariance_matrix"],
      events[32]["data"]["covariance_matrix"]
    );
    assert!(heck["log_likelihood"].is_null());
    assert_eq!(heck["coefficients"][2]["name"], "mills_coefficient");
    let se = heck["coefficients"][1]["standard_error"].as_f64().unwrap();
    assert!((se - 425.00267176535).abs() < 1e-7);
  }
}
