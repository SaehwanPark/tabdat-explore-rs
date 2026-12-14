mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn fractional_syntax_and_help_match_the_available_inference() {
  let get = |flag| {
    let out = tabdat_bin()
      .args(["--json", flag, "fracreg"])
      .output()
      .unwrap();
    assert!(out.status.success());
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = get("--describe-command");
  let help = get("--help-topic");
  let text = help["text"].as_str().unwrap();
  for needle in [
    schema["syntax"].as_str().unwrap(),
    "N/(N-1)",
    "G/(G-1)",
    "pr se",
    "pr interval",
    "zeros and ones",
  ] {
    assert!(text.contains(needle), "{needle}");
  }
  for (i, name) in ["link", "depvar", "indepvars"].iter().enumerate() {
    assert_eq!(schema["arguments"][i]["name"], *name);
    assert_eq!(schema["arguments"][i]["required"], true);
  }
  for (i, name) in ["robust", "cluster", "noconstant"].iter().enumerate() {
    assert_eq!(schema["options"][i]["name"], *name);
    assert_eq!(schema["options"][i]["required"], false);
  }
}

#[test]
fn fractional_quasi_likelihood_and_endpoint_counts_are_distinct_from_binary_ml() {
  let d = TestDir::new();
  fs::write(
    d.path().join("design.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/fractional/design.csv"),
  )
  .unwrap();
  fs::write(d.path().join("fit.td"),
    "use design.csv\nfracreg logit y x d\npredict share, mean\nfracreg logit y x d, robust\nfracreg probit y x d, cluster(g) noconstant\npredict estimate, pr interval\npredict uncertainty, pr se\nhead 1\n").unwrap();
  let run = |mode| {
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "fit.td"])
      .output()
      .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
  };
  let json = run("--json");
  assert_eq!(json, run("--json"));
  let rows = json
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(rows.len(), 8);
  assert_eq!(rows[1]["data"], rows[3]["data"]);
  for (i, link, k, cov) in [
    (1, "logit", 3, "robust_sandwich_n_over_n_minus_1"),
    (4, "probit", 2, "cluster_sandwich_g_over_g_minus_1"),
  ] {
    assert_eq!(rows[i]["result_type"], "FractionalRegressionResult");
    let f = &rows[i]["data"];
    assert_eq!(f["link"], link);
    assert_eq!(f["estimator"], "fracreg");
    assert_eq!(f["covariance"], cov);
    assert_eq!(f["bread"], "inverse_observed_information");
    assert_eq!(f["weighting"], "equal_rows");
    assert_eq!(
      f["sample"],
      json!({"total_observations":43,"dropped_observations":0})
    );
    assert_eq!(f["observation_count"], 43);
    assert_eq!(f["zero_count"], 1);
    assert_eq!(f["one_count"], 3);
    assert_eq!(f["include_intercept"], k == 3);
    assert_eq!(f["coefficients"].as_array().unwrap().len(), k);
    assert_eq!(f["covariance_matrix"].as_array().unwrap().len(), k);
    assert_eq!(f["omnibus_wald"]["degrees_of_freedom"], 2);
    assert_eq!(f["reference_distribution"], "asymptotic_standard_normal");
    assert_eq!(f["converged"], true);
    for absent in [
      "event_count",
      "log_likelihood",
      "likelihood_ratio",
      "mcfadden_r_squared",
      "fitted_means",
    ] {
      assert!(f.get(absent).is_none());
    }
  }
  assert!(
    (rows[1]["data"]["quasi_log_likelihood"].as_f64().unwrap() + 28.9437602695741).abs() < 1e-10
  );
  assert_eq!(
    rows[4]["data"]["cluster"],
    json!({"variable":"g","group_count":7})
  );
  assert!(
    (rows[4]["data"]["null_quasi_log_likelihood"]
      .as_f64()
      .unwrap()
      + 43. * std::f64::consts::LN_2)
      .abs()
      < 1e-12
  );
  let text = run("--text");
  for needle in [
    "Fractional logit",
    "Fractional probit",
    "zeros = 1, ones = 3",
    "Bernoulli quasi-log likelihood",
    "N/(N-1)",
    "G/(G-1)",
    "Omnibus Wald",
    "estimate_upper",
  ] {
    assert!(text.contains(needle), "{needle}: {text}");
  }
}
