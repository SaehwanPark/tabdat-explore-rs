use tabdat_language::{Command, CommandEffect, parse_command};

#[test]
fn endogenous_outcomes_extra_terms_and_instrument_roles_are_explicit() {
  for line in [
    "reg3 (y w a t)(w y b) (h c a), endog(t) exog(z) ireg3",
    "REG3 (y w a t) (w y b) (h c a), IREG3 EXOG(z) ENDOG(t)",
  ] {
    let cmd = parse_command(line).unwrap();
    let Command::Reg3 { command } = &cmd else {
      panic!()
    };
    assert_eq!(cmd.name(), "reg3");
    assert_eq!(cmd.effects(), &[CommandEffect::Read]);
    assert!(command.ireg3);
    assert_eq!(command.equations[0].predictors, ["w", "a", "t"]);
    assert_eq!(command.endogenous, ["t"]);
    assert_eq!(command.exogenous, ["z"]);
    let roles = command.design(60).unwrap();
    assert_eq!(roles.instruments, ["a", "b", "c", "z"]);
    assert_eq!(roles.endogenous, ["y", "w", "h", "t"]);
    let data = serde_json::to_value(&cmd).unwrap();
    assert_eq!(data["kind"], "reg3");
    assert_eq!(cmd, serde_json::from_value::<Command>(data).unwrap());
  }
  let cmd = parse_command("reg3 (y w a)(w y b)").unwrap();
  let Command::Reg3 { command } = cmd else {
    panic!()
  };
  assert!(!command.ireg3);
}

#[test]
fn ambiguous_roles_unidentified_systems_and_duplicate_or_unavailable_options_are_rejected() {
  for line in [
    "reg3",
    "reg3 (y x)",
    "reg3 (y w a)(y b)",
    "reg3 (y w)(w y)",
    "reg3 (y w a)(w y a)",
    "reg3 (y a)(w b)",
    "reg3 (y w a)(w y b),",
    "reg3 (y w a)(w y b),endog(w)",
    "reg3 (y w a)(w y b),endog(unknown)",
    "reg3 (y w a)(w y b),exog(y)",
    "reg3 (y w a)(w y b),exog(a)",
    "reg3 (y w a)(w y b),exog(z z)",
    "reg3 (y w a)(w y b),exog(z) exog(k)",
    "reg3 (y w a)(w y b),exog()",
    "reg3 (y w a)(w y b),ireg3 IREG3",
    "reg3 (y w a)(w y b),robust",
    "reg3 (y w a)(w y b),corr",
    "reg3 (y w a)(w y b),isure",
    "reg3 (y w a)(w y b),exog(z, k)",
    "reg3 (y w a)(w y b),endog(",
    "bayes: reg3 (y w a)(w y b)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}
