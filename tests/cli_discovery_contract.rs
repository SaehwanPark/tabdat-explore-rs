#![forbid(unsafe_code)]

use std::process::Command;

fn tabdat_bin() -> Command {
  Command::new(env!("CARGO_BIN_EXE_tabdat-explore-rs"))
}

#[test]
fn normal_poisson_bootstrap_is_discoverable() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "bootstrap"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert!(
    envelope["data"]["syntax"]
      .as_str()
      .unwrap()
      .contains("seed(integer)")
  );
  assert!(
    envelope["data"]["options"]
      .as_array()
      .unwrap()
      .iter()
      .any(|v| v["name"] == "model")
  );
  let help = tabdat_bin()
    .args(["--json", "--help-topic", "bootstrap"])
    .output()
    .unwrap();
  assert!(help.status.success());
  let topic: serde_json::Value = serde_json::from_slice(&help.stdout).unwrap();
  let text = topic["data"]["text"].as_str().unwrap();
  for required in [
    "normal_poisson_re",
    "176/208",
    "original_joint_estimate_raw_to_copy_rms",
  ] {
    assert!(text.contains(required), "missing {required}");
  }
}

#[test]
fn cli_json_lists_commands() {
  let output = tabdat_bin()
    .args(["--json", "--list-commands"])
    .output()
    .expect("binary should execute");
  assert!(output.status.success());
  assert!(output.stderr.is_empty());

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["result_type"], "CommandCatalogResult");

  let commands = envelope["data"]["commands"]
    .as_array()
    .expect("commands array");
  assert_eq!(commands.len(), 123);
  for name in [
    "condition",
    "corr",
    "correlate",
    "eivlogit",
    "hettest",
    "sktest",
  ] {
    let entry = commands.iter().find(|c| c["name"] == name).unwrap();
    assert_eq!(entry["help_topic"], name);
  }
  let balance = commands.iter().find(|c| c["name"] == "psbalance").unwrap();
  assert_eq!(balance["help_topic"], "psbalance");
  let matching = commands.iter().find(|c| c["name"] == "psmatch").unwrap();
  assert_eq!(matching["help_topic"], "psmatch");
  let maxscore = commands.iter().find(|c| c["name"] == "maxscore").unwrap();
  assert_eq!(maxscore["help_topic"], "maxscore");
  let mi = commands.iter().find(|c| c["name"] == "mi").unwrap();
  assert_eq!(mi["help_topic"], "mi");
  let xtgee = commands.iter().find(|c| c["name"] == "xtgee").unwrap();
  assert_eq!(xtgee["help_topic"], "xtgee");
  let xtpoisson = commands.iter().find(|c| c["name"] == "xtpoisson").unwrap();
  assert_eq!(xtpoisson["help_topic"], "xtpoisson");
  let stcox = commands.iter().find(|c| c["name"] == "stcox").unwrap();
  assert_eq!(stcox["help_topic"], "stcox");
  let stcif = commands.iter().find(|c| c["name"] == "stcif").unwrap();
  assert_eq!(stcif["help_topic"], "stcif");
  let truncreg = commands.iter().find(|c| c["name"] == "truncreg").unwrap();
  assert_eq!(truncreg["help_topic"], "truncreg");
  let nlogit = commands.iter().find(|c| c["name"] == "nlogit").unwrap();
  assert_eq!(nlogit["help_topic"], "nlogit");
  let ologit = commands.iter().find(|c| c["name"] == "ologit").unwrap();
  assert_eq!(ologit["help_topic"], "ologit");
  let clogit = commands.iter().find(|c| c["name"] == "clogit").unwrap();
  assert_eq!(clogit["help_topic"], "clogit");
  let mlogit = commands.iter().find(|c| c["name"] == "mlogit").unwrap();
  assert_eq!(mlogit["help_topic"], "mlogit");
  let estimates = commands.iter().find(|c| c["name"] == "estimates").unwrap();
  assert_eq!(estimates["help_topic"], "estimates");

  // Check alphabetical order
  let names: Vec<&str> = commands
    .iter()
    .map(|c| c["name"].as_str().unwrap())
    .collect();
  for window in names.windows(2) {
    assert!(window[0] < window[1]);
  }

  // Check specific entries
  assert!(names.contains(&"summarize"));
  assert!(names.contains(&"lincom"));
  assert!(names.contains(&"line"));
  assert!(names.contains(&"clad"));
  assert!(names.contains(&"qregplot"));
  assert!(names.contains(&"sqreg"));
  assert!(names.contains(&"test"));
  assert!(names.contains(&"ttest"));

  let summarize_entry = commands.iter().find(|c| c["name"] == "summarize").unwrap();
  assert_eq!(summarize_entry["help_topic"], "summarize");

  let lincom_entry = commands.iter().find(|c| c["name"] == "lincom").unwrap();
  assert_eq!(lincom_entry["help_topic"], "lincom");
  let test_entry = commands
    .iter()
    .find(|entry| entry["name"] == "test")
    .unwrap();
  assert_eq!(test_entry["help_topic"], "test");
  let ttest_entry = commands
    .iter()
    .find(|entry| entry["name"] == "ttest")
    .unwrap();
  assert_eq!(ttest_entry["help_topic"], "ttest");
}

