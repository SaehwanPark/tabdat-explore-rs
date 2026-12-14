use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn estat_firststage_requires_retained_two_stage_least_squares() {
  let command = parse_command("estat firststage").expect("estat parser contract");
  let mut session = Session::new();

  assert_eq!(
    session.execute(command).unwrap_err(),
    RuntimeError::EstatFirstStageRequiresPriorIv
  );
}
