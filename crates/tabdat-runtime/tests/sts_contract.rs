use tabdat_domain::{CellValue, Command, ExecutionResult, StsCurve, StsListResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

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
fn fail(s: &mut Session, line: &str) -> RuntimeError {
  let state = s.state();
  let sig = run(s, "datasignature");
  let e = s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(state, s.state());
  assert_eq!(sig, run(s, "datasignature"));
  e
}
fn list(s: &mut Session, cmd: &str) -> StsListResult {
  let before = s.state();
  let ExecutionResult::StsList(r) = run(s, cmd) else {
    panic!()
  };
  assert_eq!(before, s.state());
  *r
}
fn rows(s: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(r) = run(s, "head 100") else {
    panic!()
  };
  r.rows
}
fn close(x: f64, y: f64) {
  assert!((x - y).abs() < 1e-12 * (1. + y.abs()), "{x} vs {y}");
}
fn compare(v: &CellValue, r: &str) {
  if r.is_empty() {
    assert_eq!(*v, CellValue::Null);
  } else {
    let CellValue::Float(x) = v else {
      panic!("{v:?}")
    };
    close(*x, r.parse().unwrap());
  }
}

#[test]
fn all_generated_fields_follow_group_and_exit_with_original_order_and_state() {
  let mut s = sample();
  run(&mut s, "label variable g \"group key\"");
  run(&mut s, "stset t, fail(d=1) enter(a)");
  run(&mut s, "stcox, kp");
  let before = s.state();
  let sig = run(&mut s, "datasignature");
  let a = list(&mut s, "sts list, by(g) level(90)");
  let h = list(&mut s, "sts list, by(g) na level(90)");
  let f = list(&mut s, "sts list, failure by(g) level(90)");
  assert_eq!(sig, run(&mut s, "datasignature"));
  assert_eq!(a.tables.len(), 2);
  assert_eq!(a.tables[0].group.as_deref(), Some("A"));
  assert_eq!(a.tables[1].group.as_deref(), Some("B"));
  assert_eq!(
    a.summary.sample.retained_indices,
    (0..20).collect::<Vec<_>>()
  );
  assert_eq!(h.curve, StsCurve::CumulativeHazard);
  assert_eq!(f.curve, StsCurve::Failure);
  let refs = include_str!("../../tabdat-stats/tests/fixtures/survival_table/reference.csv")
    .lines()
    .skip(1)
    .map(|l| l.split(',').collect::<Vec<_>>())
    .collect::<Vec<_>>();
  let mut n = 0;
  for (k, tab) in a.tables.iter().enumerate() {
    assert_eq!(tab.intervals, 10);
    for (j, row) in tab.rows.iter().enumerate() {
      let r = refs
        .iter()
        .find(|r| Some(r[0]) == tab.group.as_deref() && row.time == r[1].parse::<f64>().unwrap())
        .unwrap();
      assert_eq!(row.at_risk, r[2].parse::<usize>().unwrap());
      close(row.estimate.value, r[6].parse().unwrap());
      close(h.tables[k].rows[j].estimate.value, r[10].parse().unwrap());
      close(f.tables[k].rows[j].estimate.value, 1. - row.estimate.value);
      n += 1;
    }
  }
  assert_eq!(n, 11);
  let original = rows(&mut s);
  for (i, kind) in [
    "h", "s", "se(s)", "lb(s)", "ub(s)", "na", "se(na)", "lb(na)", "ub(na)", "f", "se(f)", "lb(f)",
    "ub(f)",
  ]
  .iter()
  .enumerate()
  {
    let ExecutionResult::StsGenerate(r) =
      run(&mut s, &format!("sts gen out{i} = {kind}, by(g) level(90)"))
    else {
      panic!()
    };
    assert_eq!(r.group_count, 2);
    assert_eq!(
      r.nonmissing,
      if matches!(i,2..=4|10..=12) { 18 } else { 20 }
    );
  }
  let generated = rows(&mut s);
  for (i, line) in include_str!("../../tabdat-stats/tests/fixtures/survival_table/input.csv")
    .lines()
    .skip(1)
    .enumerate()
  {
    let src = line.split(',').collect::<Vec<_>>();
    let x = &generated[i];
    assert_eq!(&x[..4], original[i].as_slice());
    let r = refs
      .iter()
      .find(|r| r[0] == src[3] && r[1] == src[1])
      .unwrap();
    for (cell, y) in x[4..13].iter().zip(&r[5..]) {
      compare(cell, y);
    }
    compare(&x[14], r[7]);
    for (col, j) in [(13, 6), (15, 9), (16, 8)] {
      if r[j].is_empty() {
        assert_eq!(x[col], CellValue::Null);
      } else {
        compare(&x[col], &(1. - r[j].parse::<f64>().unwrap()).to_string());
      }
    }
  }
  assert_eq!(before.estimation, s.state().estimation);
  assert_eq!(before.survival, s.state().survival);
  assert_eq!(before.labels, s.state().labels);
  run(&mut s, "predict still_fitted, martingale");
}

#[test]
fn adjacent_records_are_continuations_and_curves_are_unconditional() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES
   ('x',2,5,1,'A'),('x',0,2,0,'A'),('z',0,2,1,'B'),('q',2,3,0,'A'),
   ('u',NULL,1,2,NULL),('v',2,3,NULL,NULL)) r(pid,a,t,d,g)""" into split_data"#,
  );
  run(&mut s, "stset t, fail(d) enter(a) id(pid)");
  let l = list(&mut s, "sts list");
  assert_eq!(l.summary.sample.dropped_observations, 2);
  let r = &l.tables[0].rows;
  assert_eq!(
    (r[0].at_risk, r[0].failures, r[0].censored, r[0].continued),
    (2, 1, 0, 1)
  );
  assert_eq!(r[1].at_risk, 2);
  assert_eq!(r[1].hazard_increment, 0.);
  assert_eq!(r[2].estimate.value, 0.);
  run(&mut s, "sts gen k = s");
  run(&mut s, "sts gen group_k = s, by(g)");
  run(&mut s, "sts gen score = h");
  let v = rows(&mut s);
  assert_eq!(v[0][5], CellValue::Float(0.));
  assert_eq!(v[3][5], CellValue::Float(0.5));
  assert_eq!(v[3][6], CellValue::Float(1.));
  assert_eq!(v[3][7], CellValue::Float(0.));
  assert!(
    v[4..]
      .iter()
      .all(|r| r[5..].iter().all(|x| *x == CellValue::Null))
  );
  run(&mut s, "use split_data");
  assert_eq!(rows(&mut s), v);
}

#[test]
fn changed_histories_and_invalid_targets_preserve_model_and_existing_data() {
  let mut s = sample();
  run(&mut s, "regress t a");
  fail(&mut s, "sts list");
  run(&mut s, "stset t, fail(d) enter(a)");
  for line in [
    "sts gen T = s",
    "sts gen d = h",
    "sts list, by(unknown)",
    "sts gen y = f, by(unknown)",
  ] {
    fail(&mut s, line);
  }
  let mut c = parse_command("sts gen col = f").unwrap();
  let Command::Sts { ref mut command } = c else {
    panic!()
  };
  command.level = "nan".into();
  let state = s.state();
  assert!(matches!(s.execute(c), Err(RuntimeError::StsFailed(_))));
  assert_eq!(state, s.state());
  run(&mut s, "replace g = NULL if t == 4");
  fail(&mut s, "sts gen field = s, by(g)");
  run(&mut s, "replace t = a if t == 2");
  fail(&mut s, "sts list");
  fail(&mut s, "sts gen field = s");
  run(&mut s, "stset, clear");
  fail(&mut s, "sts gen field = na");
}

#[test]
fn grouped_curves_check_history_and_use_exact_wide_labels() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,('9007199254740992.00000000000000000'||g)::DECIMAL(38,18) AS keyvar
   FROM (VALUES (1,0,1,0,1),(1,1,3,1,2),(2,0,3,1,2)) x(pid,a,t,d,g)""" into subjects"#,
  );
  run(&mut s, "stset t, fail(d) enter(a) id(pid)");
  assert!(
    fail(&mut s, "sts list, by(keyvar)")
      .to_string()
      .contains("constant")
  );
  fail(&mut s, "sts gen e = f, by(keyvar)");
  run(&mut s, "stset t, fail(d) enter(a)");
  let r = list(&mut s, "sts list, by(keyvar)");
  assert_eq!(r.tables.len(), 2);
  assert_ne!(r.tables[0].group, r.tables[1].group);
  assert_eq!(r.tables[0].rows[0].estimate.value, 1.);
  run(&mut s, "stset t, fail(d) enter(a) id(pid)");
  run(&mut s, "replace d = 1");
  run(&mut s, "stcox");
  assert!(
    fail(&mut s, "sts list")
      .to_string()
      .contains("after a subject's failure")
  );
  fail(&mut s, "sts gen s = s");
}
