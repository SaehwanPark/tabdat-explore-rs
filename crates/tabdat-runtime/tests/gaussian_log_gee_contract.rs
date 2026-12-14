use std::path::Path;
use tabdat_domain::{Command, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

const FIT: &str = "xtgee y x z, family(gaussian) link(log) corr(independent) id(id)";

fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}

fn fixture() -> Session {
  let mut s = Session::new();
  let path = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../tabdat-stats/tests/fixtures/gaussian_log_gee/input.csv");
  run(&mut s, &format!("use \"{}\"", path.display()));
  run(&mut s, "label variable x \"Signed control\"");
  s
}

fn rejected(s: &mut Session, text: &str) {
  let before = s.state();
  assert!(s.execute(parse_command(text).unwrap()).is_err(), "{text}");
  assert_eq!(s.state(), before, "{text}");
}

#[test]
fn gaussian_log_link_preserves_the_estimation_cohort_and_predicts_current_rows() {
  let mut s = fixture();
  let ExecutionResult::GaussianLogGee(result) = run(&mut s, FIT) else {
    panic!()
  };
  let r = result.fit;
  let original = s.state();
  assert!(matches!(
    original.estimation,
    Some(EstimationState::GaussianLogGee(_))
  ));
  assert_eq!(
    original.estimation.as_ref().unwrap().family(),
    EstimationFamily::GaussianGee
  );
  assert_eq!(
    r.sample.retained_indices,
    (0..39)
      .filter(|i| ![3, 6, 10, 19].contains(i))
      .collect::<Vec<_>>()
  );
  for cmd in [
    "predict mu, mean",
    "predict logmean, xb",
    "predict implicit",
    "predict resid, residuals",
  ] {
    run(&mut s, cmd);
    assert_eq!(s.state().estimation, original.estimation);
    assert_eq!(s.state().labels, original.labels);
  }
  run(
    &mut s,
    "sql \"\"\"SELECT CASE WHEN COUNT(*)=39 AND COUNT(mu)=37 AND COUNT(resid)=36 AND COUNT(mu) FILTER (WHERE id IS NULL)=1 AND MAX(abs(mu-exp(logmean)))<1e-12 AND MAX(abs(implicit-logmean))<1e-12 AND MAX(abs(resid-y+mu))<1e-12 THEN 1 ELSE error('invalid current-row predictions') END AS checked FROM active\"\"\"",
  );
  run(&mut s, "estimates store w, covariance(working)");
  run(
    &mut s,
    "sql SELECT x+1 AS x,z,mu FROM active into predictors_only",
  );
  run(&mut s, "predict other, mean");
  let factor = r.working.coefficients[1].value.exp();
  run(
    &mut s,
    &format!(
      "sql SELECT CASE WHEN MAX(abs(other-mu*{factor})) < 1e-11 THEN 1 ELSE error('wrong current design') END AS checked FROM active"
    ),
  );
  rejected(&mut s, "predict failure, residuals");
  run(&mut s, "estimates store c, covariance(sandwich)");
  let ExecutionResult::EstimateTable(t) = run(&mut s, "estimates table c w") else {
    panic!()
  };
  assert_eq!(t.parameter_names, ["intercept", "x", "z"]);
  for (i, m) in t.models.iter().enumerate() {
    let robust = i == 0;
    let block = if robust { &r.sandwich } else { &r.working };
    assert_eq!(m.sample, r.sample);
    assert_eq!(m.cluster_count, robust.then_some(13));
    assert_eq!(m.cluster_variable.as_deref(), robust.then_some("id"));
    assert_eq!(m.estimator, "gaussian_log_independent_gee");
    assert_eq!(m.covariance_matrix, block.covariance);
    assert_eq!(
      m.panel.as_ref().unwrap().intercept_convention,
      "population_log_mean"
    );
    assert!(m.log_likelihood.is_none() && m.df_residual.is_none() && m.r_squared.is_none());
    let details = m.gaussian_log_gee.as_ref().unwrap();
    assert_eq!(details.working_scale, r.phi);
    assert_eq!(
      details.covariance_correction,
      if robust { 13.0 / 12.0 } else { 1.0 }
    );
    for (stored, c) in m.coefficients.iter().zip(&block.coefficients) {
      assert_eq!(stored.value, c.value);
      assert_eq!(stored.standard_error, Some(c.standard_error));
      assert_eq!(stored.statistic, Some(c.statistic));
      assert_eq!(stored.p_value, Some(c.p_value));
    }
  }
}

#[test]
fn invalid_log_gee_options_refits_and_overflow_do_not_publish_partial_state() {
  let mut s = fixture();
  run(&mut s, FIT);
  run(&mut s, "estimates store kept, covariance(working)");
  assert!(parse_command("predict bad, mean interval").is_err());
  for bad in [
    "estimates store missing",
    "estimates store kept, covariance(sandwich)",
    "predict x, mean",
    "predict bad, n",
    "predict bad, pr",
    "predict bad, n interval",
    "xtgee y x x, family(gaussian) link(log) corr(independent) id(id)",
    "xtgee y x unknown, family(gaussian) link(log) corr(independent) id(id)",
  ] {
    rejected(&mut s, bad);
  }
  let Command::XtGeeGaussianLog { mut command } = parse_command(FIT).unwrap() else {
    panic!()
  };
  command.independent = false;
  let before = s.state();
  assert!(s.execute(Command::XtGeeGaussianLog { command }).is_err());
  assert_eq!(s.state(), before);
  run(
    &mut s,
    "sql SELECT id,y,x,CASE WHEN x>0 THEN 1000000.0 ELSE -1000000.0 END AS z FROM active into extreme",
  );
  rejected(&mut s, "predict rejected_mean, mean");
  rejected(&mut s, "predict rejected_resid, residuals");
  run(&mut s, "predict finite_index, xb");
  run(
    &mut s,
    "sql SELECT id,-1.0 AS y,x,z FROM active into nonpositive",
  );
  rejected(&mut s, FIT);
  run(&mut s, "estimates table kept");
}

