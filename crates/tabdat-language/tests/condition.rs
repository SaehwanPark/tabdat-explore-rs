use tabdat_domain::{Command, CommandEffect, EstatCommand, EstatSubcommand};
use tabdat_language::parse_command;

#[test]
fn condition_has_two_read_only_design_sources() {
  let command = parse_command("CONDITION `income total` x if used == 1, noconstant").unwrap();
  assert_eq!(command.effects(), &[CommandEffect::Read]);
  let Command::Condition {
    variables,
    condition,
    include_intercept,
  } = command
  else {
    panic!()
  };
  assert_eq!(variables, ["income total", "x"]);
  assert!(condition.is_some() && !include_intercept);
  assert!(matches!(
    parse_command("condition age").unwrap(),
    Command::Condition {
      condition: None,
      include_intercept: true,
      ..
    }
  ));
  assert_eq!(
    parse_command("estat condition").unwrap(),
    Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::Condition
      }
    }
  );
}

#[test]
fn condition_rejects_invalid_dimensions_and_unsupported_options() {
  for text in [
    "condition",
    "condition x x",
    "condition x if",
    "condition x, noconstant",
    "condition x z,",
    "condition x z, weights(w)",
    "condition x z, noconstant(1)",
    "condition x z, noconstant noconstant",
    "condition x z, covariance",
    "condition y = x",
    "estat condition x",
    "estat condition, noconstant",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
  let variables = (0..64)
    .map(|i| format!("v{i}"))
    .collect::<Vec<_>>()
    .join(" ");
  assert!(parse_command(&format!("condition {variables}")).is_err());
  assert!(parse_command(&format!("condition {variables}, noconstant")).is_ok());
}
