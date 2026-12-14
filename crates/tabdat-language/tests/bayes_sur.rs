use tabdat_language::{Command, CommandEffect, PredictKind, parse_command};

#[test]
fn joint_prefix_and_predictive_options_round_trip() {
  use tabdat_domain::Capability::{Bayesian, Data, FileIo};
  let saved =
    parse_command("predict y, posterior_predictive saving(\"x.parquet\") equation(y2)").unwrap();
  for need in [Data, Bayesian, FileIo] {
    assert!(saved.requirements().contains(&need));
  }
  let prefix = "bayes, draws(50000) burnin(5000) chains(1) seed(10101) prior(coefficients, normal(0,1)): sureg (y1 a) (`second outcome` b)";
  let cmd = parse_command(prefix).unwrap();
  let Command::BayesPrefix { command } = &cmd else {
    panic!()
  };
  let Command::Sureg { command: inner } = command.command.as_ref() else {
    panic!()
  };
  assert_eq!(inner.equations[1].outcome, "second outcome");
  assert_eq!(command.draws, Some(50000));
  assert_eq!(command.priors[0].0, "coefficients");
  assert_eq!(cmd.name(), "bayes");
  assert_eq!(cmd.effects(), &[CommandEffect::Read]);
  for item in [
    cmd,
    parse_command("predict v, posterior_predictive interval std level(90) equation(y2)").unwrap(),
    parse_command("predict ignored, equation(y2) posterior_predictive saving(\"out.parquet\")")
      .unwrap(),
  ] {
    if let Command::PredictEquation { command, equation } = &item {
      assert_eq!(equation, "y2");
      assert_eq!(command.kind, PredictKind::PosteriorPredictive);
      assert!(command.interval && command.std || command.saving.is_some());
    }
    let wire = serde_json::to_value(&item).unwrap();
    assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), item);
  }
}

#[test]
fn refuse_broader_design_and_classical_options_only_under_the_prefix() {
  for model in [
    "sureg (y a) (z b), corr",
    "sureg (y a) (z b), isure",
    "sureg (y a) (z b) (p c)",
    "sureg (y a b)(z b)",
  ] {
    assert!(parse_command(model).is_ok());
    assert!(parse_command(&format!("bayes: {model}")).is_err());
  }
  assert!(parse_command("predict p, pr equation(y1)").is_err());
}
