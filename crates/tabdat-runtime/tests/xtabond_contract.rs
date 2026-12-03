use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn xtabond_requires_explicit_panel_keys_before_reading_data() {
  let mut session = Session::new();

  assert_eq!(
    session
      .execute(parse_command("xtabond wage exposure").unwrap())
      .unwrap_err(),
    RuntimeError::DifferenceGmmFailed {
      message: "specify id(unit) and time(period)".into(),
    },
  );
  assert_eq!(
    session
      .execute(parse_command("xtabond wage exposure, id(firm) time(year)").unwrap())
      .unwrap_err(),
    RuntimeError::NoActiveDataset { command: "xtabond" },
  );
}