#[test]
fn cli_list_commands_requires_json() {
  let output = tabdat_bin()
    .arg("--list-commands")
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("tabdat: error: --list-commands requires --json"));
}

#[test]
fn cli_json_lists_command_effects() {
  let output = tabdat_bin()
    .args(["--json", "--list-command-effects"])
    .output()
    .expect("binary should execute");
  assert!(output.status.success());
  assert!(output.stderr.is_empty());

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["result_type"], "CommandEffectCatalogResult");

  let commands = envelope["data"]["commands"]
    .as_array()
    .expect("commands array");
  assert_eq!(commands.len(), 123);
  for name in [
    "condition",
    "corr",
    "correlate",
    "hettest",
    "sktest",
    "sqreg",
  ] {
    let entry = commands.iter().find(|c| c["name"] == name).unwrap();
    assert_eq!(entry["effects"], serde_json::json!(["read"]));
  }
  let balance = commands.iter().find(|c| c["name"] == "psbalance").unwrap();
  assert_eq!(balance["effects"], serde_json::json!(["read"]));
  let matching = commands.iter().find(|c| c["name"] == "psmatch").unwrap();
  assert_eq!(matching["effects"], serde_json::json!(["read"]));
  let maxscore = commands.iter().find(|c| c["name"] == "maxscore").unwrap();
  assert_eq!(maxscore["effects"], serde_json::json!(["read"]));
  let mi = commands.iter().find(|c| c["name"] == "mi").unwrap();
  assert_eq!(mi["effects"], serde_json::json!(["read", "write"]));
  let names: Vec<&str> = commands
    .iter()
    .map(|entry| entry["name"].as_str().unwrap())
    .collect();
  for window in names.windows(2) {
    assert!(window[0] < window[1]);
  }
  let xtgee = commands.iter().find(|c| c["name"] == "xtgee").unwrap();
  assert_eq!(xtgee["effects"], serde_json::json!(["read"]));
  let xtpoisson = commands.iter().find(|c| c["name"] == "xtpoisson").unwrap();
  assert_eq!(xtpoisson["effects"], serde_json::json!(["read"]));
  let stcox = commands.iter().find(|c| c["name"] == "stcox").unwrap();
  assert_eq!(stcox["effects"], serde_json::json!(["read"]));
  let stcif = commands.iter().find(|c| c["name"] == "stcif").unwrap();
  assert_eq!(stcif["effects"], serde_json::json!(["read"]));
  let truncreg = commands.iter().find(|c| c["name"] == "truncreg").unwrap();
  assert_eq!(truncreg["effects"], serde_json::json!(["read"]));
  let nlogit = commands.iter().find(|c| c["name"] == "nlogit").unwrap();
  assert_eq!(nlogit["effects"], serde_json::json!(["read"]));
  let ologit = commands.iter().find(|c| c["name"] == "ologit").unwrap();
  assert_eq!(ologit["effects"], serde_json::json!(["read"]));
  let clogit = commands.iter().find(|c| c["name"] == "clogit").unwrap();
  assert_eq!(clogit["effects"], serde_json::json!(["read"]));
  let mlogit = commands.iter().find(|c| c["name"] == "mlogit").unwrap();
  assert_eq!(mlogit["effects"], serde_json::json!(["read"]));
  let estimates = commands.iter().find(|c| c["name"] == "estimates").unwrap();
  assert_eq!(
    estimates["effects"],
    serde_json::json!(["read", "write", "control"])
  );
  let estat = commands.iter().find(|c| c["name"] == "estat").unwrap();
  assert_eq!(
    estat["effects"],
    serde_json::json!(["read", "write", "plot"])
  );
  let line = commands.iter().find(|c| c["name"] == "line").unwrap();
  assert_eq!(line["effects"], serde_json::json!(["read", "plot"]));
  let qregplot = commands.iter().find(|c| c["name"] == "qregplot").unwrap();
  assert_eq!(qregplot["effects"], serde_json::json!(["read", "plot"]));

  let summarize_entry = commands.iter().find(|c| c["name"] == "summarize").unwrap();
  assert_eq!(summarize_entry["effects"], serde_json::json!(["read"]));

  let generate_entry = commands.iter().find(|c| c["name"] == "generate").unwrap();
  assert_eq!(
    generate_entry["effects"],
    serde_json::json!(["read", "write"])
  );

  let histogram_entry = commands.iter().find(|c| c["name"] == "histogram").unwrap();
  assert_eq!(
    histogram_entry["effects"],
    serde_json::json!(["read", "plot"])
  );

  let run_entry = commands.iter().find(|c| c["name"] == "run").unwrap();
  assert_eq!(
    run_entry["effects"],
    serde_json::json!(["read", "write", "control", "plot"])
  );
}

