use tabdat_language::{Command, PredictKind, parse_command};

#[test]
fn bounded_multinomial_specification_and_explicit_category_predictions_parse() {
  for (text, base, intercept, predictors) in [
    ("mlogit y x", None, true, vec!["x"]),
    (
      "mlogit y x z, baseoutcome(-2) noconstant",
      Some(-2),
      false,
      vec!["x", "z"],
    ),
    ("mlogit y", None, true, vec![]),
  ] {
    let Command::Mlogit { command } = parse_command(text).unwrap() else {
      panic!()
    };
    assert_eq!(command.outcome, "y");
    assert_eq!(command.predictors, predictors);
    assert_eq!(command.base_outcome, base);
    assert_eq!(command.include_intercept, intercept);
  }
  for (text, kind) in [
    ("predict p, pr outcome(1)", PredictKind::MultinomialPr(1)),
    ("predict b, xb outcome(-2)", PredictKind::MultinomialXb(-2)),
  ] {
    let Command::Predict { command } = parse_command(text).unwrap() else {
      panic!()
    };
    assert_eq!(command.kind, kind);
  }
  let Command::Predict { command } = parse_command("predict p, pr").unwrap() else {
    panic!()
  };
  assert_eq!(command.kind, PredictKind::Pr);
}

#[test]
fn unsupported_estimator_inference_and_ambiguous_category_syntax_fail() {
  for text in [
    "mlogit",
    "mlogit y, noconstant",
    "mlogit y x, robust",
    "mlogit y x, cluster(g)",
    "mlogit y x, baseoutcome(1.5)",
    "mlogit y x, baseoutcome(9007199254740992)",
    "mlogit y x, baseoutcome(1) baseoutcome(2)",
    "mlogit y x, noconstant(1)",
    "predict p, outcome(1)",
    "predict p, residuals outcome(1)",
    "predict p, pr outcome(1) outcome(2)",
    "predict p, pr outcome(1.5)",
    "predict p, pr outcome(2) interval se",
    "predict p, pr outcome(2) interval interval",
    "predict p, pr pr outcome(2) se",
    "predict p, pr outcome(2) level(90)",
    "predict p, xb outcome(2) se interval",
    "predict p, stdp outcome(1) interval",
    "predict p, stdp outcome(1) se",
    "predict p, pr outcome(2) n",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
}

#[test]
fn probability_and_index_uncertainty_keep_the_selected_category() {
  use PredictKind::*;
  for (args, kind, interval, level) in [
    ("pr outcome(1) interval", MultinomialPr(1), true, "95.0"),
    (
      "level(89.5) outcome(-1) interval xb",
      MultinomialXb(-1),
      true,
      "89.5",
    ),
    (
      "pr se outcome(3)",
      MultinomialPrStandardError(3),
      false,
      "95.0",
    ),
    (
      "se outcome(-2) xb",
      MultinomialXbStandardError(-2),
      false,
      "95.0",
    ),
    (
      "outcome(0) stdp",
      MultinomialXbStandardError(0),
      false,
      "95.0",
    ),
    (
      "stdp outcome(7)",
      MultinomialXbStandardError(7),
      false,
      "95.0",
    ),
  ] {
    let Command::Predict { command } = parse_command(&format!("predict p, {args}")).unwrap() else {
      panic!()
    };
    assert_eq!(command.kind, kind);
    assert_eq!(command.interval, interval);
    assert_eq!(command.level, level);
  }
}
