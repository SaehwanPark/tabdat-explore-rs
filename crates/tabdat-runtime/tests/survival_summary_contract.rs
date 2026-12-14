use tabdat_domain::{ExecutionResult, StdescribeResult, StsumResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn sample() -> Session {
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/survival_table/input.csv"
  );
  let mut s = Session::new();
  run(&mut s, &format!("use \"{file}\""));
  s
}
fn sum(s: &mut Session, line: &str) -> StsumResult {
  let ExecutionResult::Stsum(r) = run(s, line) else {
    panic!()
  };
  *r
}
fn describe(s: &mut Session) -> StdescribeResult {
  let ExecutionResult::Stdescribe(r) = run(s, "stdes") else {
    panic!()
  };
  *r
}
fn fail(s: &mut Session, line: &str) {
  let state = s.state();
  let sig = run(s, "datasignature");
  s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(s.state(), state);
  assert_eq!(run(s, "datasignature"), sig);
}
#[test]
fn staggered_entry_quartiles_are_first_crossings_of_independent_group_curves() {
  let mut s = sample();
  run(&mut s, "stset t, fail(d) enter(a)");
  run(&mut s, "label variable t \"Exit\"");
  run(&mut s, "stcox, kp");
  let before = s.state();
  let sig = run(&mut s, "datasignature");
  let r = sum(&mut s, "stsum, by(g)");
  let all = sum(&mut s, "stsum");
  assert_eq!(r.total, all.total);
  assert!(all.groups.is_empty());
  assert_eq!((r.total.subjects, r.total.intervals), (20, 20));
  assert_eq!(r.groups.len(), 2);
  let reference = include_str!("../../tabdat-stats/tests/fixtures/survival_table/reference.csv");
  for v in r.groups.iter().chain([&r.total]) {
    let name = v.group.as_deref().unwrap_or("all");
    let rows = reference
      .lines()
      .skip(1)
      .map(|l| l.split(',').collect::<Vec<_>>())
      .filter(|x| x[0] == name)
      .collect::<Vec<_>>();
    let a = &v.statistics;
    for (q, p) in [(0.75, a.p25), (0.50, a.p50), (0.25, a.p75)] {
      let expected = rows
        .iter()
        .find(|x| x[6].parse::<f64>().unwrap() <= q)
        .map(|x| x[1].parse::<f64>().unwrap());
      assert_eq!(p, expected);
    }
    let raw = include_str!("../../tabdat-stats/tests/fixtures/survival_table/input.csv")
      .lines()
      .skip(1)
      .map(|l| l.split(',').collect::<Vec<_>>())
      .filter(|x| name == "all" || x[3] == name)
      .collect::<Vec<_>>();
    let time = raw
      .iter()
      .map(|x| x[1].parse::<f64>().unwrap() - x[0].parse::<f64>().unwrap())
      .sum::<f64>();
    let events = raw.iter().filter(|x| x[2] == "1").count();
    assert_eq!((v.subjects, a.failures), (raw.len(), events));
    assert_eq!(a.time_at_risk, time);
    assert_eq!(a.incidence_rate, events as f64 / time);
  }
  assert_eq!(describe(&mut s).per_subject.records.mean, 1.);
  assert_eq!(run(&mut s, "stdes"), run(&mut s, "stdescribe"));
  assert_eq!(s.state(), before);
  assert_eq!(sig, run(&mut s, "datasignature"));
}
#[test]
fn split_intervals_and_missing_rows_are_counted_once_per_subject() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES
 (1,7,9,1,'X'),(2,0,2,0,'Y'),(1,1,2,0,'X'),(1,4,5,0,'X'),(3,1,2,1,'X'),
 (2,2,5,0,'Y'),(NULL,NULL,1,2,NULL)) AS t(pid,a,t,d,g)""" into histories"#,
  );
  run(&mut s, "stset t, enter(a) fail(d) id(pid)");
  let r = describe(&mut s);
  let p = r.per_subject;
  assert_eq!(
    r.summary.sample.retained_indices,
    (0..6).collect::<Vec<_>>()
  );
  assert_eq!(r.summary.gap_count, 2);
  assert_eq!((p.subjects_with_gaps, p.total_gap_time), (1, 4.));
  assert_eq!(p.gap_time_if_gap.unwrap().median, 4.);
  assert_eq!(p.records.median, 2.);
  assert_eq!(p.final_exit.median, 5.);
  assert_eq!(p.time_at_risk.median, 4.);
  let r = sum(&mut s, "stsum, by(g)");
  assert_eq!(
    (
      r.total.subjects,
      r.total.intervals,
      r.total.statistics.time_at_risk
    ),
    (3, 6, 10.)
  );
  assert_eq!((r.groups[0].subjects, r.groups[0].intervals), (2, 4));
  assert_eq!((r.groups[1].subjects, r.groups[1].intervals), (1, 2));
  assert_eq!(r.groups[1].statistics.p25, None);
  // At t=2 all three are at risk, one fails. Only the return at t=9
  // takes the curve below one half.
  assert_eq!(r.total.statistics.p25, Some(2.));
  assert_eq!(r.total.statistics.p50, Some(9.));
  run(&mut s, "replace d=1 if t == 2");
  run(&mut s, "stcox");
  let state = s.state();
  let d = describe(&mut s);
  assert_eq!(d.summary.failure_count, 4);
  assert_eq!(d.per_subject.failures.maximum, 2.);
  assert_eq!(state, s.state());
  fail(&mut s, "stsum");
}
#[test]
fn errors_and_label_changes_do_not_mutate_a_retained_model() {
  let mut s = sample();
  run(&mut s, "regress t a");
  fail(&mut s, "stsum");
  fail(&mut s, "stdescribe");
  run(&mut s, "stset t, enter(a) fail(d)");
  fail(&mut s, "stsum, by(absent)");
  run(&mut s, "replace g=NULL if t == 2");
  fail(&mut s, "stsum, by(g)");
  run(&mut s, "replace d=0");
  let r = sum(&mut s, "stsum");
  assert_eq!(r.total.statistics.incidence_rate, 0.);
  assert!(r.total.statistics.p25.is_none());
  run(&mut s, "replace t=a");
  fail(&mut s, "stdes");
  fail(&mut s, "stsum");
}