#[test]
fn cli_list_command_effects_requires_json() {
  let output = tabdat_bin()
    .arg("--list-command-effects")
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("tabdat: error: --list-command-effects requires --json"));
}

#[test]
fn cli_json_describe_command_success() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "summarize"])
    .output()
    .expect("binary should execute");
  assert!(output.status.success());
  assert!(output.stderr.is_empty());

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["result_type"], "CommandSchemaResult");

  let data = &envelope["data"];
  assert_eq!(data["name"], "summarize");
  assert_eq!(data["syntax"], "summarize [varlist] [if expr] [, detail]");
  assert_eq!(data["help_topic"], "summarize");
  assert_eq!(
    data["arguments"],
    serde_json::json!([{"name": "variables", "required": false}])
  );
  assert_eq!(
    data["options"],
    serde_json::json!([{"name": "detail", "required": false}])
  );
}

#[test]
fn qregplot_cli_schema_and_help_match_the_installed_contract() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "qregplot"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let schema = &envelope["data"];
  assert_eq!(envelope["result_type"], "CommandSchemaResult");
  assert_eq!(schema["name"], "qregplot");
  assert_eq!(schema["help_topic"], "qregplot");
  assert_eq!(
    schema["syntax"],
    "qregplot y xvars, coefficient(x) quantiles(values) seed(integer) [reps(200) noconstant cluster(unit) simultaneous] saving(\"file.svg\") noopen [title(\"text\")]"
  );
  assert_eq!(
    schema["options"],
    serde_json::json!([
      {"name":"coefficient","required":true},
      {"name":"quantiles","required":true},
      {"name":"seed","required":true},
      {"name":"reps","required":false},
      {"name":"noconstant","required":false},
      {"name":"cluster","required":false},
      {"name":"simultaneous","required":false},
      {"name":"saving","required":true},
      {"name":"noopen","required":true},
      {"name":"title","required":false}
    ])
  );
  let help = tabdat_bin()
    .args(["--json", "--help-topic", "qregplot"])
    .output()
    .unwrap();
  assert!(help.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&help.stdout).unwrap();
  let text = envelope["data"]["text"].as_str().unwrap();
  assert!(text.contains("pointwise 95% normal"));
  assert!(text.contains("100,000,000"));
}

#[test]
fn core_conditional_discovery_matches_descriptors_and_links_bounded_help() {
  for (name, syntax, arguments, options) in [
    ("count", "count [if expr]", serde_json::json!([]), vec![]),
    (
      "xtgee",
      "xtgee y xvars, family(gaussian) link(identity) corr(independent|exchangeable) id(group) | corr(ar1|unstructured) id(group) time(timevar) [moments(pooledpivot) for unstructured] [sandwich(adjusted) for Gaussian identity] | family(gaussian) link(log) corr(independent) id(group) | family(poisson) link(log) corr(exchangeable) id(group) [covariance(working|sandwich) for any GEE]",
      serde_json::json!([{"name":"outcome","required":true},{"name":"predictors","required":true}]),
      vec![
        "family",
        "link",
        "corr",
        "id",
        "time",
        "moments",
        "sandwich",
        "covariance",
      ],
    ),
    (
      "xtpoisson",
      "xtpoisson y xvars, fe|re id(group) [distribution(gamma|normal) for re]",
      serde_json::json!([{"name":"outcome","required":true},{"name":"predictors","required":true}]),
      vec!["fe", "re", "id", "distribution"],
    ),
    (
      "xtlogit",
      "xtlogit y xvars, fe [robust]",
      serde_json::json!([{"name":"depvar","required":true},{"name":"indepvars","required":true}]),
      vec!["fe", "robust"],
    ),
    (
      "xtreg",
      "xtreg y xvars, fe|re|mle|ht|be [id(unit) time(year)] [robust | cluster(unit) | correlated(varlist)]",
      serde_json::json!([{"name":"depvar","required":true},{"name":"indepvars","required":true}]),
      vec![
        "id",
        "time",
        "fe",
        "re",
        "mle",
        "ht",
        "be",
        "correlated",
        "robust",
        "cluster",
      ],
    ),
    (
      "summarize",
      "summarize [varlist] [if expr] [, detail]",
      serde_json::json!([{"name": "variables", "required": false}]),
      vec!["detail"],
    ),
    (
      "regress",
      "regress y xvars [if expr] [, robust cluster(var) noconstant wls(var) gls(var)]; xvars may include i.var or ib(level).var",
      serde_json::json!([
        {"name": "depvar", "required": true}, {"name": "indepvars", "required": true}
      ]),
      vec!["robust", "cluster", "noconstant", "wls", "gls"],
    ),
    (
      "tabulate",
      "tabulate rowvar [colvar] [if expr] [, row col missing nolabel] | tabulate [if expr], rows(rowvar) [columns(colvar)] [row col missing nolabel]",
      serde_json::json!([{"name": "variable", "required": true}]),
      vec![
        "missing", "values", "stat", "row", "col", "nolabel", "rows", "columns",
      ],
    ),
  ] {
    let output = tabdat_bin()
      .args(["--json", "--describe-command", &name.to_ascii_uppercase()])
      .output()
      .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["schema_version"], 1);
    assert_eq!(envelope["result_type"], "CommandSchemaResult");
    let data = &envelope["data"];
    assert_eq!(data["name"], name);
    assert_eq!(data["help_topic"], name);
    assert_eq!(data["syntax"], syntax);
    assert_eq!(data["arguments"], arguments);
    let expected: Vec<_> = options
      .into_iter()
      .map(
        |option| serde_json::json!({"name": option, "required": (name=="xtgee" && !matches!(option, "time" | "moments" | "sandwich" | "covariance")) || (name=="xtpoisson" && option=="id") || (name=="xtlogit" && option=="fe")}),
      )
      .collect();
    assert_eq!(data["options"], serde_json::json!(expected));
    let help = tabdat_bin()
      .args(["--json", "--help-topic", name])
      .output()
      .unwrap();
    assert!(help.status.success());
    let topic: serde_json::Value = serde_json::from_slice(&help.stdout).unwrap();
    let text = topic["data"]["text"].as_str().unwrap();
    assert!(text.contains("bounded"), "{name}");
    if name == "xtpoisson" {
      for phrase in [
        "distribution(normal)",
        "Default `re` is still gamma",
        "lnsigma2",
        "variance=1, NOT variance=0",
        "exp(X beta+variance/2)",
        "not an error",
        "No ridge",
      ] {
        assert!(text.contains(phrase), "{phrase}");
      }
    }
    if name == "tabulate" {
      assert!(text.contains("values()`/`stat()` aggregation"));
      assert!(text.contains("parser-only/unsupported"));
    }
  }
}

