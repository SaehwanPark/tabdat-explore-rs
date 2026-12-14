mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

const DATA: &str = include_str!("../examples/poisson-offset/poisson_offset.csv");

#[test]
fn predict_confidence_limits_for_a_mean_and_future_count_limits_are_distinct() {
  for cmd in ["poisson", "nbreg"] {
    let dir = TestDir::new();
    fs::write(dir.path().join("data.csv"), DATA).unwrap();
    let script = format!(
      r#"use data.csv
{cmd} y x z, offset(log_time) cluster(person)
test x z
drop person y
predict log_mean, xb interval
predict log_mean_se, stdp
predict fitted, mu interval
predict fitted_se, mu se
predict future, n interval
export means.csv
"#
    );
    fs::write(dir.path().join("example.td"), script).unwrap();
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args(["--json", "-f", "example.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stdout)
    );
    let events = String::from_utf8_lossy(&out.stdout)
      .lines()
      .map(|l| serde_json::from_str::<Value>(l).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(events.len(), 10);
    assert_eq!(
      events[1]["data"]["reference_distribution"],
      "asymptotic_standard_normal"
    );
    assert_eq!(events[1]["data"]["cluster"]["group_count"], 6);
    assert_eq!(events[2]["data"]["df"], 2);
    assert!(
      events[4..9]
        .iter()
        .all(|r| r["result_type"] == "PredictionResult")
    );
    let data = fs::read_to_string(dir.path().join("means.csv")).unwrap();
    assert_eq!(data.lines().count(), 37);
    assert!(data.lines().next().unwrap().ends_with("log_mean,log_mean_lower,log_mean_upper,log_mean_se,fitted,fitted_lower,fitted_upper,fitted_se,future,future_lower,future_upper"));
    for row in data.lines().skip(1) {
      let r = row
        .split(',')
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
      let t = &r[r.len() - 11..];
      for j in 0..3 {
        assert!((t[j].exp() - t[4 + j]).abs() < 1e-11);
      }
      assert!((t[7] - t[4] * t[3]).abs() < 1e-11);
      assert!((t[8] - t[4]).abs() < 1e-11);
      assert_eq!((t[9].fract(), t[10].fract()), (0., 0.));
    }
  }
}

#[test]
fn count_mean_inference_scales_are_discoverable() {
  for topic in ["predict", "poisson", "nbreg"] {
    let out = tabdat_bin()
      .args(["--json", "--help-topic", topic])
      .output()
      .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    for s in ["mu se", "mu interval", "n interval", "stdp"] {
      assert!(text.contains(s), "{topic} lacks {s}");
    }
  }
}