#[test]
fn explicit_covariance_required_for_inference_and_independent_of_named_reports() {
  let mut s = fixture();
  run(&mut s, FIT);
  for command in [
    "lincom x",
    "test z",
    "predict missing, mu",
    "predict missing, xb interval",
    "predict missing, stdp",
  ] {
    let before = s.state();
    let error = s.execute(parse_command(command).unwrap()).unwrap_err();
    assert!(
      error.to_string().contains("covariance(sandwich)"),
      "{error}"
    );
    assert_eq!(s.state(), before);
  }
  let ExecutionResult::GaussianLogGee(r) = run(&mut s, &format!("{FIT} covariance(sandwich)"))
  else {
    panic!()
  };
  let retained = s.state().estimation;
  run(&mut s, "estimates store work, covariance(working)");
  rejected(&mut s, "estimates store ambiguous");
  for bad in [
    "lincom missing",
    "test x x",
    "lincom x - x",
    "test missing",
    "lincom x, hr",
    "xtgee y x missing, family(gaussian) link(identity) corr(independent) id(id) covariance(working)",
  ] {
    rejected(&mut s, bad);
  }
  run(&mut s, "sql SELECT x,z FROM active INTO current_rows");
  let ExecutionResult::Lincom(c) = run(&mut s, "lincom _cons + 1.25 * x - 0.5 * z - 1") else {
    panic!()
  };
  let ExecutionResult::Test(t) = run(
    &mut s,
    "test (_cons + 1.25 * x - 0.5 * z = 1) (x - z = 0.5)",
  ) else {
    panic!()
  };
  // Full observed-Hessian R control in tabdat-stats/tests/gaussian_log_gee.rs.
  assert!((c.standard_error - 0.123591970932531).abs() < 1e-10);
  assert!((t.statistic - 82.2694194912563).abs() < 1e-8);
  assert!(t.is_chi2 && t.df == 2 && t.df_residual.is_none());
  assert!(c.df_residual.is_none());
  assert_eq!(
    s.state().stored_estimates["work"].covariance_matrix,
    r.fit.working.covariance
  );
  run(&mut s, "predict e, xb interval level(90)");
  run(&mut s, "predict m, mu interval level(90)");
  run(&mut s, "predict s, xb se");
  run(&mut s, "predict d, mu se");
  run(&mut s, "predict p, mu");
  run(&mut s, "predict old, mean");
  run(
    &mut s,
    "sql SELECT CASE WHEN count(m)=37 AND count(*)=39 AND count(m_lower)=37 AND count(m_upper)=37 AND count(d)=37 AND max(abs(p-m)+abs(p-old)+abs(m-exp(e))+abs(m_lower-exp(e_lower))+abs(m_upper-exp(e_upper))+abs(d-m*s))<1e-12 THEN 1 ELSE error('log mean') END AS checked FROM active",
  );
  assert_eq!(s.state().estimation, retained);
}

#[test]
fn log_mean_interval_failure_is_atomic_even_when_the_point_is_finite() {
  let mut s = fixture();
  run(&mut s, &format!("{FIT} covariance(sandwich)"));
  let retained = s.state().estimation;
  run(
    &mut s,
    "sql SELECT id,x,z,1 AS Conflict_Upper FROM active INTO collision",
  );
  rejected(&mut s, "predict conflict, mu interval");
  // eta is near 585 on the extreme profiles. Its upper confidence
  // bound overflows exp() even though exp(eta) is representable.
  run(
    &mut s,
    "sql SELECT CASE WHEN id=13 THEN 2400.0 ELSE z END AS z,x FROM active INTO stress",
  );
  run(&mut s, "predict point, mu");
  run(&mut s, "predict finite, xb interval");
  run(
    &mut s,
    "sql SELECT CASE WHEN max(finite)<700 AND max(finite_upper)>710 THEN 1 ELSE error('stress profile') END AS checked FROM active",
  );
  rejected(&mut s, "predict bad, mu interval");
  run(&mut s, "predict bad, stdp");
  run(
    &mut s,
    "sql SELECT x, z FROM active CROSS JOIN range(1026) AS seq(i) INTO large",
  );
  rejected(&mut s, "predict huge, mu interval");
  assert_eq!(s.state().estimation, retained);
  run(
    &mut s,
    "sql SELECT x, z FROM active WHERE FALSE INTO empty_rows",
  );
  run(&mut s, "predict empty, mu interval");
  run(
    &mut s,
    "sql SELECT empty,empty_lower,empty_upper FROM active",
  );
}
