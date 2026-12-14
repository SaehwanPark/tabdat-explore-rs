use tabdat_domain::{CellValue, Command, ExecutionResult, StsetCommand, SurvivalSummary};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

const SET: &str = "stset stop, fail(event=1) enter(start) id(id)";
const FILE: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../tabdat-stats/tests/fixtures/cox_intervals/observations.csv"
);

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  run(&mut s, &format!("use \"{FILE}\""));
  s
}
fn summary(s: &mut Session, line: &str) -> SurvivalSummary {
  let ExecutionResult::Stset(r) = run(s, line) else {
    panic!()
  };
  assert_eq!(r.declaration, s.state().survival);
  r.summary.unwrap()
}
fn fail(s: &mut Session, line: &str) -> RuntimeError {
  let state = s.state();
  let before = run(s, "datasignature");
  let error = s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(s.state(), state);
  assert_eq!(before, run(s, "datasignature"));
  error
}
fn failed_fit(s: &mut Session, line: &str) {
  let mut state = s.state();
  assert!(state.estimation.take().is_some());
  let before = run(s, "datasignature");
  s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(s.state(), state);
  assert_eq!(before, run(s, "datasignature"));
  fail(s, "predict stale, xb");
}

#[test]
fn shuffled_histories_and_current_model_sample_match_explicit_fits() {
  let mut s = sample();
  run(&mut s, "label variable id \"Subject\"");
  run(&mut s, "regress x z");
  let before = s.state();
  let sig = run(&mut s, "datasignature");
  let a = summary(&mut s, SET);
  assert_eq!(sig, run(&mut s, "datasignature"));
  assert_eq!(
    (
      a.observation_count,
      a.subject_count,
      a.multiple_record_subjects,
      a.gap_count
    ),
    (72, 36, 36, 0)
  );
  assert_eq!(
    (a.failure_count, a.distinct_failure_times, a.time_at_risk),
    (30, 12, 188.)
  );
  assert_eq!(a.sample.retained_indices, (0..72).collect::<Vec<_>>());
  assert_eq!(a, summary(&mut s, "stset"));
  assert_eq!(s.state().labels, before.labels);
  assert_eq!(s.state().estimation, before.estimation);
  let ExecutionResult::Status(status) = run(&mut s, "status") else {
    panic!()
  };
  assert_eq!(status.survival_metadata, s.state().survival);
  for (explicit, declared) in [
    ("stcox stop, failure(event) enter(start) kp", "stcox, kp"),
    (
      "stcox stop x z, failure(event) enter(start) cluster(id) kp",
      "stcox x z, cluster(id) kp",
    ),
    ("stcox stop x z, failure(event) enter(start)", "stcox x z"),
  ] {
    assert_eq!(run(&mut s, explicit), run(&mut s, declared));
  }
  run(&mut s, "replace x = NULL if id == 1");
  assert_eq!(summary(&mut s, "stset"), a);
  let ExecutionResult::Cox(fit) = run(&mut s, "stcox x z, robust") else {
    panic!()
  };
  assert_eq!(fit.observation_count, 70);
  assert_eq!(fit.cluster_count, None);
  failed_fit(&mut s, "streg x, dist(weibull)");
}

#[test]
fn validate_complete_histories_before_commit_with_exact_keys_and_binary_codes() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, ('9007199254740992.00000000000000000' || pid)::DECIMAL(38,18) AS subject,
 '1.000000000000000001'::DECIMAL(38,18) AS bad_code FROM (VALUES
 (1,4,7,1),(1,0,2,1),(2,0,3,0),(1,2,3,0),(NULL,0,NULL,2),(NULL,0,3,NULL)) t(pid,a,t,d)""" into histories"#,
  );
  let r = summary(&mut s, "stset t, enter(a) id(subject) failure(d)");
  assert_eq!(
    (
      r.subject_count,
      r.multiple_record_subjects,
      r.gap_count,
      r.failure_count
    ),
    (2, 1, 1, 2)
  );
  assert_eq!(
    (r.earliest_entry, r.latest_exit, r.time_at_risk),
    (0., 7., 9.)
  );
  assert_eq!(r.sample.retained_indices, [0, 1, 2, 3]);
  assert_eq!(r.sample.dropped_observations, 2);
  run(&mut s, "stcox");
  for line in [
    "stset t, fail(bad_code)",
    "stset unknown",
    "stset t, id(subject)",
    "stset t, failure(d) enter(a) id(missing)",
  ] {
    assert!(matches!(fail(&mut s, line), RuntimeError::StsetFailed(_)));
  }
  let mut command = parse_command("stset t, id(subject)").unwrap();
  let Command::Stset {
    command: StsetCommand::Set { declaration },
  } = &mut command
  else {
    panic!()
  };
  declaration.id_variable = Some("t".into());
  let before = s.state();
  assert!(matches!(
    s.execute(command),
    Err(RuntimeError::StsetFailed(_))
  ));
  assert_eq!(s.state(), before);
  run(&mut s, "replace a = 1 if a == 2");
  assert!(fail(&mut s, "stset").to_string().contains("overlapping"));
  failed_fit(&mut s, "stcox");
  // A complete explicit fit ignores the invalid declaration.
  run(&mut s, "stcox t, failure(d)");
  run(&mut s, "replace a = 2 if a == 1");
  run(&mut s, "replace subject = NULL if t == 7");
  assert!(fail(&mut s, "stset").to_string().contains("nonmissing"));
}

#[test]
fn all_exits_use_a_literal_on_fit_and_on_later_martingale_prediction() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,0 AS "(all exits)",1 AS yes FROM active""" into spells"#,
  );
  let r = summary(&mut s, "stset stop");
  assert_eq!((r.subject_count, r.failure_count), (72, 72));
  let ExecutionResult::Cox(mut expected) = run(&mut s, "stcox stop, failure(yes) kp") else {
    panic!()
  };
  expected.all_failures = true;
  expected.failure_variable = "(all exits)".into();
  assert_eq!(run(&mut s, "stcox, kp"), ExecutionResult::Cox(expected));
  run(&mut s, "stset, clear");
  run(&mut s, "drop yes");
  run(&mut s, "predict m, martingale");
  run(&mut s, "predict h, cumhaz");
  let ExecutionResult::Head(rows) = run(&mut s, "head 100") else {
    panic!()
  };
  assert_eq!(rows.rows.len(), 72);
  for row in rows.rows {
    let [.., CellValue::Float(m), CellValue::Float(h)] = row.as_slice() else {
      panic!()
    };
    assert_eq!(*m, 1. - h);
  }
  failed_fit(&mut s, "stcox");
}

