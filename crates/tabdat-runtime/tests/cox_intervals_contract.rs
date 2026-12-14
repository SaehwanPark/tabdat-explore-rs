use tabdat_domain::{CellValue, Command, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

const CMD: &str = "stcox stop x z, failure(event) enter(start) cluster(id) kp";

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/cox_intervals/observations.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
fn check(x: f64, y: f64) {
  assert!((x - y).abs() < 1e-9 * (1. + y.abs()), "{x} vs {y}");
}
fn fail(s: &mut Session, line: &str) {
  let state = s.state();
  let before = run(s, "datasignature");
  s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(s.state(), state);
  assert_eq!(before, run(s, "datasignature"));
}
fn values(s: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(h) = run(s, "head 100") else {
    panic!()
  };
  h.rows
}
fn number(c: &CellValue) -> f64 {
  let CellValue::Float(v) = c else {
    panic!("{c:?}")
  };
  *v
}

#[test]
fn cluster_inference_and_all_current_predictions_follow_retained_risks() {
  let mut s = sample();
  run(&mut s, "label variable start \"First day\"");
  let ExecutionResult::Cox(r) = run(&mut s, CMD) else {
    panic!()
  };
  assert_eq!(r.cluster_count, Some(36));
  assert_eq!(r.entry_variable.as_deref(), Some("start"));
  assert_eq!(r.cluster_variable.as_deref(), Some("id"));
  assert_eq!(
    r.sample.as_ref().unwrap().retained_indices,
    (0..72).collect::<Vec<_>>()
  );
  let model = s.state();
  run(&mut s, "drop id");
  for (name, kind) in [
    ("raw", "xb"),
    ("h", "cumhaz"),
    ("s", "survival"),
    ("sk", "kpsurvival"),
    ("j", "hazjump"),
    ("m", "martingale"),
  ] {
    run(&mut s, &format!("predict {name}, {kind}"));
  }
  let reference = include_str!("../../tabdat-stats/tests/fixtures/cox_intervals/predictions.csv");
  let rows = values(&mut s);
  assert_eq!(rows.len(), 72);
  let mut fields = 0;
  for (row, line) in rows.iter().zip(reference.lines().skip(1)) {
    for (value, text) in row[5..].iter().zip(line.split(',').skip(1)) {
      check(number(value), text.parse().unwrap());
      fields += 1;
    }
  }
  assert_eq!(fields, 432);
  assert_eq!(s.state().labels, model.labels);
  assert_eq!(s.state().estimation, model.estimation);
  run(&mut s, "replace event = 2 if x > 0");
  fail(&mut s, "predict invalid, martingale");
  run(&mut s, "drop event");
  run(&mut s, "predict again, cumhaz");
  fail(&mut s, "predict no_event, martingale");
  run(&mut s, "replace start = stop if x > 0");
  fail(&mut s, "predict invalid, survival");
  run(&mut s, "drop start");
  fail(&mut s, "predict no_entry, cumhaz");
  run(&mut s, "predict jump, hazjump");
  run(&mut s, "drop stop");
  run(&mut s, "predict index_only, xb");
  assert_eq!(s.state().estimation, model.estimation);
}

#[test]
fn exact_cluster_labels_and_joint_eligibility_precede_support_checks() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,
   CASE WHEN id = 1 THEN NULL WHEN id < 19 THEN '9007199254740992.000000000000000001'::DECIMAL(38,18)
   ELSE '9007199254740992.000000000000000002'::DECIMAL(38,18) END AS g,
   CASE WHEN id = 1 THEN stop WHEN id = 2 THEN NULL ELSE start END AS a,
   CASE WHEN id IN (1,2) THEN 2 ELSE event END AS d FROM active""" into prepared"#,
  );
  let ExecutionResult::Cox(r) = run(&mut s, "stcox stop x z, failure(d) enter(a) cluster(g)")
  else {
    panic!()
  };
  assert_eq!(r.observation_count, 68);
  let exp = include_str!("../../tabdat-stats/tests/fixtures/cox_intervals/observations.csv")
    .lines()
    .skip(1)
    .enumerate()
    .filter_map(|(i, l)| (l.split(',').nth(3).unwrap().parse::<usize>().unwrap() > 2).then_some(i))
    .collect::<Vec<_>>();
  assert_eq!(r.sample.as_ref().unwrap().retained_indices, exp);
  assert_eq!(r.cluster_count, Some(2));
  assert_eq!(
    r.omnibus_wald.unavailable_reason.as_deref(),
    Some("insufficient_cluster_rank")
  );
  fail(&mut s, "predict h, cumhaz");
  run(&mut s, "replace a = 0 if id == 1");
  run(&mut s, "predict h, cumhaz");
  let rows = values(&mut s);
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.last() == Some(&CellValue::Null))
      .count(),
    2
  );
}

#[test]
fn failed_fit_clears_stale_inference_and_invalid_predictions_are_atomic() {
  let mut s = sample();
  run(&mut s, "generate singleton = 1");
  run(&mut s, "label variable stop \"Last\"");
  let mut injected = parse_command(CMD).unwrap();
  let Command::Stcox { command } = &mut injected else {
    panic!()
  };
  command.robust = true;
  for cmd in [
    injected,
    parse_command("stcox stop x, failure(event) enter(absent)").unwrap(),
    parse_command("stcox stop x, failure(event) enter(start) cluster(singleton)").unwrap(),
    parse_command("stcox stop x, failure(event) cluster(absent)").unwrap(),
    parse_command("stcox stop x, failure(event) enter(x)").unwrap(),
  ] {
    run(&mut s, CMD);
    let before = s.state();
    let signature = run(&mut s, "datasignature");
    assert!(matches!(s.execute(cmd), Err(RuntimeError::StcoxFailed(_))));
    assert!(s.state().estimation.is_none());
    assert_eq!(before.labels, s.state().labels);
    assert_eq!(signature, run(&mut s, "datasignature"));
    fail(&mut s, "predict stale, martingale");
  }
  run(
    &mut s,
    "stcox stop, failure(event) enter(start) cluster(id)",
  );
  fail(&mut s, "predict invalid, cumhaz interval");
  run(&mut s, "stcox stop, failure(event) enter(start) kp");
  run(&mut s, "generate collision_lower=1");
  fail(&mut s, "predict collision, kpsurvival interval");
  run(&mut s, "replace start = stop if x > 0");
  fail(&mut s, "predict invalid, kpsurvival interval");
}

#[test]
fn pure_baseline_conditional_limits_and_missing_time_handling() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES (0,1,1),(1,2,1),(1,2,0),(1,3,0),(2,4,1),(NULL,3,1),(2,3,NULL)) t(a,t,d)""" into simple"#,
  );
  run(&mut s, "stcox t, failure(d) enter(a) kp");
  run(&mut s, "predict k, kpsurvival interval level(90)");
  run(&mut s, "predict h, cumhaz se");
  run(&mut s, "predict m, martingale");
  let rows = values(&mut s);
  assert_eq!(rows.len(), 7);
  assert_eq!(
    &rows[0][3..6],
    &[CellValue::Float(0.), CellValue::Null, CellValue::Null]
  );
  let z = 1.6448536269514722;
  let half = z / 6_f64.sqrt() / 1.5_f64.ln();
  for i in [1, 2, 3] {
    check(number(&rows[i][3]), 2. / 3.);
    check(number(&rows[i][4]), (-1.5_f64.ln() * half.exp()).exp());
    check(number(&rows[i][5]), (-1.5_f64.ln() * (-half).exp()).exp());
    check(number(&rows[i][6]), 1. / 3.);
  }
  assert!(rows[5][3..].iter().all(|c| *c == CellValue::Null));
  assert_eq!(rows[6][3], CellValue::Float(1.));
  assert_eq!(rows[6][7], CellValue::Null);
}