#[test]
fn conditional_discovery_examples_preview_without_data_and_reject_malformed_syntax() {
  for (name, source) in [
    ("xtlogit", "xtlogit y x w, fe robust"),
    ("xtpoisson", "xtpoisson y x, re distribution(normal) id(i)"),
    ("xtpoisson", "xtpoisson y x, re distribution(gamma) id(i)"),
    ("count", "count if eligible == 1"),
    ("summarize", "summarize x if eligible == 1"),
    ("regress", "regress y x if eligible == 1, robust"),
    (
      "xtgee",
      "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(i)",
    ),
    (
      "xtgee",
      "xtgee y x, family(gaussian) link(log) corr(independent) id(i)",
    ),
    (
      "tabulate",
      "tabulate x y if eligible == 1, row col missing nolabel",
    ),
    (
      "tabulate",
      "tabulate if eligible == 1, rows(x) columns(y) row col",
    ),
  ] {
    let output = tabdat_bin()
      .args(["--json", "--explain", "-c", source])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{source}: {}",
      String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["result_type"], "CommandExplainResult");
    assert_eq!(envelope["data"]["command_name"], name);
    assert_eq!(envelope["data"]["execution"], "not_run");
  }
  for source in [
    "count if",
    "summarize x if",
    "regress y x if",
    "regress y",
    "regress y if eligible == 1",
    "xtlogit y x, robust",
    "xtlogit y x, fe cluster(i)",
    "xtpoisson y x, fe distribution(normal) id(i)",
    "xtpoisson y x, re distribution(lognormal) id(i)",
    "xtgee y x, family(gaussian) link(identity) corr(exchangeable)",
    "tabulate x if",
  ] {
    let output = tabdat_bin()
      .args(["--json", "--explain", "-c", source])
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(1), "{source}");
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["error"]["type"], "ParseError");
  }
}

#[test]
fn cli_json_describe_command_unknown() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "does-not-exist"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(1));

  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("Error: unknown command name: does-not-exist"));

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["error"]["type"], "TabDatError");
  assert_eq!(
    envelope["error"]["message"],
    "unknown command name: does-not-exist"
  );
}

#[test]
fn cli_describe_command_requires_json() {
  let output = tabdat_bin()
    .args(["--describe-command", "summarize"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("tabdat: error: --describe-command requires --json"));
}

#[test]
fn cli_json_post_estimation_help_topics_and_discovery_links_are_available() {
  for (topic, phrase) in [
    ("lincom", "Student-t"),
    ("test", "Wald F"),
    ("ttest", "Student-t"),
    ("predict", "Installed syntax:"),
    ("estat", "estat iia, exclude(integer)"),
    ("mlogit", "Hausman–McFadden"),
  ] {
    let output = tabdat_bin()
      .args(["--json", "--help-topic", &topic.to_ascii_uppercase()])
      .output()
      .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["result_type"], "HelpTopicResult");
    assert_eq!(envelope["data"]["help_topic"], topic);
    assert!(envelope["data"]["text"].as_str().unwrap().contains(phrase));
    let output = tabdat_bin()
      .args(["--json", "--describe-command", topic])
      .output()
      .unwrap();
    assert!(output.status.success());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["data"]["help_topic"], topic);
  }
}

