mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const DESIGN: &str = include_str!("../examples/mma18p1heterogeneity/duration_source.td");
const MODELS: &str = include_str!("../examples/mma18p1heterogeneity/duration_models.td");
const DATA: &str = include_str!("fixtures/duration_exponential/input.csv");

fn run(dir: &TestDir, mode: &str, source: &str, models: &str) -> Output {
  fs::write(dir.path().join("input.csv"), source).unwrap();
  fs::write(
    dir.path().join("duration_source.td"),
    DESIGN.replace("ema1996.dta", "input.csv"),
  )
  .unwrap();
  fs::write(dir.path().join("analysis.td"), models).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "analysis.td"])
    .output()
    .unwrap()
}

fn ok(out: Output) -> String {
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  String::from_utf8(out.stdout).unwrap()
}

// Broaden the simulated spells to give both mixtures interior maxima.
fn data() -> String {
  let mut out = String::new();
  for (i, line) in DATA.lines().enumerate() {
    let mut cells = line
      .split(',')
      .skip(1)
      .map(str::to_owned)
      .collect::<Vec<_>>();
    if i > 0 {
      cells[0] = cells[0].parse::<i64>().unwrap().pow(3).to_string();
    }
    out.push_str(&cells.join(","));
    out.push('\n');
  }
  out
}

#[test]
fn four_models_preserve_positions_and_distinguish_marginal_predictions_from_conditional_ratios() {
  let dir = TestDir::new();
  let log = ok(run(&dir, "--json", &data(), MODELS));
  let rows: Vec<Value> = log
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect();
  assert_eq!(rows.len(), 21);
  assert_eq!(rows[3]["data"]["rows"][0][0], 400);
  for (i, k) in [(5, 42), (8, 42), (10, 43), (12, 42)] {
    let r = &rows[i]["data"];
    assert_eq!(r["observation_count"], 400);
    assert_eq!(r["covariance_parameter_names"].as_array().unwrap().len(), k);
    assert_eq!(r["covariance_matrix"].as_array().unwrap().len(), k);
    assert!(r["likelihood_ratio_p_value"].is_null());
    if i > 8 {
      assert_eq!(r["covariance_parameter_names"][k - 1], "lnfrailty");
      assert_eq!(
        r["prediction_labels"]["hazard"],
        "marginal_population_hazard"
      );
    }
  }
  let model = &rows[12]["data"];
  assert_eq!(
    model["covariance_parameter_order"],
    "ph_coefficients_then_lnfrailty"
  );
  assert_eq!(model["failure_count"], 120);
  assert_eq!(
    model["null_model"],
    "intercept_frailty_refitted_same_sample"
  );
  assert_eq!(rows[17]["data"]["conditional_on_frailty"], true);
  let p = rows[17]["data"]["hazard_ratio"]["p_value"]
    .as_f64()
    .unwrap();
  assert!((p - rows[18]["data"]["p_value"].as_f64().unwrap()).abs() < 1e-10);
  let csv = fs::read_to_string(dir.path().join("duration_models.csv")).unwrap();
  assert_eq!(csv.lines().count(), 401);
  let variance = model["inverse_gaussian_frailty"]["variance"]
    .as_f64()
    .unwrap();
  for (i, line) in csv.lines().skip(1).enumerate() {
    let v: Vec<f64> = line.split(',').map(|s| s.parse().unwrap()).collect();
    assert_eq!(v.len(), 54);
    assert_eq!(v[0], (i + 1) as f64);
    let rate = v[50].exp();
    let factor = (1. + 2. * variance * rate * v[1]).sqrt();
    assert!((v[51] / (rate / factor) - 1.).abs() < 1e-9);
    assert!((v[52] - (factor - 1.) / variance).abs() < 1e-9);
    assert!((v[53] - (-v[52]).exp()).abs() < 1e-9);
  }
}

#[test]
fn mixed_exponential_hr_labels_and_ancillary_parameter_are_explicit() {
  let dir = TestDir::new();
  let commands = "use input.csv\nstreg spell reprate age, failure(censor1) dist(exponential) frailty(invgauss) hr\n";
  let text = ok(run(&dir, "--text", &data(), commands));
  for label in [
    "Independent mean-one inverse-Gaussian frailty",
    "lnfrailty =",
    "predictions are marginal",
    "Conditional on fixed frailty",
  ] {
    assert!(text.contains(label), "{text}");
  }
  assert!(!text.contains("Hazard is constant"));
  let log = ok(run(&dir, "--json", &data(), commands));
  let r: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
  let d = &r["data"];
  assert_eq!(
    d["hazard_ratio_scale"],
    "one_unit_at_fixed_other_predictors_and_frailty"
  );
  assert_eq!(d["hazard_ratios"].as_array().unwrap().len(), 2);
}

#[test]
fn invalid_spell_or_overlapping_causes_stop_before_any_fit_or_export() {
  let input = data();
  let first = input.lines().nth(1).unwrap();
  for invalid in [
    "0,0,0,0,0,",
    "1000,1,1,0,0,",
    "1000,0,0,0,2,",
    "1000,,,0,0,",
  ] {
    let dir = TestDir::new();
    let bad = input.replacen(first, &first.replacen("1000,0,0,0,0,", invalid, 1), 1);
    let out = run(&dir, "--json", &bad, MODELS);
    assert!(!out.status.success());
    let log = String::from_utf8(out.stdout).unwrap();
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(last["error"]["message"], "sql failed");
    assert_eq!(log.lines().count(), 4);
    assert!(
      last["error"]["path"]
        .as_str()
        .unwrap()
        .ends_with("duration_source.td")
    );
    assert!(!log.contains("NbregResult"));
    assert!(!dir.path().join("duration_models.csv").exists());
  }
}
