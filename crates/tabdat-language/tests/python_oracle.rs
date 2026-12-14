//! Replay actual calls captured from the verified Python parser tests.
use serde_json::Value;
use tabdat_language::parse_command;

#[test]
fn pinned_python_parser_acceptance_variants_and_diagnostics() {
  let corpus: Value = serde_json::from_str(include_str!("fixtures/python-parser.json")).unwrap();
  assert_eq!(
    corpus["revision"],
    "16b45d9b66b0d80f32d4d220e84d81bc5180bdbe"
  );
  let cases = corpus["cases"].as_array().unwrap();
  assert_eq!(cases.len(), 672);
  let mut failures = Vec::new();
  for case in cases {
    let input = case["input"].as_str().unwrap();
    let result = parse_command(input);
    // Keep the pinned corpus unchanged while checking the intentional local
    // extensions and clearer IV syntax diagnostics below.
    // MIG-0022: list the newly executable Gompertz alternative without
    // rewriting the pinned Python diagnostic or accepting loglogistic.
    if input == "streg time age, failure(event) dist(loglogistic)" {
      assert_eq!(
        result.unwrap_err().message(),
        "streg option dist must be weibull, gompertz or exponential"
      );
      continue;
    }
    // MIG-0043. The legacy parser rejected xb interval. The Rust form now
    // scores a linear fit with a pointwise Student-t confidence interval.
    if input == "predict cost_hat, xb interval" {
      assert_eq!(
        case["error"],
        "predict interval options require posterior_predictive"
      );
      let Ok(tabdat_domain::Command::Predict { command }) = result else {
        panic!("explicit linear index interval")
      };
      assert_eq!(command.target_variable, "cost_hat");
      assert_eq!(command.kind, tabdat_domain::PredictKind::Xb);
      assert!(command.interval);
      assert_eq!(command.level, "95.0");
      continue;
    }
    // Native did allows a one-way cluster on the declared unit.
    if input == "did y x, treat(t) post(p) cluster(g)" {
      let Ok(tabdat_domain::Command::Did { command }) = result else {
        panic!("did unit cluster")
      };
      assert_eq!(command.cluster_variable.as_deref(), Some("g"));
      assert!(!command.robust);
      continue;
    }
    // Native qreg adds one-way cluster sandwich covariance.
    if input == "qreg y x, cluster(group)" {
      let Ok(tabdat_domain::Command::Qreg { command }) = result else {
        panic!("single cluster key should be accepted")
      };
      assert_eq!(command.cluster_variable.as_deref(), Some("group"));
      assert!(!command.robust);
      continue;
    }
    if input == "count if age > 18" {
      assert!(matches!(
        result,
        Ok(tabdat_domain::Command::CountQuery { .. })
      ));
      continue;
    }
    // Selected-cohort linear fitting intentionally enables this old rejection too.
    if input == "regress cost age if age > 18" {
      assert!(matches!(
        result,
        Ok(tabdat_domain::Command::RegressQuery { .. })
      ));
      continue;
    }
    // IV estimation needs to accept multiple endogenous regressors; the pinned
    // Python parser rejects this additive, ordered variable-list form.
    if input == "ivregress 2sls y x, endog(z w) iv(q)" {
      let Ok(tabdat_domain::Command::IvRegress { command }) = result else {
        panic!("multi-endogenous ivregress syntax should be accepted");
      };
      assert_eq!(command.endogenous, ["z", "w"]);
      continue;
    }
    if input == "ivregress" {
      assert_eq!(
        result.unwrap_err().message(),
        "ivregress expects syntax: ivregress 2sls|gmm <y> [exog_vars], endog(<vars>) iv(<vars>)"
      );
      continue;
    }
    if input == "ivregress 2sls y x" || input == "ivregress 2sls y x, iv(w)" {
      assert_eq!(
        result.unwrap_err().message(),
        "ivregress option endog expects at least one variable"
      );
      continue;
    }
    // MIG-0049 extends this rejection's enumerated commands only.
    if input == "bayes: codebook" {
      assert_eq!(
        case["error"],
        "bayes prefix only supports regress and logit commands"
      );
      assert_eq!(
        result.unwrap_err().message(),
        "bayes prefix only supports regress, logit and sureg commands"
      );
      continue;
    }
    // MIG-0017: native Poisson enables intercept-only fitting. Keep all three
    // historical records intact and check the bounded acceptance/diagnostic delta.
    if input == "poisson y" {
      let Ok(tabdat_domain::Command::Poisson { command }) = result else {
        panic!("intercept-only Poisson")
      };
      assert_eq!(command.outcome, "y");
      assert!(command.predictors.is_empty());
      assert!(command.include_intercept);
      assert!(!command.robust);
      assert!(command.cluster_variable.is_none());
      continue;
    }
    if matches!(input, "poisson" | "poisson y x if y > 0") {
      assert_eq!(
        result.unwrap_err().message(),
        "poisson expects syntax: poisson <y> [<xvars>]"
      );
      continue;
    }
    // MIG-0018: NB2 now supports intercept-only fits without rewriting the oracle.
    if input == "nbreg y" {
      let Ok(tabdat_domain::Command::Nbreg { command }) = result else {
        panic!("intercept-only NB2")
      };
      assert_eq!(command.outcome, "y");
      assert!(command.predictors.is_empty() && command.include_intercept);
      assert!(!command.robust && command.cluster_variable.is_none());
      continue;
    }
    if matches!(input, "nbreg" | "nbreg y x if y > 0") {
      assert_eq!(
        result.unwrap_err().message(),
        "nbreg expects syntax: nbreg <y> [<xvars>]"
      );
      continue;
    }
    // Installed diagnostic extensions add only their names to these lists; keep
    // the historical corpus and exact delta visible.
    if matches!(
      input,
      "estat"
        | "estat bayes detail"
        | "estat detail"
        | "estat endog"
        | "estat first"
        | "estat margin"
        | "estat vif extra"
        | "estat, vif"
    ) {
      let expected = case["error"]
        .as_str()
        .unwrap()
        .replace("vif|firststage", "vif|condition|hettest|ar|firststage")
        .replace("vif, firststage", "vif, condition, hettest, ar, firststage")
        .replace(
          "margins|gof",
          "margins|overdispersion|classification|countprob|countgof|gof",
        )
        .replace(
          "margins, gof",
          "margins, overdispersion, classification, countprob, countgof, gof",
        );
      assert_eq!(result.unwrap_err().message(), expected);
      continue;
    }
    if input == "count age" {
      assert_eq!(
        result.unwrap_err().message(),
        "count does not accept arguments, options, or assignment syntax"
      );
      continue;
    }
    // The Python capture lists only the two entity-mean transforms.
    if let Some(expected) = case["error"].as_str()
      && matches!(
        expected,
        "xtdata requires exactly one of within or between"
          | "xtdata expects syntax: xtdata <varlist>, within|between"
      )
    {
      let current = expected
        .replace(
          "within or between",
          "within, between, lag(k), lead(k) or diff(k)",
        )
        .replace("within|between", "within|between|lag(k)|lead(k)|diff(k)");
      assert_eq!(result.unwrap_err().message(), current);
      continue;
    }
    // The historical capture predates the MLE, Hausman–Taylor and between estimators.
    if let Some(expected) = case["error"].as_str()
      && (expected == "xtreg requires exactly one of fe or re"
        || expected == "xtreg expects syntax: xtreg <y> <xvars>, fe|re")
    {
      let current = expected
        .replace("fe or re", "fe, re, mle, ht or be")
        .replace("fe|re", "fe|re|mle|ht|be");
      assert_eq!(result.unwrap_err().message(), current);
      continue;
    }
    let mismatch = if let Some(expected) = case["error"].as_str() {
      match result {
        Err(error) if error.message() == expected => None,
        other => Some(format!("expected error {expected:?}, got {other:?}")),
      }
    } else {
      let expected = case["command"]["type"]
        .as_str()
        .unwrap()
        .trim_end_matches("Command")
        .to_lowercase();
      match result {
        Ok(command) => {
          // Rust uses specific typed query/filter variants where Python uses a
          // generic ParsedCommand or a condition field on column operations.
          let name = command.name();
          let value = serde_json::to_value(command).unwrap();
          let mut kind = value["kind"].as_str().unwrap().replace('_', "");
          if kind == "summarizequery" && expected == "parsed" {
            kind = "parsed".into();
          } else if kind == "rowfilter" || kind == "tabulatequery" {
            kind = name.into();
          }
          (kind != expected).then(|| format!("expected variant {expected}, got {kind}"))
        }
        Err(error) => Some(format!("expected {expected}, got error {error}")),
      }
    };
    if let Some(mismatch) = mismatch {
      failures.push(format!("{input:?}: {mismatch}"));
    }
  }
  // Known differences remain visible debt, not blessed oracle outputs. Removing
  // one requires its own grammar regression and updating this explicit ledger.
  let gaps: Value = serde_json::from_str(include_str!("fixtures/python-parser-gaps.json")).unwrap();
  let expected: Vec<String> = gaps
    .as_array()
    .unwrap()
    .iter()
    .map(|gap| {
      format!(
        "{:?}: {}",
        gap["input"].as_str().unwrap(),
        gap["difference"].as_str().unwrap()
      )
    })
    .collect();
  assert_eq!(
    failures, expected,
    "parser differences changed; reconcile the ledger"
  );
}
