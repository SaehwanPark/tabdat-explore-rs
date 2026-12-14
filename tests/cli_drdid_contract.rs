mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn paired_att_and_diagnostics_across_batch_modes() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/drdid/pairs.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("demo.td"),
    r#"use data.csv
sql """
SELECT id,0 AS post,treated,x,w,y0 AS y FROM active
UNION ALL
SELECT id,1 AS post,treated,NULL,NULL,y1 AS y FROM active
ORDER BY id,post
""" into paired
panel id post
drdid y x w, treat(treated) post(post)
estat drdid
drdid y x w, treat(treated) post(post) robust bootstrap(49) seed(1821)
drdid y x w, treat(treated) post(post) method(or) robust
estat drdid
"#,
  )
  .unwrap();
  for mode in ["--json", "--text"] {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "demo.td"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let body = String::from_utf8(out.stdout).unwrap();
    if mode == "--text" {
      for text in [
        "Two-period panel DID (AIPW)",
        "144 paired units",
        "Effective controls = 34.38",
        "49 refits, seed 1821",
        "absolute-deviation CI",
        "conditional parallel trends",
        "Untreated Units (Pre/Post)",
      ] {
        assert!(body.contains(text), "{text}");
      }
      continue;
    }
    let events = body
      .lines()
      .map(|l| serde_json::from_str::<Value>(l).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(events.len(), 8);
    assert_eq!(events[3]["result_type"], "DrDidRegressionResult");
    let fit = &events[3]["data"];
    assert_eq!(fit["method"], "aipw");
    assert_eq!(fit["covariance"], "nonrobust");
    assert_eq!(fit["covariance_method"], "paired_unit_influence");
    assert_eq!(fit["covariates"], json!(["x", "w"]));
    assert_eq!(fit["notes"], json!([]));
    assert_eq!(
      fit["sample"],
      json!({"total_observations":288,"dropped_observations":0})
    );
    assert!(fit.get("influence").is_none());
    assert_eq!(fit["observation_count"], 288);
    assert_eq!(fit["coefficients"][0]["name"], "ATT");
    assert_eq!(fit["lci"], fit["analytic"]["confidence_lower"]);
    assert_eq!(fit["uci"], fit["analytic"]["confidence_upper"]);
    assert_eq!(
      events[4]["data"]["rows"][8],
      json!(["Effective Controls", "34.377796"])
    );
    let b = &events[5]["data"];
    assert_eq!(b["analytic"], fit["analytic"]);
    assert_eq!(b["covariance"], "bootstrap");
    assert_eq!(b["confidence_method"], "paired_absolute_deviation");
    assert_eq!(b["bootstrap"]["estimates"].as_array().unwrap().len(), 49);
    assert!((b["lci"].as_f64().unwrap() - 1.14079434385514).abs() < 1e-8);
    assert!((b["uci"].as_f64().unwrap() - 1.91976695587491).abs() < 1e-8);
    assert_eq!(events[6]["data"]["covariance"], "robust");
    assert_eq!(events[7]["data"]["rows"].as_array().unwrap().len(), 3);
  }
}

#[test]
fn drdid_discovery_and_help_explain_baseline_roles_and_bootstrap() {
  let read = |flag, name| {
    let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
    assert!(out.status.success());
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = read("--describe-command", "drdid");
  assert_eq!(
    schema["options"],
    json!([
      {"name":"treat","required":true},{"name":"post","required":true},
      {"name":"method","required":false},{"name":"robust","required":false},
      {"name":"bootstrap","required":false},{"name":"seed","required":false}
    ])
  );
  assert!(
    read("--describe-command", "estat")["syntax"]
      .as_str()
      .unwrap()
      .contains("estat drdid")
  );
  let help = read("--help-topic", "drdid");
  for text in [
    "Post covariates are unused",
    "0.995",
    "interquartile range",
    "parallel untreated trends",
  ] {
    assert!(help["text"].as_str().unwrap().contains(text), "{text}");
  }
}