#[test]
fn mixed_panel_reporting_discovery_requires_explicit_gee_covariance_and_honest_inference() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "estimates"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert!(
    envelope["data"]["syntax"]
      .as_str()
      .unwrap()
      .contains("covariance(working|sandwich)")
  );
  assert_eq!(
    envelope["data"]["options"],
    serde_json::json!([{"name":"covariance","required":false},{"name":"criteria","required":false},{"name":"into","required":false}])
  );
  for (topic, phrases) in [
    (
      "estimates",
      vec![
        "covariance(working)",
        "covariance(sandwich)",
        "criteria",
        "into(TABLE)",
        "athrho",
        "Student t(N-G-p)",
        "uncorrected unit sandwich",
        "actual marginal Gaussian",
        "Gaussian log-link GEE uses working scale RSS/N",
        "Poisson GEE uses fixed working scale 1",
        "panel_poisson",
      ],
    ),
    (
      "xtpoisson",
      vec!["estimates store NAME", "lnsigma2", "lnalpha"],
    ),
    (
      "xtgee",
      vec![
        "family(gaussian) link(log) corr(independent)",
        "predict mu, mean",
        "explicit covariance choice",
        "Plain store is rejected",
        "sandwich uses G/(G−1)",
      ],
    ),
    (
      "xtreg",
      vec![
        "Model-based FE supports",
        "unit-cluster RE reports retain",
        "separate normalized common intercept with no cluster SE",
        "HC1 on means with G/(G-p-1)",
      ],
    ),
  ] {
    let output = tabdat_bin()
      .args(["--json", "--help-topic", topic])
      .output()
      .unwrap();
    assert!(output.status.success());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let text = envelope["data"]["text"]
      .as_str()
      .unwrap()
      .split_whitespace()
      .collect::<Vec<_>>()
      .join(" ");
    for phrase in phrases {
      assert!(text.contains(phrase), "{topic}: missing {phrase}");
    }
  }
}

#[test]
fn panel_hausman_help_distinguishes_joint_equal_group_and_legacy_scalar_limits() {
  for (topic, phrases) in [
    (
      "estat",
      vec![
        "JointPanelHausmanResult",
        "ClassicalPanelHausmanResult",
        "separate native",
        "128 machine epsilons",
        "default Swamy–Arora",
        "does not establish exogeneity",
      ],
    ),
    (
      "xtreg",
      vec![
        "joint `estat hausman`",
        "N<=40000",
        "multivariate/unbalanced comparisons remain unsupported",
      ],
    ),
  ] {
    let output = tabdat_bin()
      .args(["--json", "--help-topic", topic])
      .output()
      .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["result_type"], "HelpTopicResult");
    let text = envelope["data"]["text"].as_str().unwrap();
    for phrase in phrases {
      assert!(text.contains(phrase), "{topic}: missing {phrase}");
    }
  }
}

#[test]
fn ttest_discovery_describes_the_installed_comparisons_and_variance_flags() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "TTEST"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(envelope["data"]["help_topic"], "ttest");
  assert_eq!(
    envelope["data"]["syntax"],
    "ttest x == value | ttest x == y | ttest x, by(group) [welch | unequal]"
  );
  assert_eq!(
    envelope["data"]["options"],
    serde_json::json!([
      {"name": "by", "required": false},
      {"name": "welch", "required": false},
      {"name": "unequal", "required": false},
    ])
  );
}

