use tabdat_domain::{ExecutionResult, StsTestResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;
fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn test(s: &mut Session, line: &str) -> StsTestResult {
  let before = s.state();
  let sig = run(s, "datasignature");
  let ExecutionResult::StsTest(r) = run(s, line) else {
    panic!()
  };
  assert_eq!(s.state(), before);
  assert_eq!(sig, run(s, "datasignature"));
  *r
}
fn fail(s: &mut Session, line: &str) {
  let before = s.state();
  let sig = run(s, "datasignature");
  s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(before, s.state());
  assert_eq!(sig, run(s, "datasignature"));
}
fn source() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/survival_rank/input.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
#[test]
fn current_histories_and_exact_group_labels_keep_the_cox_fit() {
  let mut s = source();
  fail(&mut s, "sts test group");
  run(&mut s, "stset time, enter(entry) fail(failed)");
  run(&mut s, "stcox, kp");
  let r = test(&mut s, "sts test group, strata(block)");
  assert_eq!(
    r.groups
      .iter()
      .map(|g| g.label.as_str())
      .collect::<Vec<_>>(),
    ["A", "B", "C"]
  );
  assert_eq!(r.stratum_keys, ["I", "II", "III"]);
  assert_eq!(r.statistics.strata_count, 3);
  assert_eq!(r.statistics.observed, [3, 4, 6]);
  assert!((r.statistics.chi_square - 0.0705631988630165).abs() < 1e-12);
  fail(&mut s, "sts test missing");
  fail(&mut s, "sts test group, strata(unknown)");
  run(&mut s, "predict m, martingale");
  run(
    &mut s,
    r#"sql """SELECT *, CASE WHEN "group"='A' THEN 9007199254740992::BIGINT ELSE 9007199254740993::BIGINT END AS wide FROM active""" into keys"#,
  );
  run(&mut s, "stset time, enter(entry) fail(failed)");
  let r = test(&mut s, "sts test wide, peto");
  assert_eq!(r.groups[0].label, "9007199254740992");
  assert_eq!(r.groups[1].label, "9007199254740993");
}
#[test]
fn splits_and_ineligible_rows_are_handled_before_testing_membership() {
  let mut s = source();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES (1,0,1,1,0,1),(2,0,1,1,0,1),(3,0,1,0,1,1),(4,0,1,0,1,1),(4,1,2,1,1,1),(5,1,2,1,0,1),(6,0,NULL,1,NULL,NULL)) t(pid,a,b,d,g,z)""" into h"#,
  );
  run(&mut s, "stset b, enter(a) failure(d) id(pid)");
  let r = test(&mut s, "sts test g, strata(z)");
  assert_eq!(r.summary.subject_count, 5);
  assert_eq!(r.summary.sample.retained_indices, [0, 1, 2, 3, 4, 5]);
  assert_eq!((r.groups[1].intervals, r.groups[1].subjects), (3, 2));
  assert!((r.statistics.chi_square - 3.).abs() < 1e-12);
  run(&mut s, "replace z=2 if a == 1");
  fail(&mut s, "sts test g, strata(z)");
  run(&mut s, "replace g=0 if a == 1");
  fail(&mut s, "sts test g");
  run(&mut s, "replace g=1 if pid==4");
  run(&mut s, "replace d=1 if pid==4");
  fail(&mut s, "sts test g");
}
#[test]
fn nonidentifiable_contrasts_fail_without_switching_to_a_subset() {
  let mut s = source();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES (1,1,1,0),(2,0,1,0),(3,1,0,1),(2,0,0,1),(1,0,NULL,0)) h(t,d,g,z)""" into h"#,
  );
  run(&mut s, "stset t, fail(d)");
  fail(&mut s, "sts test g");
  run(&mut s, "drop if g == null");
  fail(&mut s, "sts test g, strata(z)");
  test(&mut s, "sts test g, wilcoxon");
  run(&mut s, "replace d=0");
  fail(&mut s, "sts test g");
}
