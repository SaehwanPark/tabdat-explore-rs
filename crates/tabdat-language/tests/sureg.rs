use tabdat_language::{Command, CommandEffect, PredictKind, parse_command};

#[test]
fn paired_or_larger_systems_keep_quoted_names_and_order() {
  let cmd =
    parse_command("SUREG (price foreign mpg) (weight foreign length) (`y z` `x,u`), CORR").unwrap();
  let Command::Sureg { command } = &cmd else {
    panic!()
  };
  assert_eq!(cmd.name(), "sureg");
  assert_eq!(cmd.effects(), &[CommandEffect::Read]);
  assert!(command.corr);
  assert!(!command.isure);
  assert_eq!(command.equations.len(), 3);
  assert_eq!(command.equations[0].predictors, ["foreign", "mpg"]);
  assert_eq!(command.equations[2].outcome, "y z");
  assert_eq!(command.equations[2].predictors, ["x,u"]);
  let v = serde_json::to_value(&cmd).unwrap();
  assert_eq!(v["kind"], "sureg");
  assert_eq!(v["payload"]["command"]["corr"], true);
  assert!(v["payload"]["command"].get("isure").is_none());
  assert_eq!(serde_json::from_value::<Command>(v).unwrap(), cmd);
  assert!(
    matches!(parse_command("sureg (y x)(w x)").unwrap(),Command::Sureg{command} if !command.corr)
  );
}

#[test]
fn select_one_equation_without_changing_plain_prediction_wire_format() {
  for (options, kind) in [
    ("xb", PredictKind::Xb),
    ("stdp", PredictKind::LinearIndexStandardError),
    ("xb se", PredictKind::LinearIndexStandardError),
    ("residuals", PredictKind::Residuals),
    ("", PredictKind::Xb),
    ("xb interval level(90)", PredictKind::Xb),
  ] {
    let cmd = parse_command(&format!("predict fit, equation(`car value`) {options}")).unwrap();
    assert_eq!(cmd.name(), "predict");
    assert_eq!(cmd.effects(), &[CommandEffect::Read, CommandEffect::Write]);
    let Command::PredictEquation { command, equation } = &cmd else {
      panic!()
    };
    assert_eq!(equation, "car value");
    assert_eq!(command.kind, kind);
    assert_eq!(command.interval, options.contains("interval"));
    let v = serde_json::to_value(&cmd).unwrap();
    assert_eq!(v["kind"], "predict_equation");
    assert_eq!(serde_json::from_value::<Command>(v).unwrap(), cmd);
  }
  assert!(matches!(
    parse_command("predict fit, xb").unwrap(),
    Command::Predict { .. }
  ));
}

#[test]
fn ambiguous_systems_and_unsupported_options_fail_in_the_parser() {
  for text in [
    "sureg",
    "sureg (x y)",
    "sureg y x (z a)",
    "sureg () (y x)",
    "sureg (x y) (z)",
    "sureg (y a) (Y z)",
    "sureg (y y) (w z)",
    "sureg (y x) (w z z)",
    "sureg (y a) (x y",
    "sureg (y x)(w z) if x > 0",
    "sureg (y a)(x b), dfk",
    "sureg (y i.a)(w c)",
    "sureg (y a)(w b), corr corr",
    "sureg (y a)(w b), isure isure",
    "sureg (y a)(w b), corr isure CORR",
    "sureg (y a)(w b), isure, corr",
    "sureg (y a)(w b), isure(10)",
    "sureg (y a)(w b), isure robust",
    "sureg (y a)(w b), 'isure'",
    "sureg (y x)(w z),",
    "sureg (y x)(w z), robust",
    "predict p, xb equation(x y)",
    "predict p, equation(a) equation(b)",
    "predict p, pr equation(a)",
    "predict p, equation(1)",
    "predict p, equation=x",
    "predict p, equation(x) residuals interval",
    "predict p, equation(x) stdp level(90)",
    "predict p, equation(x) xb stdp",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
}

#[test]
fn iterated_systems_allow_independent_corr_and_round_trip() {
  for (options, corr) in [("isure", false), ("CORR IsurE", true), ("isure corr", true)] {
    let cmd = parse_command(&format!("sureg (y a)(z b), {options}")).unwrap();
    let Command::Sureg { command } = &cmd else {
      panic!()
    };
    assert_eq!(command.corr, corr);
    assert!(command.isure);
    let wire = serde_json::to_value(&cmd).unwrap();
    assert_eq!(wire["payload"]["command"]["isure"], true);
    assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), cmd);
    assert_eq!(cmd.effects(), &[CommandEffect::Read]);
  }
}