#[test]
fn ph_diagnostics_survive_data_edits_without_publishing_the_fit_cache() {
  let mut s = sample();
  run(&mut s, "stset stop, failure(event) enter(start)");
  let ExecutionResult::Cox(r) = run(&mut s, "stcox x z, kp hr") else {
    panic!()
  };
  assert!(r.ph_diagnostics.is_none());
  let state = s.state();
  let signature = run(&mut s, "datasignature");
  let global = run(&mut s, "estat phtest");
  let ExecutionResult::CoxPhTest(g) = &global else {
    panic!()
  };
  assert!(g.terms.is_empty());
  check(g.statistic, 0.788_355_062_787_375_9);
  let detailed = run(&mut s, "estat phtest, rank detail");
  let ExecutionResult::CoxPhTest(d) = &detailed else {
    panic!()
  };
  assert_eq!(d.terms.len(), 2);
  check(d.p_value, 0.7263117438969976);
  assert_eq!(state, s.state());
  assert_eq!(signature, run(&mut s, "datasignature"));
  run(&mut s, "replace start = 99");
  run(&mut s, "drop stop event z");
  assert_eq!(global, run(&mut s, "estat phtest"));
  assert_eq!(detailed, run(&mut s, "estat phtest, detail rank"));
  assert_eq!(s.state().estimation, state.estimation);
}
#[test]
fn ph_tests_require_model_information_and_an_identified_time_interaction() {
  let mut s = sample();
  fail(&mut s, "estat phtest");
  for line in [
    "regress stop x",
    CMD,
    "stcox stop x, failure(event) robust",
    "stcox stop, failure(event)",
  ] {
    run(&mut s, line);
    fail(&mut s, "estat phtest, detail km");
  }
  run(&mut s, "replace stop = 1");
  run(&mut s, "stcox stop x, failure(event)");
  fail(&mut s, "estat phtest, log");
  run(&mut s, "predict original, xb");
}

