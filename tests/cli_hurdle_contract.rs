mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn hurdle_is_discoverable_with_an_explicit_positive_logit() {
  let read = |flag| {
    let out = tabdat_bin()
      .args(["--json", flag, "hurdle"])
      .output()
      .unwrap();
    assert!(out.status.success());
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
  };
  let schema = read("--describe-command");
  assert_eq!(
    schema["options"][0],
    json!({"name":"positive","required":true})
  );
  assert_eq!(schema["options"][1], json!({"name":"nb2","required":false}));
  let help = read("--help-topic");
  let text = help["text"].as_str().unwrap();
  for part in [
    schema["syntax"].as_str().unwrap(),
    "P(Y=0) = 1-p",
    "zero-truncated",
    "positive",
    "underflow",
  ] {
    assert!(text.contains(part), "{part}");
  }
}

#[test]
fn hurdle_reports_distinguish_participation_from_the_conditional_and_overall_means() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/zero_inflated/inputs.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("hurdle.td"),"use data.csv\nhurdle y x w, positive(z x)\nhurdle y x w, positive(z x) nb2 cluster(unit)\nestat gof\npredict any_y, pr\npredict size_y, positive\npredict avg_y, n\npredict zero_y, pmf(0)\nhead 1\n").unwrap();
  let run = |mode| {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "hurdle.td"])
      .output()
      .unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
  };
  let events: Vec<Value> = run("--json")
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  assert_eq!(events.len(), 9);
  for (i, model, parameters, mode, ll) in [
    (1, "hurdle_poisson", 6, "nonrobust", -579.791816465525),
    (2, "hurdle_nb2", 7, "cluster(unit)", -571.5756572095122),
  ] {
    let event = &events[i];
    assert_eq!(event["result_type"], "HurdleRegressionResult");
    let d = &event["data"];
    assert_eq!(d["estimator"], model);
    assert_eq!(d["positive_predictors"], json!(["z", "x"]));
    assert_eq!(d["positive_link"], "logit");
    assert_eq!(d["zero_truncated"], true);
    assert_eq!(d["positive_observations"], 189);
    assert_eq!(d["null_model"], "count_and_positive_intercepts");
    assert_eq!(d["parameter_count"], parameters);
    assert_eq!(d["covariance"], mode);
    assert_eq!(d["covariance_parameter_names"][3], "positive:intercept");
    assert_eq!(d["covariance_matrix"].as_array().unwrap().len(), parameters);
    assert!(d.get("inflate_predictors").is_none() && d.get("inflation_link").is_none());
    assert!((d["log_likelihood"].as_f64().unwrap() - ll).abs() < 2e-8);
  }
  assert_eq!(events[2]["data"]["cluster"]["group_count"], 60);
  assert_eq!(
    events[3]["data"]["rows"][0][1],
    events[2]["data"]["log_likelihood"]
  );
  let row = &events[8]["data"]["rows"][0];
  for (i, expected) in [
    0.3418309332503009,
    3.1694737528780603,
    1.083424170858641,
    0.6581690667496991,
  ]
  .iter()
  .enumerate()
  {
    assert!((row[5 + i].as_f64().unwrap() - expected).abs() < 2e-8);
  }
  let text = run("--text");
  for label in [
    "Hurdle Poisson",
    "Hurdle NB2",
    "logit participation",
    "Positive counts = 189",
    "log odds of Y > 0",
    "before zero truncation",
    "lnalpha",
  ] {
    assert!(text.contains(label), "{label}");
  }
  assert!(!text.contains("structural-zero"));
}
