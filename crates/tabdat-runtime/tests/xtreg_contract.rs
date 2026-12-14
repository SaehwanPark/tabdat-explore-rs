use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn bare_random_effects_requires_data_before_key_resolution() {
  let command = parse_command("xtreg wage exper, re").expect("xtreg parser contract");
  let mut session = Session::new();

  assert_eq!(
    session.execute(command).unwrap_err(),
    RuntimeError::NoActiveDataset { command: "xtreg" }
  );
}