#[test]
fn spell_declarations_reuse_established_parametric_paths() {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/duration_exponential/input.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  run(&mut s, "stset spell, fail(censor1)");
  for dist in ["weibull", "gompertz"] {
    let a = run(
      &mut s,
      &format!("streg spell logwage tenure, failure(censor1) dist({dist}) robust"),
    );
    let b = run(
      &mut s,
      &format!("streg logwage tenure, dist({dist}) robust"),
    );
    assert_eq!(a, b);
  }
  run(&mut s, "stset spell");
  let ExecutionResult::Weibull(w) = run(&mut s, "streg logwage tenure, dist(weibull)") else {
    panic!()
  };
  assert!(w.all_failures);
  assert_eq!(w.observation_count, w.failure_count);
  run(&mut s, "stset, clear");
  failed_fit(&mut s, "streg logwage tenure, dist(weibull)");
}

#[test]
fn table_settings_follow_rename_projection_and_replacement() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM active""" into first_sample"#,
  );
  run(&mut s, SET);
  for line in [
    "rename id subject",
    "rename stop t",
    "rename start a",
    "rename event d",
    "sort t",
    "drop z",
  ] {
    run(&mut s, line);
  }
  let first = summary(&mut s, "stset");
  let roles = s.state().survival.unwrap();
  assert_eq!(
    roles.columns().collect::<Vec<_>>(),
    ["t", "d", "a", "subject"]
  );
  run(
    &mut s,
    r#"sql """SELECT * FROM active""" into second_sample"#,
  );
  assert!(s.state().survival.is_none());
  run(&mut s, "stset t");
  assert_eq!(s.state().named_survival.len(), 2);
  run(&mut s, "use first_sample");
  assert_eq!(summary(&mut s, "stset"), first);
  run(&mut s, "keep t d a x");
  assert!(s.state().survival.is_none());
  run(&mut s, "use second_sample");
  assert_eq!(summary(&mut s, "stset").failure_count, 72);
  run(&mut s, "stset, clear");
  assert!(s.state().survival.is_none() && s.state().named_survival.is_empty());
  let mut s = sample();
  run(&mut s, SET);
  run(&mut s, &format!("use \"{FILE}\""));
  assert!(s.state().survival.is_none());
}

#[test]
fn nonfinite_values_zero_failures_and_history_bounds() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES ('a',1.,0),('b','inf'::DOUBLE,2),('c','nan'::DOUBLE,1)) x(k,t,d)""" into spells"#,
  );
  let a = summary(&mut s, "stset t, id(k) failure(d)");
  assert_eq!(
    (
      a.observation_count,
      a.failure_count,
      a.sample.dropped_observations
    ),
    (1, 0, 2)
  );
  fail(&mut s, "stset k");
  assert!(matches!(
    fail(&mut s, "stcox"),
    RuntimeError::StcoxFailed(_)
  ));
  run(&mut s, "replace t = 0");
  fail(&mut s, "stset t");
  run(
    &mut s,
    r#"sql """SELECT i+1 AS t FROM range(10001) r(i)""" into too_many"#,
  );
  assert!(fail(&mut s, "stset t").to_string().contains("10000"));
  run(&mut s, "keep if t <= 10000");
  assert_eq!(summary(&mut s, "stset t").subject_count, 10000);
  run(&mut s, "replace t = NULL");
  fail(&mut s, "stset");
}
