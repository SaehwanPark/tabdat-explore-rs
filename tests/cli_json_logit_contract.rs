use serde_json::Value;
use std::io::Write as IoWrite;
use std::{
  fmt::Write,
  fs,
  path::PathBuf,
  process::{Command, Output},
  sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
  fn new() -> Self {
    let root = std::env::temp_dir().join(format!(
      "tabdat-logit-cli-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).unwrap();
    let mut csv = String::from("source_row,y,x1,x2\n");
    for i in 1..=40 {
      let x1 = ((i * 7) % 17) as f64 / 5.0 - 1.6;
      let x2 = ((i * 11) % 19) as f64 / 7.0 - 9.0 / 7.0;
      let y = u8::from((((i * 13) % 37) as f64) < 18.0 + 4.0 * x1 - 3.0 * x2);
      writeln!(csv, "{i},{y},{x1},{x2}").unwrap();
    }
    fs::write(root.join("data.csv"), csv).unwrap();
    Self(root)
  }
  fn run(&self, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tabdat-explore-rs"))
      .current_dir(&self.0)
      .args(args)
      .output()
      .unwrap()
  }
  fn batch(&self, mode: &str, commands: &[&str]) -> Output {
    let mut args = vec![mode];
    for c in commands {
      args.extend(["-c", c]);
    }
    self.run(&args)
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn envelopes(output: &Output) -> Vec<Value> {
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8_lossy(&output.stdout)
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect()
}
fn close(v: &Value, expected: f64) {
  let actual = v.as_f64().unwrap();
  assert!((actual - expected).abs() < 1e-10, "{actual} != {expected}");
}

#[test]
fn six_model_example_runs_as_native_json_text_and_preserves_existing_export() {
  let f = Fixture::new();
  let mut source = String::from("source_row,mode,pcharter,ppier\n");
  for i in 1..=40 {
    let x = ((i * 7) % 17) as f64 / 5.0 - 1.6;
    let x2 = ((i * 11) % 19) as f64 / 7.0 - 9.0 / 7.0;
    let mode = if (((i * 13) % 37) as f64) < 18.0 + 4.0 * x - 3.0 * x2 {
      4
    } else {
      2
    };
    writeln!(source, "{i},{mode},{},1", x.exp()).unwrap();
  }
  source.push_str("41,1,1,1\n");
  fs::write(f.0.join("Nldata.csv"), &source).unwrap();
  fs::write(
    f.0.join("comparison.td"),
    include_str!("../examples/mma14p1binary/comparison.td"),
  )
  .unwrap();
  let rows = envelopes(&f.run(&["--json", "-f", "comparison.td"]));
  let fits: Vec<_> = rows
    .iter()
    .filter(|row| {
      matches!(
        row["result_type"].as_str(),
        Some("BinaryLogitResult" | "BinaryProbitResult" | "RegressionResult")
      )
    })
    .map(|row| &row["data"])
    .collect();
  assert_eq!(fits.len(), 6);
  for (i, family) in ["logit", "probit", "ols", "logit", "probit", "ols"]
    .iter()
    .enumerate()
  {
    assert_eq!(fits[i]["estimator"], *family);
    assert_eq!(fits[i]["observation_count"], 40);
    if i >= 3 {
      let current = fits[i]["coefficients"].as_array().unwrap();
      let previous = fits[i - 3]["coefficients"].as_array().unwrap();
      assert_eq!(current.len(), 2);
      assert_eq!(previous.len(), 2);
      for (current, previous) in current.iter().zip(previous) {
        assert_eq!(current["value"], previous["value"]);
      }
      assert_eq!(fits[i]["log_likelihood"], fits[i - 3]["log_likelihood"]);
    }
  }
  let export = f.0.join("fishing_comparison_predictions.csv");
  let csv = fs::read_to_string(&export).unwrap();
  assert_eq!(csv.lines().count(), 41);
  for (index, line) in csv.lines().skip(1).enumerate() {
    assert_eq!(
      line.split(',').next().unwrap().parse::<usize>().unwrap(),
      index + 1
    );
  }
  fs::remove_file(&export).unwrap();
  let text = f.run(&["--text", "-f", "comparison.td"]);
  assert!(text.status.success());
  let text = String::from_utf8(text.stdout).unwrap();
  for label in [
    "Binary logit maximum likelihood",
    "Binary probit maximum likelihood",
    "Regression:",
    "Gaussian working-model log likelihood",
  ] {
    assert_eq!(text.matches(label).count(), 2);
  }
  let original_export = fs::read(&export).unwrap();
  let collision = f.run(&["--json", "-f", "comparison.td"]);
  assert!(!collision.status.success());
  assert_eq!(fs::read(&export).unwrap(), original_export);
  assert_eq!(fs::read_to_string(f.0.join("Nldata.csv")).unwrap(), source);
  assert!(
    !String::from_utf8(collision.stdout)
      .unwrap()
      .contains("\"result_type\":\"ExportResult\"")
  );
}

fn check_wald(fit: &Value, statistic: f64, p_value: f64) {
  let wald = &fit["omnibus_wald"];
  assert_eq!(
    wald["null_hypothesis"],
    "all_non_intercept_coefficients_zero"
  );
  assert_eq!(wald["degrees_of_freedom"], 2);
  assert_eq!(wald["reference_distribution"], "asymptotic_chi_square");
  assert_eq!(wald["unavailable_reason"], Value::Null);
  close(&wald["statistic"], statistic);
  close(&wald["p_value"], p_value);
}

#[test]
fn rank_limited_cluster_wald_is_unavailable_without_losing_fit_or_workflow() {
  let f = Fixture::new();
  for family in ["logit", "probit"] {
    let fit = format!("{family} y x1 x2, cluster(group_id)");
    let commands = [
      "use data.csv",
      r#"sql """SELECT *, source_row%2 AS group_id FROM active""" into grouped"#,
      &fit,
      "estat margins",
      "predict p, pr",
    ];
    let rows = envelopes(&f.batch("--json", &commands));
    assert_eq!(rows.len(), 5);
    let wald = &rows[2]["data"]["omnibus_wald"];
    assert_eq!(wald["degrees_of_freedom"], 2);
    assert_eq!(wald["unavailable_reason"], "insufficient_cluster_rank");
    for field in ["statistic", "p_value", "reference_distribution"] {
      assert_eq!(wald[field], Value::Null);
    }
    assert_eq!(rows[4]["result_type"], "PredictionResult");
    let output = f.batch("--text", &commands);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Omnibus Wald unavailable: insufficient_cluster_rank"));
    assert!(text.contains("No reduced-rank test supplied"));
    assert!(!text.contains("Omnibus Wald chi2"));
  }
}

#[test]
fn clustered_binary_json_and_text_expose_ml_correction_and_normal_inference() {
  let f = Fixture::new();
  for (family, slope_se, ame_se) in [
    ("logit", 0.283539214648444, 0.0535030958247444),
    ("probit", 0.179030998772335, 0.0570919529285024),
  ] {
    let fit = format!("{family} y x1 x2, cluster(cluster_id)");
    let commands = [
      "use data.csv",
      r#"sql """SELECT *, (source_row*7)%9 AS cluster_id FROM active""" into grouped"#,
      &fit,
      "estat margins",
    ];
    let rows = envelopes(&f.batch("--json", &commands));
    assert_eq!(rows.len(), 4);
    let fit = &rows[2]["data"];
    assert_eq!(fit["covariance"], "cluster_sandwich_g_over_g_minus_1");
    assert_eq!(
      fit["cluster"],
      serde_json::json!({"variable":"cluster_id","group_count":9})
    );
    assert_eq!(fit["reference_distribution"], "asymptotic_standard_normal");
    assert_eq!(fit["likelihood_ratio_p_value"], Value::Null);
    assert_eq!(fit["likelihood_ratio_reference_distribution"], Value::Null);
    close(&fit["coefficients"][1]["standard_error"], slope_se);
    let (statistic, p) = if family == "logit" {
      (6.73106138056111, 0.034543679258001)
    } else {
      (6.98905005597341, 0.0303631666666249)
    };
    check_wald(fit, statistic, p);
    let ame = &rows[3]["data"];
    assert_eq!(ame["covariance"], "cluster_sandwich_g_over_g_minus_1");
    assert_eq!(ame["cluster"], fit["cluster"]);
    close(&ame["effects"][0]["standard_error"], ame_se);
    let text = f.batch("--text", &commands);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in [
      "G = 9",
      "G/(G-1) correction",
      "not G-1 Student t",
      "unreliable with few clusters",
      "Omnibus Wald chi2(2)",
      "all non-intercept coefficients = 0",
      "asymptotic chi-square (not F)",
    ] {
      assert!(text.contains(expected), "{text}");
    }
    assert!(!text.contains("N/(N-1) correction"));
    assert!(!text.contains("LR chi2"));
  }
}

#[test]
fn robust_binary_scripts_report_sandwich_and_not_ordinary_lr_inference() {
  let f = Fixture::new();
  for (family, slope_se, ame_se) in [
    ("logit", 0.352146491357748, 0.0644521764962715),
    ("probit", 0.219950093215389, 0.0684286804542189),
  ] {
    let script = format!(
      "use data.csv\n{family} y x1 x2, robust\nestat margins\npredict p, pr\nreplace x1 = x1 + 10\nestat margins\nexport {family}_robust.csv\n"
    );
    fs::write(f.0.join("robust.td"), script).unwrap();
    let rows = envelopes(&f.run(&["--json", "-f", "robust.td"]));
    assert_eq!(rows.len(), 7);
    assert!(f.0.join(format!("{family}_robust.csv")).exists());
    let fit = &rows[1]["data"];
    assert_eq!(fit["estimator"], family);
    assert_eq!(fit["covariance"], "robust_sandwich_n_over_n_minus_1");
    assert_eq!(fit["cluster"], Value::Null);
    assert_eq!(fit["reference_distribution"], "asymptotic_standard_normal");
    assert_eq!(fit["likelihood_ratio_reference_distribution"], Value::Null);
    assert_eq!(fit["likelihood_ratio_p_value"], Value::Null);
    assert!(fit["likelihood_ratio"].as_f64().unwrap() > 0.0);
    close(&fit["coefficients"][1]["standard_error"], slope_se);
    let (statistic, p) = if family == "logit" {
      (5.41850405863088, 0.066586592912871)
    } else {
      (5.82999770861549, 0.0542040931341475)
    };
    check_wald(fit, statistic, p);
    let ame = &rows[2]["data"];
    assert_eq!(ame["covariance"], "robust_sandwich_n_over_n_minus_1");
    close(&ame["effects"][0]["standard_error"], ame_se);
    assert_eq!(ame, &rows[5]["data"]);
    let fit_command = format!("{family} y x1 x2, robust");
    let text = f.batch("--text", &["use data.csv", &fit_command, "estat margins"]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("robust score sandwich, N/(N-1) correction"));
    assert!(text.contains("LR p-value unavailable under robust inference"));
    assert!(text.contains("Omnibus Wald chi2(2)"));
    assert!(!text.contains("LR chi2"));
    assert!(!text.contains("model-based covariance"));
  }
}

#[test]
fn script_json_exposes_explicit_logit_inference_predictions_and_retained_margins() {
  let f = Fixture::new();
  fs::write(f.0.join("analysis.td"),"use data.csv\nlogit y x1 x2\nstatUS\nestat margins\npredict p, pr\nreplace x1 = x1 + 10\nestat margins\nexport output.csv\n").unwrap();
  let rows = envelopes(&f.run(&["--json", "-f", "analysis.td"]));
  assert_eq!(
    rows
      .iter()
      .map(|r| r["result_type"].as_str().unwrap())
      .collect::<Vec<_>>(),
    [
      "LoadResult",
      "BinaryLogitResult",
      "StatusResult",
      "LogitMarginalEffectsResult",
      "PredictionResult",
      "ReplaceResult",
      "LogitMarginalEffectsResult",
      "ExportResult"
    ]
  );
  assert!(rows.iter().all(|r| r["schema_version"] == 1));
  let fit = &rows[1]["data"];
  assert_eq!(fit["covariance"], "model_based_fisher_information");
  assert_eq!(fit["omnibus_wald"], Value::Null);
  assert_eq!(fit["reference_distribution"], "asymptotic_standard_normal");
  assert_eq!(
    fit["likelihood_ratio_reference_distribution"],
    "asymptotic_chi_square"
  );
  assert_eq!(fit["convergence_coordinate_system"], "unit_column_norm");
  assert_eq!(fit["converged"], true);
  assert_eq!(fit["confidence_level"], 95.0);
  assert_eq!(fit["observation_count"], 40);
  assert_eq!(fit["event_count"], 22);
  assert_eq!(
    fit["sample"]["retained_indices"],
    serde_json::json!((0..40).collect::<Vec<_>>())
  );
  close(&fit["coefficients"][1]["value"], 0.6009973792306854);
  close(&fit["coefficients"][1]["p_value"], 0.11031090942408736);
  close(&fit["covariance_matrix"][1][2], 0.0386698118821906);
  close(&fit["log_likelihood"], -24.51495924658521);
  assert!(fit.get("fitted_weights").is_none());
  assert!(fit.get("fitted_probabilities").is_none());
  assert_eq!(rows[2]["data"]["estimation_family"], "logit");
  let ame = &rows[3]["data"];
  assert_eq!(
    ame["effect"],
    "average_continuous_predictor_column_derivative"
  );
  assert_eq!(
    ame["uncertainty"],
    "conditional_on_observed_design_delta_method"
  );
  assert_eq!(ame["sample"], "retained_estimation_design");
  close(&ame["effects"][0]["value"], 0.12738548021377377);
  close(&ame["effects"][0]["standard_error"], 0.06969557366837566);
  assert_eq!(rows[3], rows[6]);
  let csv = fs::read_to_string(f.0.join("output.csv")).unwrap();
  assert_eq!(csv.lines().count(), 41);
  assert!(csv.lines().next().unwrap().ends_with(",p"));
}

#[test]
fn readable_and_piped_sessions_distinguish_z_inference_from_linear_t_and_discrete_changes() {
  let f = Fixture::new();
  let output = f.batch(
    "--text",
    &[
      "use data.csv",
      "logit y x1",
      "estat margins",
      "predict p, pr",
    ],
  );
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let text = String::from_utf8(output.stdout).unwrap();
  for expected in [
    "Binary logit maximum likelihood",
    "inverse Fisher",
    "asymptotic standard-normal",
    "continuous average partial effects",
    "not discrete changes",
    "conditional on observed estimation X",
    "CI lower (95%)",
    "Predicted",
  ] {
    assert!(text.contains(expected), "missing {expected}: {text}");
  }
  assert!(!text.contains("residual df"));
  let mut child = Command::new(env!("CARGO_BIN_EXE_tabdat-explore-rs"))
    .current_dir(&f.0)
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .spawn()
    .unwrap();
  child
    .stdin
    .take()
    .unwrap()
    .write_all(b"use data.csv\nlogit y x1\nestat margins\npredict p, pr\nexit\n")
    .unwrap();
  let output = child.wait_with_output().unwrap();
  assert!(output.status.success());
  let text = String::from_utf8(output.stdout).unwrap();
  assert!(text.contains("Binary logit maximum likelihood"));
  assert!(text.contains("continuous average partial effects"));
  assert!(text.contains("Predicted"));
}

#[test]
fn unsupported_covariance_and_separation_stop_scripts_before_file_side_effects() {
  let f = Fixture::new();
  for (name, fit) in [
    ("robust_invalid", "logit missing x1, robust"),
    ("cluster", "logit y x1, cluster(missing)"),
    (
      "one_group",
      "sql \"\"\"SELECT *, 1 AS cluster_id FROM active\"\"\" into one_group\nlogit y x1, cluster(cluster_id)",
    ),
    (
      "separated",
      "sql \"\"\"SELECT source_row,x1,CASE WHEN x1 > 0 THEN 1 ELSE 0 END AS y FROM active\"\"\" into separated\nlogit y x1",
    ),
  ] {
    fs::write(
      f.0.join("failure.td"),
      format!("use data.csv\n{fit}\nexport {name}.csv\n"),
    )
    .unwrap();
    let output = f.run(&["--json", "-f", "failure.td"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!f.0.join(format!("{name}.csv")).exists());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
      text
        .lines()
        .all(|l| serde_json::from_str::<Value>(l).unwrap()["result_type"] != "BinaryLogitResult")
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("logit"));
  }
}

#[test]
fn batch_json_noconstant_and_missing_model_errors_are_not_preflight_rejections() {
  let f = Fixture::new();
  let rows = envelopes(&f.batch(
    "--json",
    &["use data.csv", "logit y x1, noconstant", "estat margins"],
  ));
  assert_eq!(rows[1]["data"]["include_intercept"], false);
  close(
    &rows[1]["data"]["coefficients"][0]["value"],
    0.728903097698189,
  );
  close(&rows[1]["data"]["null_log_likelihood"], -27.725887222397784);
  close(&rows[2]["data"]["effects"][0]["value"], 0.1627034993552953);
  let failure = f.batch("--json", &["use data.csv", "estat margins"]);
  assert_eq!(failure.status.code(), Some(1));
  assert!(
    String::from_utf8_lossy(&failure.stderr).contains("estat margins requires a prior logit fit")
  );
  assert!(!String::from_utf8_lossy(&failure.stderr).contains("JsonResultUnsupported"));
}

#[test]
fn sparse_binary_groups_recover_their_empirical_rates_and_keep_the_fit() {
  let f = Fixture::new();
  let mut csv = String::from("grp,event\n");
  let groups = [(5999, 6), (5999, 113), (2, 1)];
  for (g, (n, m)) in groups.into_iter().enumerate() {
    for i in 0..n {
      writeln!(csv, "{g},{}", u8::from(i < m)).unwrap();
    }
  }
  fs::write(f.0.join("sparse.csv"), csv).unwrap();
  let output = f.batch(
    "--json",
    &[
      "use sparse.csv",
      "logit event i.grp",
      "estimates store grouped",
      "predict fitted, pr",
      "estimates table grouped",
      "export probabilities.csv",
    ],
  );
  let rows = envelopes(&output);
  let fit = &rows[1]["data"];
  assert_eq!(rows[1]["result_type"], "BinaryLogitResult");
  assert_eq!(fit["observation_count"], 12000);
  assert_eq!(fit["event_count"], 120);
  assert!(fit["max_abs_scaled_newton_step"].as_f64().unwrap() <= 1e-10);
  assert!(fit["max_abs_scaled_score"].as_f64().unwrap() <= 1e-10);
  let saved = &rows[4]["data"]["models"][0];
  assert_eq!(saved["sample"], fit["sample"]);
  assert_eq!(saved["covariance_matrix"], fit["covariance_matrix"]);
  let intercept = (6_f64 / 5993.).ln();
  close(&fit["coefficients"][0]["value"], intercept);
  close(
    &fit["coefficients"][1]["value"],
    (113_f64 / 5886.).ln() - intercept,
  );
  close(&fit["coefficients"][2]["value"], -intercept);
  let data = fs::read_to_string(f.0.join("probabilities.csv")).unwrap();
  let mut lines = data.lines();
  assert_eq!(lines.next(), Some("grp,event,fitted"));
  for (g, (n, m)) in groups.into_iter().enumerate() {
    for i in 0..n {
      let values: Vec<_> = lines.next().unwrap().split(',').collect();
      assert_eq!(values[0], g.to_string());
      assert_eq!(values[1], u8::from(i < m).to_string());
      let p = values[2].parse::<f64>().unwrap();
      assert!((p - f64::from(m) / f64::from(n)).abs() < 1e-12);
    }
  }
  assert_eq!(lines.next(), None);
}