#[test]
fn stratified_intervals_preserve_keys_and_individual_rows_across_predictions() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,(id+start)%2 AS g FROM active""" into prepared"#,
  );
  run(&mut s, "label variable start \"Risk begins\"");
  run(&mut s, "stset stop, failure(event) enter(start)");
  let ExecutionResult::Cox(fit) = run(&mut s, "stcox x z, strata(g) cluster(id) kp hr") else {
    panic!()
  };
  let strata = fit.strata.as_ref().unwrap();
  assert_eq!(strata.variable, "g");
  assert_eq!(strata.levels.len(), 2);
  assert_eq!(fit.cluster_count, Some(36));
  check(fit.omnibus_wald.statistic.unwrap(), 1.611_522_525_500_364_2);
  let saved = s.state();
  run(&mut s, "drop id");
  for (name, kind) in [
    ("index", "xb"),
    ("h", "cumhaz"),
    ("surv", "survival"),
    ("product", "kpsurvival"),
    ("j", "hazjump"),
    ("m", "martingale"),
  ] {
    run(&mut s, &format!("predict {name}, {kind}"));
  }
  let reference = include_str!("../../tabdat-stats/tests/fixtures/cox_intervals/strata/points.csv");
  let mut checked = 0;
  for (row, line) in values(&mut s).iter().zip(reference.lines().skip(1)) {
    for (cell, text) in row[6..].iter().zip(line.split(',').skip(2)) {
      check(number(cell), text.parse().unwrap());
      checked += 1;
    }
  }
  assert_eq!(checked, 432);
  assert_eq!(saved.labels, s.state().labels);
  assert_eq!(saved.estimation, s.state().estimation);
  run(&mut s, "replace g = 9 if x > 0");
  for mode in ["hazjump", "cumhaz", "survival", "kpsurvival", "martingale"] {
    fail(&mut s, &format!("predict bad, {mode}"));
  }
  run(&mut s, "drop g");
  run(&mut s, "predict index2, xb");
  fail(&mut s, "predict missing, survival");
  run(&mut s, "lincom x + z, hr");
  assert_eq!(saved.estimation, s.state().estimation);
}

#[test]
fn stratum_membership_precedes_support_and_preserves_adjacent_decimal_labels() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,
    CASE WHEN id=1 THEN NULL WHEN id<19 THEN '9007199254740992.000000000000000001'::DECIMAL(38,18)
    ELSE '9007199254740992.000000000000000002'::DECIMAL(38,18) END AS g,
    CASE WHEN id=2 THEN NULL ELSE id END AS unit,
    CASE WHEN id IN (1,2) THEN 2 ELSE event END AS d FROM active""" into keyed"#,
  );
  let ExecutionResult::Cox(fit) = run(
    &mut s,
    "stcox stop x z, failure(d) enter(start) strata(g) cluster(unit)",
  ) else {
    panic!()
  };
  let strata = fit.strata.as_ref().unwrap();
  assert_eq!(strata.levels.len(), 2);
  for (i, level) in strata.levels.iter().enumerate() {
    assert_eq!(
      level.key,
      format!("900719925474099200000000000000000{}e-18", i + 1)
    );
    assert_eq!(level.observation_count, [32, 36][i]);
    let expected = include_str!("../../tabdat-stats/tests/fixtures/cox_intervals/observations.csv")
      .lines()
      .skip(1)
      .enumerate()
      .filter_map(|(j, line)| {
        let id = line.split(',').nth(3).unwrap().parse::<usize>().unwrap();
        (id > 2 && usize::from(id >= 19) == i).then_some(j)
      })
      .collect::<Vec<_>>();
    assert_eq!(level.retained_indices, expected);
  }
  assert_eq!(fit.cluster_count, Some(34));
  assert_eq!(fit.observation_count, 68);
  run(&mut s, "predict h, cumhaz");
  assert_eq!(
    values(&mut s)
      .iter()
      .filter(|r| r.last() == Some(&CellValue::Null))
      .count(),
    2
  );
  fail(&mut s, "predict invalid, martingale");
  run(&mut s, "replace d = 0 if id == 2");
  run(&mut s, "predict m, martingale");
  fail(&mut s, "predict kp, kpsurvival");
}

