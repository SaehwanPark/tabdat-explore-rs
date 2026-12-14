use tabdat_domain::ExecutionResult;
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

pub const FILE: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../../tests/fixtures/mma21_between/unbalanced.csv"
);

pub fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

pub fn fail(s: &mut Session, line: &str) -> RuntimeError {
  s.execute(parse_command(line).unwrap()).unwrap_err()
}

pub fn fixture() -> Session {
  let mut s = Session::new();
  run(&mut s, &format!("use \"{FILE}\""));
  s
}