#[test]
fn ivregress_discovery_describes_executable_2sls_and_linear_gmm_limits() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "IVREGRESS"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(envelope["data"]["help_topic"], "ivregress");
  assert_eq!(
    envelope["data"]["syntax"],
    "ivregress 2sls y [exog...], endog(endog_vars) iv(excluded_instruments) [robust|cluster(var)|noconstant] | ivregress gmm y [exog...], endog(endog_vars) iv(excluded_instruments) robust|cluster(var) [noconstant]"
  );
  assert_eq!(
    envelope["data"]["options"],
    serde_json::json!([
      {"name": "endog", "required": true},
      {"name": "iv", "required": true},
      {"name": "robust", "required": false},
      {"name": "cluster", "required": false},
      {"name": "noconstant", "required": false}
    ])
  );

  let output = tabdat_bin()
    .args(["--json", "--help-topic", "ivregress"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let help: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let text = help["data"]["text"].as_str().unwrap();
  assert!(text.contains("not weak-instrument-robust inference"));
  assert!(text.contains("independent rows or `cluster(id)`"));
  assert!(text.contains("estat gmmcompare"));
  assert!(
    text
      .split_whitespace()
      .collect::<Vec<_>>()
      .join(" ")
      .contains("Tests, contrasts and predictions use the fixed weight")
  );
  assert!(text.contains("minimized Hansen J"));
  assert!(text.contains("L−K asymptotic chi-square df"));
  assert!(text.contains("`xb interval`"));
  assert!(text.contains("one through twenty-five excluded instruments"));
  assert!(text.contains("twenty-six or more excluded instruments are unsupported"));

  let output = tabdat_bin()
    .args(["--json", "--help-topic", "estat"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let help: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let text = help["data"]["text"].as_str().unwrap();
  assert!(text.contains("estat gmmcompare, into(paired)"));
  assert!(
    text
      .split_whitespace()
      .collect::<Vec<_>>()
      .join(" ")
      .contains("Only the pilot-weight objective is minimized")
  );
  assert!(text.contains("With two through twenty-five excluded instruments"));
  assert!(text.contains("More than twenty-five excluded instruments"));
}

#[test]
fn poisson_discovery_distinguishes_row_cluster_and_panel_family_support() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "poisson"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(
    envelope["data"]["syntax"],
    "poisson y [x1 x2] [, offset(var) exposure(var) robust cluster(var) noconstant]"
  );
  assert!(
    envelope["data"]["options"]
      .as_array()
      .unwrap()
      .iter()
      .any(|option| option["name"] == "offset" && option["required"] == false)
  );
  assert!(
    envelope["data"]["options"]
      .as_array()
      .unwrap()
      .iter()
      .any(|option| option["name"] == "exposure" && option["required"] == false)
  );
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "poisson"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let text = envelope["data"]["text"].as_str().unwrap();
  for phrase in [
    "N/(N-1)",
    "not Student t",
    "clustered/panel inference",
    "predict mean_visits, n",
    "G/(G-1)",
    "independence ACROSS groups",
    "One-way NB2 clustering is separately installed",
    "offset(var)",
    "exposure(var)",
    "BOTH xb and n include it (xb=X beta+offset or",
    "Retained margins hold original",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
}

#[test]
fn truncreg_discovery_links_only_fixed_lower_supported_options_and_family_mean() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "truncreg"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(
    envelope["data"]["syntax"],
    "truncreg y x1 x2, ll(number) [noconstant]"
  );
  assert_eq!(envelope["data"]["help_topic"], "truncreg");
  assert_eq!(
    envelope["data"]["options"],
    serde_json::json!([{"name":"ll","required":true},{"name":"noconstant","required":false}])
  );
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "truncreg"])
    .output()
    .unwrap();
  assert!(output.status.success());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let text = envelope["data"]["text"].as_str().unwrap();
  for contract in [
    "truncation, not censoring",
    "CLI requires at least one numeric predictor",
    "not accepted CLI syntax",
    "not probability1",
    "Full joint beta/lnsigma delta",
    "no sigma=0 Wald test",
  ] {
    assert!(text.contains(contract), "missing {contract}");
  }
  let output = tabdat_bin()
    .args(["--json", "--explain", "-c", "truncreg y x, ll(0)"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  assert!(
    String::from_utf8(output.stdout)
      .unwrap()
      .contains("truncreg")
  );
}

#[test]
fn tobit_discovery_requires_predictors_and_separates_kernel_only_intercept_support() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "tobit"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(
    envelope["data"]["arguments"],
    serde_json::json!([
      {"name":"depvar","required":true},{"name":"indepvars","required":true}
    ])
  );
  assert_eq!(
    envelope["data"]["syntax"],
    "tobit y x1 x2, ll(number) [noconstant]"
  );
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "tobit"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let text = envelope["data"]["text"].as_str().unwrap();
  assert!(text.contains("CLI requires at least one predictor"));
  assert!(text.contains("not accepted CLI syntax"));
}

#[test]
fn nls_discovery_advertises_explicit_roles_covariance_and_bounded_mean_prediction() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "NL"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(v["schema_version"], 1);
  assert_eq!(v["data"]["help_topic"], "nl");
  assert_eq!(
    v["data"]["syntax"],
    "nl y = expression, params(names) start(values) [gaussian robust noconstant]"
  );
  assert_eq!(
    v["data"]["options"],
    serde_json::json!([
      {"name":"params","required":true}, {"name":"start","required":true},
      {"name":"gaussian","required":false},
      {"name":"robust","required":false}, {"name":"noconstant","required":false}
    ])
  );
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "nl"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let text = v["data"]["text"].as_str().unwrap();
  for expected in [
    "explicit mean formula",
    "No automatic intercept",
    "Student-t(N-P)",
    "gaussian robust",
    "N/(N-1)",
    "correctly specified conditional mean",
    "Gauss–Newton",
    "not a latent linear index",
    "Failed fits do not mutate",
    "10000",
    "feasible generalized NLS",
  ] {
    assert!(text.contains(expected), "missing {expected}");
  }
}