#[test]
fn current_key_selects_local_baseline_and_intervals_atomically() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES
    (1,1,'a'),(1,0,'a'),(2,1,'a'),(1,1,'b'),(2,1,'b'),(3,0,'c'),(1,0,NULL)) t(t,d,g)""" into simple"#,
  );
  run(&mut s, "stset t, failure(d)");
  run(&mut s, "stcox, strata(g) kp");
  run(&mut s, "predict product, kpsurvival interval");
  run(&mut s, "predict se, cumhaz se");
  let rows = values(&mut s);
  check(number(&rows[0][3]), 2. / 3.);
  check(number(&rows[3][3]), 0.5);
  check(number(&rows[5][3]), 1.);
  check(number(&rows[0][6]), 1. / 3.);
  check(number(&rows[3][6]), 0.5);
  check(number(&rows[5][6]), 0.);
  assert_eq!(
    &rows[2][3..6],
    &[CellValue::Float(0.), CellValue::Null, CellValue::Null]
  );
  assert!(rows[6][3..].iter().all(|c| *c == CellValue::Null));
  run(&mut s, "replace g = \"b\" if d == 0");
  run(&mut s, "predict updated, survival interval");
  check(number(&values(&mut s)[1][7]), (-0.5_f64).exp());
  run(&mut s, "replace g = \"other\" if t == 3");
  fail(&mut s, "predict stale, cumhaz interval");
  fail(&mut s, "predict stale, kpsurvival se");
  run(&mut s, "drop g");
  run(&mut s, "generate g = 1");
  fail(&mut s, "predict wrong_type, cumhaz");
}

#[test]
fn invalid_stratifications_clear_only_the_failed_fit() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, (id%2=0) AS g, 'z'::BLOB AS bytes FROM active""" into keys"#,
  );
  run(&mut s, "stset stop, enter(start)");
  for name in ["absent", "x", "stop", "start", "bytes"] {
    run(&mut s, "stcox x, strata(g)");
    let sig = run(&mut s, "datasignature");
    let state = s.state();
    assert!(parse_command("stcox x, strata(g g)").is_err());
    assert_eq!(state, s.state());
    let err = s
      .execute(parse_command(&format!("stcox x, strata({name})")).unwrap())
      .unwrap_err();
    assert!(matches!(err, RuntimeError::StcoxFailed(_)), "{err}");
    assert!(s.state().estimation.is_none());
    assert_eq!(sig, run(&mut s, "datasignature"));
  }
}

