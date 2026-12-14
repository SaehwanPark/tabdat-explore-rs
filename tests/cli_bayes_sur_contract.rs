mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

const SCRIPT: &str = include_str!("../examples/mma13p2bayesgibbs/joint/paired.td");
const INPUT: &str = include_str!("../crates/tabdat-stats/tests/fixtures/sureg/sample.csv");

fn run(text: &str, mode: &str) -> (TestDir, std::process::Output) {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("observations.csv"),
    INPUT.replacen("id,a,b,c3,", "row,x1,x2,c3,", 1),
  )
  .unwrap();
  fs::write(dir.path().join("fit.td"), text).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "fit.td"])
    .output()
    .unwrap();
  (dir, out)
}

#[test]
fn paired_script_reports_the_prior_and_joint_posterior_without_raw_draws() {
  let script = SCRIPT.replace(
    "draws(50000) burnin(5000) chains(1)",
    "draws(60) burnin(17) chains(2) thin(2) prior(coefficients,normal(0,1))",
  );
  let (dir, out) = run(&script, "--json");
  assert!(out.status.success(), "{out:?}");
  let data: Vec<Value> = String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|r| serde_json::from_str(r).unwrap())
    .collect();
  assert_eq!(data.len(), 15);
  assert_eq!(data[1]["result_type"], "BayesMcmcResult");
  let fit = &data[1]["data"];
  assert_eq!(fit["command_name"], "sureg");
  assert_eq!(fit["sampler"], "normal_wishart_gibbs");
  assert_eq!(fit["equations"][0]["outcome"], "y1");
  assert_eq!(fit["equations"][1]["predictors"], json!(["x2"]));
  assert_eq!(fit["observation_count"], 46);
  assert_eq!(fit["sample"]["dropped_observations"], 2);
  assert_eq!(fit["coefficient_prior_variance"], 1.);
  assert_eq!(
    fit["precision_prior"],
    json!({"family":"wishart","df":5,"scale":[[1,0],[0,1]]})
  );
  assert!(fit.get("samples").is_none());
  assert_eq!(fit["estimates"].as_array().unwrap().len(), 7);
  assert_eq!(fit["estimates"][5]["name"], "sigma12");
  assert_eq!(data[2]["data"]["rows"].as_array().unwrap().len(), 36);
  assert_eq!(data[3]["result_type"], "BayesLincomResult");
  let diff = &data[3]["data"];
  for field in [
    "mean",
    "sd",
    "mcse",
    "probability_positive",
    "ci_lower",
    "ci_upper",
  ] {
    assert!(diff[field].is_number(), "{diff}");
  }
  assert!(diff.get("p_value").is_none());
  assert_eq!(diff["ci_level"], 0.95);
  assert_eq!(diff["mcse"], diff["diagnostics"]["mcse_mean"]);
  for (i, file) in [(4, "joint_density.svg"), (5, "joint_acf.svg")] {
    assert_eq!(data[i]["result_type"], "BayesPlotResult");
    let svg = fs::read_to_string(dir.path().join(file)).unwrap();
    assert!(svg.contains("Paired Gaussian regression"));
    assert!(svg.contains("sigma12"));
    assert!(svg.contains("<title>y1__intercept</title>y1__intercept</text>"));
    assert!(svg.contains("<title>y2__intercept</title>y2__intercept</text>"));
    assert!(svg.contains("y2__x2"));
  }
  for (i, file) in [(12, "first.parquet"), (13, "second.parquet")] {
    assert_eq!(data[i]["result_type"], "PosteriorDrawsSavedResult");
    assert_eq!(data[i]["data"]["row_count"], 1200);
    assert!(dir.path().join(file).is_file());
  }
  let (other, terminal) = run(&script, "--text");
  assert!(terminal.status.success(), "{terminal:?}");
  let text = String::from_utf8_lossy(&terminal.stdout);
  for phrase in [
    "Bayesian sureg",
    "Wishart(5, I)",
    "Posterior contrast",
    "Pr(contrast > 0)",
    "sigma12",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
  assert!(!text.contains("Intercept prior at mean predictors"));
  assert_eq!(
    fs::read(dir.path().join("joint_predictions.csv")).unwrap(),
    fs::read(other.path().join("joint_predictions.csv")).unwrap()
  );
}

#[test]
fn unknown_equations_and_reused_paths_stop_scripts_without_overwriting_draws() {
  let prefix =
    "use observations.csv\nbayes, chains(1) draws(25) burnin(10): sureg (y1 x1)(y2 x2)\n";
  let save = "predict ignored, posterior_predictive saving(first.parquet)";
  let (_, out) = run(&format!("{prefix}{save} equation(typo)\n"), "--json");
  assert!(!out.status.success());
  assert!(String::from_utf8_lossy(&out.stdout).contains("unknown equation"));
  let (dir, out) = run(
    &format!("{prefix}{save}\n{save} equation(y2)\nexport wrong.csv\n"),
    "--json",
  );
  assert!(!out.status.success());
  assert_eq!(
    String::from_utf8_lossy(&out.stdout)
      .matches("PosteriorDrawsSavedResult")
      .count(),
    1
  );
  assert!(dir.path().join("first.parquet").is_file());
  assert!(!dir.path().join("wrong.csv").exists());
}

#[test]
fn system_priors_and_predictions_are_discoverable() {
  for (flag, topic, term) in [
    ("--describe-command", "bayes", "sureg (y1 x1) (y2 x2)"),
    (
      "--help-topic",
      "bayes_prefix",
      "prior(coefficients,normal(0,1))",
    ),
    ("--help-topic", "predict", "bayes: sureg"),
    ("--help-topic", "lincom", "strictly above zero"),
  ] {
    let out = tabdat_bin().args(["--json", flag, topic]).output().unwrap();
    assert!(out.status.success());
    assert!(
      String::from_utf8_lossy(&out.stdout).contains(term),
      "{term}"
    );
  }
}
