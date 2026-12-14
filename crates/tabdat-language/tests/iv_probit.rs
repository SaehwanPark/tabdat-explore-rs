use tabdat_language::{Command, IvProbitCommand, PredictKind, parse_command};

#[test]
fn iv_probit_has_one_instrument_and_the_linear_iv_variable_roles() {
  assert_eq!(
    parse_command("IVPROBIT y a b, ENDOG(x) iv(z) cluster(site) noconstant").unwrap(),
    Command::IvProbit {
      command: IvProbitCommand {
        outcome: "y".into(),
        exogenous: vec!["a".into(), "b".into()],
        endogenous: "x".into(),
        instruments: vec!["z".into()],
        robust: false,
        cluster_variable: Some("site".into()),
        include_intercept: false,
      }
    }
  );
  assert!(
    matches!(parse_command("ivprobit y, iv(z) endog(x) robust").unwrap(),
     Command::IvProbit{command} if command.robust && command.include_intercept)
  );
  assert!(parse_command("cfregress y, iv(z w) endog(x)").is_ok());
  for line in [
    "ivprobit",
    "ivprobit y",
    "ivprobit y, endog(x)",
    "ivprobit y, iv(z)",
    "ivprobit y, iv(z w) endog(x)",
    "ivprobit y, endog(x u) iv(z)",
    "ivprobit y w x, iv(z) endog(x)",
    "ivprobit y, endog(x) iv(z) robust cluster(id)",
    "ivprobit y, endog(x) iv(z) robust robust",
    "ivprobit y, endog(x) iv(z) iv(z)",
    "ivprobit y, endog(x) iv(z) twostep",
    "ivprobit y, endog(x) iv(z) cluster(a b)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

#[test]
fn conditional_probabilities_have_separate_kinds_and_interval_options() {
  for (syntax, kind, interval) in [
    ("firststage", PredictKind::IvFirstStage, false),
    ("pr", PredictKind::Pr, false),
    ("prcond", PredictKind::IvConditionalPr, false),
    (
      "prcond se",
      PredictKind::IvConditionalPrStandardError,
      false,
    ),
    (
      "prcond interval level(80)",
      PredictKind::IvConditionalPr,
      true,
    ),
  ] {
    let Command::Predict { command } = parse_command(&format!("predict p, {syntax}")).unwrap()
    else {
      panic!()
    };
    assert_eq!(command.kind, kind);
    assert_eq!(command.interval, interval);
    if interval {
      assert_eq!(command.level, "80");
    }
  }
  for flags in [
    "prcond se interval",
    "prcond pr",
    "prcond firststage",
    "prcond prcond",
    "prcond(2)",
    "prcond xb",
    "prcond level(99)",
    "firststage se",
    "firststage interval",
    "firststage firststage",
    "firststage outcome(1)",
    "prcond interval level(0)",
  ] {
    assert!(
      parse_command(&format!("predict p, {flags}")).is_err(),
      "{flags}"
    );
  }
}