#[test]
fn efron_current_martingales_change_with_the_event_but_full_curves_do_not() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (VALUES (1,1),(1,1),(1,0),(2,1),(3,1)) t(t,d)""" into sample"#,
  );
  let ExecutionResult::Cox(fit) = run(&mut s, "stcox t, failure(d) efron kp") else {
    panic!()
  };
  assert_eq!(fit.ties, tabdat_stats::CoxTies::Efron);
  let saved = s.state().estimation;
  run(&mut s, "predict h, cumhaz interval");
  run(&mut s, "predict m, martingale");
  run(&mut s, "predict hazardse, cumhaz se");
  run(&mut s, "predict k, kpsurvival");
  run(&mut s, "replace d = 0 if t == 1");
  run(&mut s, "predict m2, martingale");
  run(&mut s, "drop d");
  run(&mut s, "predict h2, cumhaz");
  let rows = values(&mut s);
  assert_eq!(rows.len(), 5);
  for (i, row) in rows.iter().enumerate().take(3) {
    check(number(&row[1]), 0.45);
    check(number(&row[4]), if i < 2 { 0.675 } else { -0.45 });
    check(number(&row[5]), (0.04_f64 + 0.0625).sqrt());
    check(number(&row[6]), 0.6);
    check(number(&row[7]), -0.45);
    check(number(&row[8]), 0.45);
  }
  fail(&mut s, "predict invalid, martingale");
  assert_eq!(s.state().estimation, saved);
}

#[test]
fn efron_after_stset_uses_fractional_exposure_only_at_the_interval_exit() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,(id+start)%2 AS g FROM active""" into strata"#,
  );
  run(&mut s, "stset stop, failure(event) enter(start)");
  run(&mut s, "stcox x z, strata(g) efron kp");
  let ExecutionResult::CoxPhTest(checks) = run(&mut s, "estat phtest, km detail") else {
    panic!()
  };
  assert_eq!(checks.ties, tabdat_stats::CoxTies::Efron);
  check(checks.statistic, 1.534_754_594_976_376);
  run(&mut s, "predict m, martingale");
  run(&mut s, "predict h, cumhaz");
  let reference = include_str!("../../tabdat-stats/tests/fixtures/cox_intervals/efron/points.csv");
  let mut count = 0;
  for (row, line) in values(&mut s).iter().zip(reference.lines().skip(1)) {
    let cells = line.split(',').collect::<Vec<_>>();
    check(number(&row[7]), cells[7].parse().unwrap());
    check(number(&row[8]), cells[3].parse().unwrap());
    count += 1;
  }
  assert_eq!(count, 72);
  run(&mut s, "replace start = stop if x > 0");
  fail(&mut s, "predict bad, martingale");
}

#[test]
fn exactp_retains_conditional_inference_and_predicts_breslow_exposure() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,(id+start)%2 AS g FROM active""" into strata"#,
  );
  run(&mut s, "stset stop, failure(event) enter(start)");
  let ExecutionResult::Cox(fit) = run(&mut s, "stcox x z, exactp strata(g) kp hr") else {
    panic!()
  };
  assert_eq!(fit.ties, tabdat_stats::CoxTies::Exactp);
  assert!(fit.hazard_ratios.is_some() && fit.ph_diagnostics.is_none());
  let saved = s.state().estimation;
  assert!(parse_command("stcox x z, exactp robust").is_err());
  let ExecutionResult::CoxPhTest(ph) = run(&mut s, "estat phtest, km detail") else {
    panic!()
  };
  assert_eq!(ph.ties, fit.ties);
  check(ph.statistic, 1.609_994_660_817_609);
  let ExecutionResult::HazardContrast(h) = run(&mut s, "lincom x, hr") else {
    panic!()
  };
  assert!(h.conditional_on_failure_count && !h.conditional_on_frailty);
  check(
    h.hazard_ratio.value.unwrap(),
    fit.coefficients[0].value.exp(),
  );
  run(&mut s, "predict h, cumhaz");
  run(&mut s, "predict m, martingale");
  let reference = include_str!("../../tabdat-stats/tests/fixtures/cox_intervals/exactp/points.csv");
  let rows = values(&mut s);
  assert_eq!(rows.len(), 72);
  for (row, line) in rows.iter().zip(reference.lines().skip(1)) {
    let cells = line.split(',').collect::<Vec<_>>();
    check(number(&row[7]), cells[3].parse().unwrap());
    check(number(&row[8]), cells[7].parse().unwrap());
  }
  fail(&mut s, "predict h, martingale");
  assert_eq!(s.state().estimation, saved);
  let before = run(&mut s, "datasignature");
  let Command::Stcox { mut command } =
    parse_command("stcox stop x, failure(event) exactp").unwrap()
  else {
    panic!()
  };
  command.efron = true;
  assert!(s.execute(Command::Stcox { command }).is_err());
  assert!(s.state().estimation.is_none());
  assert_eq!(before, run(&mut s, "datasignature"));
  run(&mut s, "stcox x z, strata(g) exactp");
}
