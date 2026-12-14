use tabdat_domain::ExecutionResult;
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

pub fn execute(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

pub fn fail(s: &mut Session, line: &str) -> RuntimeError {
  s.execute(parse_command(line).unwrap()).unwrap_err()
}

pub fn loaded() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/zero_inflated/inputs.csv"
  );
  execute(&mut s, &format!("use \"{file}\""));
  s
}
