use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};

use tabdat_domain::ExecutionResult;
use tabdat_language::parse_command;
use tabdat_runtime::Session;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
  fn new() -> Self {
    let dir = std::env::temp_dir().join(format!(
      "tabdat-stcif-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    fs::write(
      dir.join("spells.csv"),
      concat!(
        "row,time,cause,x,y\n",
        "1,3,0,1,2\n",
        "2,1,9,2,6\n",
        "3,1,4,3,5\n",
        "4,1,0,4,9\n",
        "5,2,4,5,13\n",
        "6,,0,6,11\n",
        "7,4,,7,14\n"
      ),
    )
    .unwrap();
    Self(dir)
  }

  fn load(&self) -> Session {
    let mut session = Session::new();
    run(
      &mut session,
      &format!("use \"{}\"", self.0.join("spells.csv").display()),
    );
    session
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

fn run(session: &mut Session, command: &str) -> ExecutionResult {
  session.execute(parse_command(command).unwrap()).unwrap()
}

#[test]
fn competing_incidence_reports_exact_ties_and_preserves_current_data_and_fit() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "regress y x");
  let before = session.state();
  let signature = run(&mut session, "datasignature");
  let ExecutionResult::CompetingIncidence(report) = run(&mut session, "stcif time cause") else {
    panic!("expected competing incidence");
  };
  assert_eq!((report.candidate_rows, report.retained_rows), (7, 5));
  assert_eq!(report.fit.causes, [4, 9]);
  let risk_sets = report
    .fit
    .steps
    .iter()
    .map(|step| (step.time, step.at_risk, step.censored))
    .collect::<Vec<_>>();
  assert_eq!(risk_sets, [(1.0, 5, 1), (2.0, 2, 0), (3.0, 1, 1)]);
  let first = &report.fit.steps[0];
  assert_eq!(
    first
      .incidence
      .iter()
      .map(|event| event.events)
      .collect::<Vec<_>>(),
    [1, 1]
  );
  assert!((report.fit.steps[1].incidence[0].probability - 0.5).abs() < 1e-14);
  assert_eq!(session.state().estimation, before.estimation);
  assert_eq!(run(&mut session, "datasignature"), signature);
}

#[test]
fn competing_incidence_rejects_noninteger_causes_and_empty_complete_samples() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "regress y x");
  run(
    &mut session,
    r#"sql """SELECT * REPLACE (
    CASE WHEN row = 2 THEN CAST('0.999999999999999999' AS DECIMAL(20,18))
      ELSE CAST(cause AS DECIMAL(20,18)) END AS cause
    ) FROM active ORDER BY row""" into fractional"#,
  );
  let before = session.state();
  let signature = run(&mut session, "datasignature");
  let error = session
    .execute(parse_command("stcif time cause").unwrap())
    .unwrap_err()
    .to_string();
  assert!(error.contains("integer cause at source row 2"), "{error}");
  assert_eq!(session.state().estimation, before.estimation);
  assert_eq!(run(&mut session, "datasignature"), signature);
  run(
    &mut session,
    r#"sql """SELECT * FROM active WHERE time IS NULL""" into no_spells"#,
  );
  let error = session
    .execute(parse_command("stcif time cause").unwrap())
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("requires at least one observation"),
    "{error}"
  );
  assert_eq!(session.state().estimation, before.estimation);
}