#[test]
fn predict_discovery_names_model_specific_kinds_and_keeps_family_limits_explicit() {
  let output = tabdat_bin()
    .args(["--json", "--describe-command", "PREDICT"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["data"]["help_topic"], "predict");
  assert_eq!(
    envelope["data"]["syntax"],
    "predict newvar [, xb | stdp | xb se | xb interval | xb [interval] equation(outcome) | stdp equation(outcome) | residuals equation(outcome) | xbu | u | e | theta | residuals | pr | pr se | pr interval | pr outcome(code) [se | interval] | xb outcome(code) [se | interval] | stdp outcome(code) | prcond | prcond se | prcond interval | firststage | mean | median | mills | ycond | yexpected | expcond | expall | sigma | hazard | hazjump | martingale | cumhaz [se | interval] | survival [se | interval] | kpsurvival [se | interval] | n | positive | n interval | mu [se | interval] | pmf(k) | pmf(k) se | pmf(k) interval | cdf(k) | cdf(k) se | cdf(k) interval | posterior_predictive [std] [interval level(95)] [equation(outcome)] | posterior_predictive saving(path) [equation(outcome)]]"
  );
  assert_eq!(
    envelope["data"]["options"],
    serde_json::json!([
      {"name": "xb", "required": false},
      {"name": "stdp", "required": false},
      {"name": "equation", "required": false},
      {"name": "xbu", "required": false},
      {"name": "u", "required": false},
      {"name": "e", "required": false},
      {"name": "theta", "required": false},
      {"name": "residuals", "required": false},
      {"name": "pr", "required": false},
      {"name": "outcome", "required": false},
      {"name": "mu", "required": false},
      {"name": "prcond", "required": false},
      {"name": "firststage", "required": false},
      {"name": "mean", "required": false},
      {"name": "median", "required": false},
      {"name": "mills", "required": false},
      {"name": "ycond", "required": false},
      {"name": "yexpected", "required": false},
      {"name": "expcond", "required": false},
      {"name": "expall", "required": false},
      {"name": "sigma", "required": false},
      {"name": "hazard", "required": false},
      {"name": "hazjump", "required": false},
      {"name": "martingale", "required": false},
      {"name": "cumhaz", "required": false},
      {"name": "survival", "required": false},
      {"name": "kpsurvival", "required": false},
      {"name": "n", "required": false},
      {"name": "positive", "required": false},
      {"name": "pmf", "required": false},
      {"name": "se", "required": false},
      {"name": "cdf", "required": false},
      {"name": "interval", "required": false},
      {"name": "level", "required": false},
      {"name": "posterior_predictive", "required": false},
      {"name": "std", "required": false},
      {"name": "saving", "required": false}
    ])
  );
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "PREDICT"])
    .output()
    .unwrap();
  assert!(output.status.success());
  assert!(output.stderr.is_empty());
  let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
  let topic = include_str!("../crates/tabdat-reporting/src/help/topics/predict.md");
  assert_eq!(envelope["data"]["text"], topic);
  assert!(topic.contains("Probit: pr (Gaussian probability)"));
  assert!(topic.contains("Ordered logit: `xb` writes the slope-only index"));
  assert!(topic.contains("Heckman ML or explicit two-step: xb (latent X beta)"));
  assert!(topic.contains("Maximum score: `class` writes 0/1 values"));
  assert!(topic.contains("Poisson and NB2: n (conditional mean exp(xb))"));
  assert!(topic.contains("Bare predict remains xb"));
  assert!(topic.contains("Not installed for the other families: binary residuals, spatial_lag"));
  assert!(topic.contains("Count response residuals:"));
  assert!(topic.contains("response residual `y - exp(xb)`"));
  assert!(topic.contains("`probabilities` is not an accepted option spelling"));
  for source in [
    "predict fitted",
    "predict fitted, xb",
    "predict residual, residuals",
    "predict probability, pr",
    "predict probability, pr outcome(-2)",
    "predict selection_mills, mills",
    "predict selected_mean, ycond",
    "predict contribution, yexpected",
    "predict conditional_dollars, expcond",
    "predict average_dollars, expall",
    "predict latent_scale, sigma",
    "predict count_mean, n",
    "predict spillover, spatial_lag",
    "predict posterior, posterior_predictive std interval level(90)",
    "predict posterior, posterior_predictive saving(draws.parquet)",
  ] {
    let output = tabdat_bin()
      .args(["--json", "--explain", "-c", source])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{source}: {}",
      String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["data"]["command_name"], "predict");
    assert_eq!(envelope["data"]["execution"], "not_run");
  }
  for source in [
    "predict probability, probabilities",
    "predict both, xb residuals",
  ] {
    let output = tabdat_bin()
      .args(["--json", "--explain", "-c", source])
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["error"]["type"], "ParseError");
  }
}

#[test]
fn cli_json_help_topic_success() {
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "summarize"])
    .output()
    .expect("binary should execute");
  assert!(output.status.success());
  assert!(output.stderr.is_empty());

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["result_type"], "HelpTopicResult");

  let data = &envelope["data"];
  assert_eq!(data["help_topic"], "summarize");
  assert!(
    data["text"]
      .as_str()
      .unwrap()
      .contains("Show descriptive statistics")
  );
}

#[test]
fn cli_json_help_topic_case_insensitive() {
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "SuMmArIzE"])
    .output()
    .expect("binary should execute");
  assert!(output.status.success());
  assert!(output.stderr.is_empty());

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["data"]["help_topic"], "summarize");
}

