use tabdat_domain::{Command, CommandEffect};
use tabdat_language::parse_command;

#[test]
fn correlation_alias_condition_quoted_names_and_covariance_share_one_contract() {
  let command = parse_command("CORR `annual medical` x y if d == 1, covariance").unwrap();
  assert_eq!(
    command,
    parse_command("correlate `annual medical` x y if d == 1, covariance").unwrap()
  );
  assert_eq!(command.effects(), &[CommandEffect::Read]);
  let Command::Correlate {
    variables,
    condition,
    covariance,
  } = command
  else {
    panic!()
  };
  assert_eq!(variables, ["annual medical", "x", "y"]);
  assert!(condition.is_some() && covariance);
  assert!(matches!(
    parse_command("correlate y x").unwrap(),
    Command::Correlate {
      condition: None,
      covariance: false,
      ..
    }
  ));
}

#[test]
fn incomplete_repeated_and_unsupported_forms_are_rejected() {
  for text in [
    "corr",
    "corr x",
    "corr x x",
    "corr x y if",
    "corr x y,",
    "corr x y, covariance(1)",
    "corr x y, covariance covariance",
    "corr x y, pairwise",
    "corr x y, robust",
    "corr y = x",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
  let variables = (0..65).map(|i| format!("v{i}")).collect::<Vec<_>>();
  assert!(parse_command(&format!("corr {}", variables[..64].join(" "))).is_ok());
  assert!(parse_command(&format!("corr {}", variables.join(" "))).is_err());
}
