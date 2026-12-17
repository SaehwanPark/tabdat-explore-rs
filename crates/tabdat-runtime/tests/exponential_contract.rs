use tabdat_domain::{EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;
fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line} {e}")))
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn sample() -> Session {
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/exponential/input.csv"
  );
  let mut s = Session::new();
  run(&mut s, &format!("use \"{path}\""));
  s
}
fn fail(s: &mut Session, line: &str, fit: bool) {
  let mut state = s.state();
  let before = run(s, "datasignature");
  assert!(s.execute(parse_command(line).unwrap()).is_err(), "{line}");
  if fit {
    state.estimation = None;
  }
  assert_eq!(state, s.state(), "{line}");
  assert_eq!(before, run(s, "datasignature"));
}
#[test]
fn declarations_reproduce_explicit_fits_and_preserve_duration_state() {
  let mut s = sample();
  run(&mut s, "stset t, fail(event)");
  for suffix in ["", " robust", " cluster(site)", " noconstant cluster(site)"] {
    let task = format!("dist(exponential){suffix}");
    let a = run(&mut s, &format!("streg t x z, failure(event) {task}"));
    let b = run(&mut s, &format!("streg x z, nohr {task}"));
    assert_eq!(a, b);
    let ExecutionResult::Exponential(r) = a else {
      panic!()
    };
    assert_eq!(
      r.cluster.as_ref().map(|v| v.group_count),
      suffix.contains("cluster").then_some(12)
    );
    assert_eq!(
      s.state().estimation,
      Some(EstimationState::ExponentialFit(r))
    );
  }
  for bad in [
    "predict a, n",
    "predict a, xb se",
    "predict x, survival",
    "predict a, cumhaz interval",
  ] {
    fail(&mut s, bad, false);
  }
  run(&mut s, "drop event");
  run(&mut s, "replace t = 0");
  run(&mut s, "predict c, cumhaz");
  run(&mut s, "predict s, survival");
  run(
    &mut s,
    r#"sql """SELECT CASE WHEN min(s)=1 AND max(s)=1 AND min(c)=0 AND max(c)=0 THEN 1 ELSE error('time zero') END FROM active""""#,
  );
  run(&mut s, "replace t = -1");
  fail(&mut s, "predict other, cumhaz", false);
  run(&mut s, "drop t");
  run(&mut s, "predict index_now, xb");
  run(&mut s, "predict rate, hazard");
  fail(&mut s, "predict need_time, survival", false);
}
#[test]
fn sample_eligibility_uses_exact_event_and_cluster_and_failure_clears_the_fit() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, CASE WHEN t=4.75 THEN NULL ELSE site END AS g, CASE WHEN t=4.75 THEN 1.000000000000000001::DECIMAL(38,18) ELSE event::DECIMAL(38,18) END AS bad FROM active""" into codes"#,
  );
  let ExecutionResult::Exponential(a) = run(
    &mut s,
    "streg t x z, failure(bad) dist(exponential) cluster(g)",
  ) else {
    panic!()
  };
  let sample = a.sample.unwrap();
  assert!(sample.dropped_observations > 0 && !sample.retained_indices.contains(&0));
  assert_eq!(sample.cluster_groups.unwrap().len(), a.observation_count);
  fail(
    &mut s,
    "streg t x z, failure(bad) dist(exponential) robust",
    true,
  );
  run(
    &mut s,
    "streg t x z, failure(event) dist(exponential) robust",
  );
  run(&mut s, "replace event = 0");
  fail(
    &mut s,
    "streg t x, failure(event) dist(exponential) noconstant",
    true,
  );
  run(&mut s, "replace event = 1");
  fail(
    &mut s,
    "streg t x x, failure(event) dist(exponential)",
    true,
  );
  run(&mut s, "replace t = -1");
  fail(&mut s, "streg t x, failure(event) dist(exponential)", true);
}
#[test]
fn rate_only_all_failures_and_small_cluster_rank() {
  let mut s = sample();
  run(&mut s, "stset t");
  let ExecutionResult::Exponential(r) = run(&mut s, "streg, dist(exponential)") else {
    panic!()
  };
  assert!(r.all_failures);
  assert_eq!(r.failure_count, 72);
  assert_eq!(r.coefficients.len(), 1);
  run(&mut s, "predict rate, hazard");
  run(&mut s, "predict risk, cumhaz");
  let ExecutionResult::Exponential(r) = run(&mut s, "streg x z, dist(exponential) cluster(z)")
  else {
    panic!()
  };
  assert_eq!(
    r.omnibus_wald.unavailable_reason.as_deref(),
    Some("insufficient_cluster_rank")
  );
  run(&mut s, "replace z=0");
  fail(&mut s, "streg x, dist(exponential) cluster(z)", true);
}

#[test]
fn exponential_mixing_keeps_the_joint_covariance_and_drops_the_fit_on_boundary_failure() {
  let mut s = sample();
  run(&mut s, "stset t, fail(event)");
  run(&mut s, "streg x z, dist(exponential)");
  fail(
    &mut s,
    "streg x z, dist(exponential) frailty(invgauss)",
    true,
  );
  run(&mut s, "replace t = t * t * t");
  for suffix in ["", " robust", " cluster(site)"] {
    let opts = format!("dist(exponential) frailty(invgauss){suffix}");
    let a = run(&mut s, &format!("streg t x z, failure(event) {opts}"));
    let b = run(&mut s, &format!("streg x z, {opts}"));
    assert_eq!(a, b);
    let ExecutionResult::Exponential(f) = a else {
      panic!()
    };
    let frailty = f.inverse_gaussian_frailty.as_ref().unwrap();
    assert_eq!(
      f.cluster.as_ref().map(|c| c.group_count),
      suffix.contains("cluster").then_some(12)
    );
    assert_eq!(
      s.state().estimation,
      Some(EstimationState::ExponentialFit(f.clone()))
    );
    let ExecutionResult::Lincom(l) = run(&mut s, "lincom x + lnfrailty") else {
      panic!()
    };
    assert!((l.estimate - f.coefficients[1].value - frailty.log_variance).abs() < 1e-10);
    let v = &f.covariance_matrix;
    assert!((l.standard_error.powi(2) - v[1][1] - v[3][3] - 2. * v[1][3]).abs() < 1e-10);
    let ExecutionResult::Test(w) = run(&mut s, "test x + lnfrailty = 0") else {
      panic!()
    };
    assert!(w.is_chi2 && w.df == 1);
    assert!((w.statistic - l.statistic * l.statistic).abs() < 1e-9);
    let ExecutionResult::HazardContrast(hr) = run(&mut s, "lincom x, hr") else {
      panic!()
    };
    assert!(hr.conditional_on_frailty);
    fail(&mut s, "lincom x + lnfrailty, hr", false);
    fail(&mut s, "lincom lnshape", false);
    run(&mut s, "replace x = x + 1");
    assert_eq!(
      run(&mut s, "lincom x + lnfrailty"),
      ExecutionResult::Lincom(l)
    );
  }
  for suffix in ["", " robust", " cluster(site)"] {
    let opts = format!("dist(exponential) frailty(gamma){suffix}");
    let ExecutionResult::Exponential(f) =
      run(&mut s, &format!("streg t x z, failure(event) {opts}"))
    else {
      panic!()
    };
    assert!(f.inverse_gaussian_frailty.is_none());
    let frailty = f.gamma_frailty.as_ref().unwrap();
    assert!(frailty.variance > 0.);
    let ExecutionResult::Lincom(l) = run(&mut s, "lincom x + lnfrailty") else {
      panic!()
    };
    assert!((l.estimate - f.coefficients[1].value - frailty.log_variance).abs() < 1e-10);
    let ExecutionResult::HazardContrast(hr) = run(&mut s, "lincom x, hr") else {
      panic!()
    };
    assert!(hr.conditional_on_frailty);
  }
}

#[test]
fn mixed_hazard_uses_current_time_with_missing_zero_and_invalid_rows() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, CASE WHEN t=4.75 THEN NULL ELSE t*t*t END AS spell FROM active""" into mixed"#,
  );
  run(
    &mut s,
    "streg spell x z, failure(event) dist(exponential) frailty(invgauss)",
  );
  run(&mut s, "predict linear, xb");
  run(&mut s, "predict population, hazard");
  run(
    &mut s,
    r#"sql """SELECT CASE WHEN count(population)=count(spell) AND count(linear)=72 AND count(spell)<72 AND bool_and(population<exp(linear)) THEN 1 ELSE error('time needed') END FROM active""""#,
  );
  run(&mut s, "drop event");
  run(&mut s, "replace spell = 0");
  run(&mut s, "predict at_zero, hazard");
  run(&mut s, "predict risk, cumhaz");
  run(&mut s, "predict chance, survival");
  run(
    &mut s,
    r#"sql """SELECT CASE WHEN count(at_zero)=72 AND max(abs(at_zero-exp(linear)))<1e-10 AND bool_and(risk=0 AND chance=1) THEN 1 ELSE error('time zero') END FROM active""""#,
  );
  run(&mut s, "replace spell = -1");
  fail(&mut s, "predict bad, hazard", false);
  run(&mut s, "drop spell");
  run(&mut s, "predict index_now, xb");
  fail(&mut s, "predict bad, hazard", false);
  fail(&mut s, "predict bad, survival", false);
}
