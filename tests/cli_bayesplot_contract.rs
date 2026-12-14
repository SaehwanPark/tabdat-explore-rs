mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn bayesplot_discovery_marks_native_export_requirements() {
  let query = |flag| {
    let output = tabdat_bin()
      .args(["--json", flag, "bayesplot"])
      .output()
      .unwrap();
    assert!(output.status.success());
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
  };
  let help = query("--help-topic");
  let schema = query("--describe-command");
  let syntax = schema["syntax"].as_str().unwrap();
  assert!(help["text"].as_str().unwrap().contains(syntax));
  assert_eq!(schema["help_topic"], "bayesplot");
  assert_eq!(
    schema["options"],
    json!([{"name":"saving","required":true},{"name":"noopen","required":true}])
  );
  for word in [
    "trace",
    "density",
    "autocorrelation",
    "saving(path.svg)",
    "noopen",
  ] {
    assert!(syntax.contains(word), "{word}");
  }
}

#[test]
fn bayesplot_json_and_text_describe_replayable_files_without_inline_samples() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    include_str!("../crates/tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"),
  )
  .unwrap();
  let run = |mode, dir| {
    let script = format!(
      r#"use data.csv
bayes, draws(18) burnin(10) chains(2) seed(42) thin(2): logit u x
bayesplot trace, saving("{dir}/path count.svg") noopen
bayesplot density, saving("{dir}/bins.svg") noopen
bayesplot autocorrelation, saving("{dir}/lags.svg") noopen
estat bayes
"#
    );
    fs::write(d.path().join("model.td"), script).unwrap();
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([mode, "-f", "model.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{} {}",
      String::from_utf8_lossy(&output.stdout),
      String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
  };
  let results = run("--json", "raw")
    .lines()
    .map(|v| serde_json::from_str::<Value>(v).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(results.len(), 6);
  let text = run("--text", "text");
  for (i, (kind, file)) in [
    ("trace", "path count.svg"),
    ("density", "bins.svg"),
    ("autocorrelation", "lags.svg"),
  ]
  .into_iter()
  .enumerate()
  {
    assert_eq!(results[i + 2]["result_type"], "BayesPlotResult");
    let result = &results[i + 2]["data"];
    assert_eq!(
      result,
      &json!({
        "kind":kind,"format":"svg","path":format!("raw/{file}"),"width":1100,"height":610,
        "command_name":"logit","outcome":"u","parameters":["Intercept","x"],
        "chains":2,"draws":18,"thin":2,"seed":42,"constant_chain_count":0,
        "bins":(i==1).then_some(18),"max_lag":(i==2).then_some(17)
      })
    );
    let read = |dir| fs::read(d.path().join(dir).join(file)).unwrap();
    assert_eq!(read("raw"), read("text"));
    assert!(text.contains(&format!("Saved Bayesian {kind} diagnostics to text/{file} (2 parameters, chains = 2, draws per chain = 18)")));
  }
  assert!(!text.contains("<svg"));
  let rows = results[5]["data"]["rows"].as_array().unwrap();
  assert_eq!(rows.len(), 11);
  assert_eq!(rows[10], json!(["sampler", "divergence_count", null]));
  assert_eq!(
    rows[2],
    json!([
      "Intercept",
      "r_hat",
      results[1]["data"]["diagnostics"][0]["r_hat"]
    ])
  );
}
