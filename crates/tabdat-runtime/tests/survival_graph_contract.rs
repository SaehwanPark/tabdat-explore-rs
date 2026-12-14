use tabdat_domain::{ExecutionResult, StsGraphResult};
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
fn graph(s: &mut Session, line: &str) -> StsGraphResult {
  let before = s.state();
  let sig = run(s, "datasignature");
  let ExecutionResult::StsGraph(r) = run(s, line) else {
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
  assert_eq!(s.state(), before);
  assert_eq!(run(s, "datasignature"), sig);
}
#[test]
fn grouped_counts_use_current_intervals_and_graphs_preserve_the_fitted_model() {
  let mut s = sample();
  run(&mut s, "stset t, fail(d) enter(a)");
  run(&mut s, "label variable t \"Last contact\"");
  run(&mut s, "stcox, kp");
  let r = graph(&mut s, "sts graph, gwood by(g) level(90)");
  assert!(r.path.is_none() && r.confidence);
  assert_eq!(r.format, "terminal");
  assert_eq!(r.xtitle, "Last contact");
  let ExecutionResult::StsList(expected) = run(&mut s, "sts list, by(g) level(90)") else {
    panic!()
  };
  assert_eq!(r.estimates, *expected);
  let x = include_str!("../../tabdat-stats/tests/fixtures/survival_table/input.csv")
    .lines()
    .skip(1)
    .map(|s| s.split(',').collect::<Vec<_>>())
    .collect::<Vec<_>>();
  for (i, key) in ["A", "B"].into_iter().enumerate() {
    assert_eq!(r.groups[i].label, format!("g = {key}"));
    for (&t, &n) in r.times.iter().zip(&r.groups[i].at_risk) {
      let count = x
        .iter()
        .filter(|v| {
          let a = v[0].parse::<f64>().unwrap();
          let b = v[1].parse::<f64>().unwrap();
          v[3] == key && (if t == 0. { a == 0. } else { a < t && b >= t })
        })
        .count();
      assert_eq!(n, count);
    }
  }
  let h = graph(&mut s, "sts graph, na ci");
  assert!(
    h.y_max
      > h.estimates.tables[0]
        .rows
        .last()
        .unwrap()
        .estimate
        .upper
        .unwrap()
  );
  run(&mut s, "predict m, martingale");
}
#[test]
fn late_origins_touching_records_and_unsupported_groups() {
  let mut s = sample();
  fail(&mut s, "sts graph");
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES (1,2,4,0),(1,4,8,1),(2,4,6,0),(3,3,4,1)) t(pid,a,t,d)""" into history"#,
  );
  run(&mut s, "stset t, enter(a) id(pid) failure(d)");
  let r = graph(&mut s, "sts graph, failure");
  assert_eq!(r.groups[0].origin, 2.);
  assert_eq!(r.times, [0., 2., 4., 6., 8.]);
  assert_eq!(r.groups[0].at_risk, [0, 0, 2, 2, 1]);
  assert!(!r.confidence);
  run(&mut s, "replace d=0");
  let h = graph(&mut s, "sts graph, cna");
  assert_eq!(h.y_max, 1.);
  fail(&mut s, "sts graph, by(a)");
  run(&mut s, "replace a=t");
  fail(&mut s, "sts graph");
  run(
    &mut s,
    r#"sql """SELECT i AS t FROM range(1,10) r(i)""" into many"#,
  );
  run(&mut s, "stset t");
  fail(&mut s, "sts graph, by(t)");
  run(&mut s, "sts list, by(t)");
}