#[test]
fn cli_json_help_topic_unknown() {
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "does-not-exist"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(1));

  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("Error: unknown help topic: does-not-exist"));

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["error"]["type"], "TabDatError");
  assert_eq!(
    envelope["error"]["message"],
    "unknown help topic: does-not-exist"
  );
}

#[test]
fn cli_json_help_topic_blank() {
  let output = tabdat_bin()
    .args(["--json", "--help-topic", "   "])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(1));

  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("Error: help topic cannot be empty"));

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["error"]["message"], "help topic cannot be empty");
}

#[test]
fn cli_help_topic_requires_json() {
  let output = tabdat_bin()
    .args(["--help-topic", "summarize"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("tabdat: error: --help-topic requires --json"));
}

#[test]
fn cli_json_explain_success() {
  let output = tabdat_bin()
    .args(["--json", "--explain", "-c", "summarize age"])
    .output()
    .expect("binary should execute");
  assert!(output.status.success());
  assert!(output.stderr.is_empty());

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["result_type"], "CommandExplainResult");
  assert_eq!(
    envelope["data"],
    serde_json::json!({
      "command_name": "summarize",
      "execution": "not_run"
    })
  );
}

#[test]
fn cli_json_explain_parse_error() {
  let output = tabdat_bin()
    .args(["--json", "--explain", "-c", "not_a_tabdat_command"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(1));

  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("Error: unknown command: not_a_tabdat_command"));

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["error"]["type"], "ParseError");
  assert!(
    envelope["error"]["message"]
      .as_str()
      .unwrap()
      .contains("unknown command")
  );
}

#[test]
fn cli_explain_requires_json() {
  let output = tabdat_bin()
    .args(["--explain", "-c", "count"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("tabdat: error: --explain requires --json"));
}

#[test]
fn cli_explain_requires_exactly_one_command() {
  let output1 = tabdat_bin()
    .args(["--json", "--explain"])
    .output()
    .expect("binary should execute");
  assert_eq!(output1.status.code(), Some(2));
  let stderr1 = String::from_utf8(output1.stderr).expect("utf-8");
  assert!(stderr1.contains("tabdat: error: --explain requires exactly one -c/--command"));

  let output2 = tabdat_bin()
    .args(["--json", "--explain", "-c", "count", "-c", "status"])
    .output()
    .expect("binary should execute");
  assert_eq!(output2.status.code(), Some(2));
  let stderr2 = String::from_utf8(output2.stderr).expect("utf-8");
  assert!(stderr2.contains("tabdat: error: --explain requires exactly one -c/--command"));
}

#[test]
fn cli_json_batch_command_parse_error() {
  let output = tabdat_bin()
    .args(["--json", "-c", "not_a_valid_command"])
    .output()
    .expect("binary should execute");
  assert_eq!(output.status.code(), Some(2));

  let stderr = String::from_utf8(output.stderr).expect("utf-8");
  assert!(stderr.contains("Error: unknown command: not_a_valid_command"));

  let stdout = String::from_utf8(output.stdout).expect("utf-8");
  let envelope: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
  assert_eq!(envelope["schema_version"], 1);
  assert_eq!(envelope["error"]["type"], "ParseError");
}

#[test]
fn line_help_and_machine_schema_explain_order_and_publication() {
  let get = |key: &str| {
    let output = tabdat_bin().args(["--json", key, "line"]).output().unwrap();
    assert!(output.status.success());
    serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()["data"].clone()
  };
  let schema = get("--describe-command");
  assert_eq!(schema["help_topic"], "line");
  assert_eq!(schema["arguments"][0]["name"], "line_variables");
  assert_eq!(schema["arguments"][1]["name"], "x_variable");
  assert_eq!(
    schema["options"],
    serde_json::json!([
      {"name":"saving","required":true},{"name":"noopen","required":true},{"name":"title","required":false}
    ])
  );
  let help = get("--help-topic");
  let text = help["text"].as_str().unwrap();
  assert!(text.contains(schema["syntax"].as_str().unwrap()));
  assert!(text.contains("original row order") && text.contains("10,000"));
}

#[test]
fn histogram_options_and_smoothing_are_discoverable() {
  for flag in ["--describe-command", "--help-topic"] {
    let output = tabdat_bin()
      .args(["--json", flag, "histogram"])
      .output()
      .unwrap();
    assert!(output.status.success());
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let data = &row["data"];
    if flag == "--describe-command" {
      let options = data["options"].as_array().unwrap();
      for name in ["discrete", "kdensity"] {
        assert!(
          options
            .iter()
            .any(|o| o["name"] == name && o["required"] == false)
        );
        assert!(data["syntax"].as_str().unwrap().contains(name));
      }
    } else {
      let text = data["text"].as_str().unwrap();
      for part in [
        "discrete kdensity",
        "Epanechnikov",
        "1.349",
        "512 levels",
        "boundary correction",
      ] {
        assert!(text.contains(part), "missing {part}");
      }
    }
  }
}
