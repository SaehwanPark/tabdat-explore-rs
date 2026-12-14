use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};
use tabdat_domain::{Command, EstimatesCommand, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-estimates-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    fs::write(path.join("data.csv"), "y,x,z,w,g\n0,-2,0,1,a\n1,-1,1,2,a\n0,0,0,3,b\n1,1,1,1,b\n0,2,0,2,c\n1,3,1,3,c\n1,0.5,0,1,d\n0,1.5,1,2,d\n0,-0.5,1,3,e\n1,2.5,0,1,e\n").unwrap();
    Self(path)
  }
  fn load(&self) -> Session {
    let mut session = Session::new();
    run(
      &mut session,
      &format!("use \"{}\"", self.0.join("data.csv").display()),
    );
    session
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session.execute(parse_command(text).unwrap()).unwrap()
}
fn error(session: &mut Session, text: &str) -> String {
  session
    .execute(parse_command(text).unwrap())
    .unwrap_err()
    .to_string()
}
fn table(session: &mut Session, names: &str) -> tabdat_domain::EstimateTableResult {
  let ExecutionResult::EstimateTable(table) = run(session, &format!("estimates table {names}"))
  else {
    panic!("expected table")
  };
  table
}

#[test]
fn copies_fit_inference_and_sample_without_mutating_active_model_data_or_labels() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "label variable x \"Price score\"");
  let ExecutionResult::Regression(fit) = run(&mut session, "regress y x, robust") else {
    panic!()
  };
  let before = session.state();
  let rows = run(&mut session, "head 20");
  run(&mut session, "estimates store OLS");
  let mut after = session.state();
  after.stored_estimates.clear();
  assert_eq!(before, after);
  let saved = table(&mut session, "OLS").models.remove(0);
  assert_eq!(saved.coefficients, fit.coefficients);
  assert_eq!(saved.covariance_matrix, fit.least_squares.covariance.matrix);
  assert_eq!(saved.sample, fit.least_squares.sample.unwrap());
  assert_eq!(saved.reference_distribution, "student_t");
  assert_eq!(saved.inference_degrees_of_freedom, Some(8));
  assert_eq!(saved.covariance, "robust");
  assert_eq!(
    saved.log_likelihood_convention.as_deref(),
    Some("gaussian_working_model_ml_variance_rss_over_n")
  );
  assert!(saved.mcfadden_r_squared.is_none());
  let legacy = serde_json::to_value(&saved).unwrap();
  assert!(legacy.get("limited_outcome").is_none());
  assert!(legacy.get("linear_specification").is_none());
  assert!(legacy.get("nls_model").is_none());
  assert!(legacy.get("nls_centered_r_squared").is_none());
  assert!(legacy.get("nls_covariance_correction").is_none());
  assert!(legacy.get("poisson_offset_variable").is_none());
  assert!(legacy.get("poisson_offset_coefficient").is_none());
  assert!(legacy.get("poisson_null_log_likelihood").is_none());
  assert!(legacy.get("poisson_null_model").is_none());
  assert!(legacy.get("poisson_covariance_correction").is_none());
  assert!(legacy.get("poisson_mcfadden_r_squared").is_none());
  assert!(legacy.get("poisson_zero_count").is_none());
  assert!(legacy.get("poisson_count_sum").is_none());
  assert!(legacy.get("nb2").is_none());
  assert_eq!(
    serde_json::from_value::<tabdat_domain::EstimateSnapshot>(legacy).unwrap(),
    saved
  );
  assert_eq!(run(&mut session, "head 20"), rows);
  assert_eq!(session.state().estimation, before.estimation);
  run(&mut session, "predict predicted");
  let state = session.state();
  table(&mut session, "OLS");
  assert_eq!(session.state(), state);
  run(&mut session, "replace x = x * 2");
  run(&mut session, "probit y x, robust");
  run(&mut session, "estimates store Probit");
  assert_eq!(table(&mut session, "OLS").models[0], saved);
  assert!(error(&mut session, "regress absent x").contains("unknown"));
  assert!(session.state().estimation.is_none());
  assert!(error(&mut session, "estimates store failed").contains("successful current"));
  assert_eq!(table(&mut session, "OLS").models[0], saved);
  run(
    &mut session,
    &format!("use \"{}\"", fixture.0.join("data.csv").display()),
  );
  let before = session.state();
  let mut returned = table(&mut session, "Probit OLS");
  assert_eq!(returned.models[1], saved);
  returned.models[1].coefficients[0].value = 999.0;
  assert_eq!(table(&mut session, "OLS").models[0], saved);
  assert_eq!(session.state(), before);
}

#[test]
fn binary_snapshots_keep_normal_inference_and_clustered_ols_keeps_g_minus_one() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  for family in ["logit", "probit"] {
    let result = run(&mut session, &format!("{family} y x, cluster(g)"));
    let fit = match result {
      ExecutionResult::Logit(fit) | ExecutionResult::Probit(fit) => fit,
      _ => panic!(),
    };
    run(&mut session, &format!("estimates store {family}"));
    let saved = table(&mut session, family).models.remove(0);
    assert_eq!(saved.reference_distribution, "asymptotic_standard_normal");
    assert_eq!(saved.inference_degrees_of_freedom, None);
    assert_eq!(saved.cluster_variable.as_deref(), Some("g"));
    assert_eq!(saved.cluster_count, Some(5));
    assert_eq!(saved.covariance, "cluster_sandwich_g_over_g_minus_1");
    assert_eq!(
      saved.log_likelihood_convention.as_deref(),
      Some("bernoulli")
    );
    assert_eq!(saved.log_likelihood, Some(fit.log_likelihood));
    assert_eq!(saved.covariance_matrix, fit.covariance);
    assert_eq!(saved.sample, fit.sample.unwrap());
    for (copy, original) in saved.coefficients.iter().zip(fit.coefficients.iter()) {
      assert_eq!(copy.value, original.value);
      assert_eq!(copy.p_value, Some(original.p_value));
    }
    let before = session.state();
    run(&mut session, "estat margins");
    assert_eq!(session.state(), before);
  }
  let ExecutionResult::Regression(fit) = run(&mut session, "regress y x, cluster(g)") else {
    panic!()
  };
  run(&mut session, "estimates store linear");
  let saved = table(&mut session, "linear").models.remove(0);
  assert_eq!(saved.inference_degrees_of_freedom, Some(4));
  assert_eq!(saved.df_residual, Some(8));
  assert_eq!(saved.coefficients, fit.coefficients);
  assert_eq!(saved.cluster_count, Some(5));
  assert_eq!(saved.reference_distribution, "student_t");
}

#[test]
fn different_designs_align_by_first_seen_exact_names_and_do_not_fill_missing_coefficients() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "regress y x if x > 0, noconstant");
  run(&mut session, "estimates store x_only");
  run(&mut session, "regress x z");
  run(&mut session, "estimates store other_outcome");
  let result = table(&mut session, "other_outcome x_only");
  assert_eq!(result.parameter_names, ["intercept", "z", "x"]);
  assert_eq!(result.models[0].outcome, "x");
  assert_eq!(result.models[1].outcome, "y");
  assert_eq!(result.models[1].coefficients.len(), 1);
  assert_eq!(result.models[1].coefficients[0].name, "x");
  assert_eq!(result.models[0].observation_count, 10);
  assert_eq!(result.models[1].observation_count, 6);
  assert_eq!(result.models[1].sample.total_observations, 10);
  assert_eq!(result.models[1].sample.dropped_observations, 4);
  assert_eq!(result.models[1].sample.retained_indices, [3, 4, 5, 6, 7, 9]);
}

#[test]
fn all_registry_errors_are_atomic_and_multi_drop_does_not_remove_known_prefix() {
  let mut empty = Session::new();
  assert!(error(&mut empty, "estimates store absent").contains("successful current"));
  assert!(error(&mut empty, "estimates table missing").contains("unknown stored"));
  assert!(empty.initialized_capabilities().is_empty());
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "regress y x");
  run(&mut session, "estimates store good");
  let state = session.state();
  for text in [
    "estimates store good",
    "estimates drop good missing",
    "estimates table missing",
  ] {
    assert!(!error(&mut session, text).is_empty());
    assert_eq!(session.state(), state);
  }
  for request in [
    EstimatesCommand::Store("bad name".into()),
    EstimatesCommand::Drop(vec!["good".into(), "good".into()]),
    EstimatesCommand::Table(vec!["good".into(); 9]),
  ] {
    assert!(
      session
        .execute(Command::Estimates { command: request })
        .is_err()
    );
    assert_eq!(session.state(), state);
  }
  for request in [
    "regress y x, wls(w)",
    "regress y x, gls(w)",
    "ivregress 2sls y, endog(x) iv(z)",
  ] {
    run(&mut session, request);
    let before = session.state();
    assert!(
      error(
        &mut session,
        "estimates store unsupported, covariance(working)"
      )
      .contains("Gaussian GEE")
    );
    assert_eq!(session.state(), before);
  }
  run(&mut session, "regress y x");
  for i in 1..32 {
    run(&mut session, &format!("estimates store m{i}"));
  }
  let before = session.state();
  assert!(error(&mut session, "estimates store overflow").contains("at most 32"));
  assert_eq!(session.state(), before);
  run(&mut session, "estimates drop good m1");
  assert_eq!(session.state().stored_estimates.len(), 30);
  assert_eq!(session.state().estimation, before.estimation);
  run(&mut session, "estimates store good");
}

#[test]
fn ambiguous_parameter_names_and_overwide_reports_or_unions_are_rejected() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "rename x intercept");
  run(&mut session, "regress y intercept");
  let before = session.state();
  assert!(error(&mut session, "estimates store ambiguous").contains("ambiguous"));
  assert_eq!(session.state(), before);
  let names: Vec<_> = (0..65).map(|i| format!("x{i}")).collect();
  let mut csv = format!("y,{}\n", names.join(","));
  for i in 0..70 {
    csv.push_str(&format!(
      "{},{}\n",
      i % 7 + 1,
      (0..65)
        .map(|j| if i == j { "1" } else { "0" })
        .collect::<Vec<_>>()
        .join(",")
    ));
  }
  let path = fixture.0.join("wide.csv");
  fs::write(&path, csv).unwrap();
  run(&mut session, &format!("use \"{}\"", path.display()));
  run(
    &mut session,
    &format!("regress y {}, noconstant", names.join(" ")),
  );
  assert!(error(&mut session, "estimates store wide").contains("64 coefficients"));
  for (label, slice) in [("left", &names[..32]), ("right", &names[32..])] {
    run(
      &mut session,
      &format!("regress y {}, noconstant", slice.join(" ")),
    );
    run(&mut session, &format!("estimates store {label}"));
  }
  let before = session.state();
  assert!(error(&mut session, "estimates table left right").contains("union exceeds"));
  assert_eq!(session.state(), before);
}

#[test]
fn nls_snapshots_preserve_explicit_formula_covariance_and_state_across_refits() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  for (name, suffix, covariance) in [
    ("classical", "", "working_homoskedastic_gauss_newton"),
    ("robust", " robust", "hc1_gauss_newton"),
  ] {
    let ExecutionResult::Nl(fit) = run(
      &mut session,
      &format!("nl y = a+b*x, params(a b) start(1 0){suffix}"),
    ) else {
      panic!()
    };
    let before = session.state();
    run(&mut session, &format!("estimates store {name}"));
    let mut after = session.state();
    after.stored_estimates = before.stored_estimates.clone();
    assert_eq!(after, before);
    let saved = table(&mut session, name).models.remove(0);
    assert_eq!(saved.nls_model.as_ref(), Some(&fit.model));
    assert_eq!(saved.nls_centered_r_squared, fit.centered_r_squared);
    assert_eq!(
      saved.nls_covariance_correction,
      Some(fit.covariance_correction)
    );
    let json = serde_json::to_value(&saved).unwrap();
    assert_eq!(
      serde_json::from_value::<tabdat_domain::EstimateSnapshot>(json).unwrap(),
      saved
    );
    assert_eq!(saved.sample, fit.sample);
    assert_eq!(saved.covariance, covariance);
    assert_eq!(saved.covariance_matrix, fit.covariance_matrix);
    assert_eq!(saved.covariance_parameter_names, ["a", "b"]);
    assert_eq!(saved.reference_distribution, "approximate_student_t");
    assert_eq!(saved.inference_degrees_of_freedom, Some(8));
    assert!(saved.log_likelihood.is_none() && saved.r_squared.is_none());
    assert!(!saved.include_intercept);
    for (copy, original) in saved.coefficients.iter().zip(fit.coefficients.iter()) {
      assert_eq!(copy.value, original.value);
      assert_eq!(copy.standard_error, Some(original.standard_error));
      assert_eq!(copy.statistic, original.statistic);
      assert_eq!(copy.p_value, original.p_value);
    }
  }
  let saved = table(&mut session, "classical robust");
  assert_eq!(saved.parameter_names, ["a", "b"]);
  run(&mut session, "replace x = x*2");
  run(&mut session, "regress y x");
  assert_eq!(table(&mut session, "classical robust"), saved);
  let before = session.state();
  assert!(error(&mut session, "estimates store classical").contains("already stored"));
  assert_eq!(session.state(), before);
  assert!(error(&mut session, "nl y = a+b*missing, params(a b) start(1 0)").contains("unknown"));
  assert_eq!(table(&mut session, "classical robust"), saved);
}

#[test]
fn nls_snapshot_keeps_transformed_formula_and_excluded_rows() {
  let fixture = Fixture::new();
  let path = fixture.0.join("transformed.csv");
  fs::write(
    &path,
    "y,x,scale\n0.5,0,1\n1.2,1,2\n0.9,2,1\n1.3,,2\n1.7,3,1\n1.1,4,2\n2.4,5,1\n",
  )
  .unwrap();
  let mut session = Session::new();
  run(&mut session, &format!("use \"{}\"", path.display()));
  let ExecutionResult::Nl(fit) = run(
    &mut session,
    "nl y = (a+b*x)/scale, params(a b) start(1 0) robust",
  ) else {
    panic!()
  };
  run(&mut session, "estimates store transformed");
  let saved = table(&mut session, "transformed").models.remove(0);
  assert_eq!(saved.nls_model.as_ref(), Some(&fit.model));
  assert_eq!(saved.predictors, ["x", "scale"]);
  assert_eq!(saved.outcome, "y");
  assert_eq!(saved.sample.retained_indices, [0, 1, 2, 4, 5, 6]);
  assert_eq!(saved.sample.dropped_observations, 1);
  assert!(saved.sample.weights.is_none());
  assert_eq!(saved.covariance, "hc1_gauss_newton");
}

#[test]
fn poisson_snapshots_preserve_offsets_covariance_sample_and_active_fit() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  for (name, options, covariance, correction) in [
    ("model", "offset(w)", "model_based_poisson_information", 1.0),
    (
      "robust_count",
      "offset(w) robust",
      "robust_sandwich_n_over_n_minus_1",
      10.0 / 9.0,
    ),
    (
      "clustered",
      "offset(w) cluster(g)",
      "cluster_sandwich_g_over_g_minus_1",
      5.0 / 4.0,
    ),
  ] {
    let ExecutionResult::Poisson(fit) = run(&mut session, &format!("poisson y x, {options}"))
    else {
      panic!()
    };
    let before = session.state();
    run(&mut session, &format!("estimates store {name}"));
    let mut after = session.state();
    after.stored_estimates = before.stored_estimates.clone();
    assert_eq!(after, before);
    let saved = table(&mut session, name).models.remove(0);
    assert_eq!(saved.estimator, "poisson");
    assert_eq!(saved.poisson_offset_variable.as_deref(), Some("w"));
    assert_eq!(saved.poisson_offset_coefficient, Some(1.0));
    assert_eq!(
      saved.poisson_null_log_likelihood,
      Some(fit.null_log_likelihood)
    );
    assert_eq!(
      saved.poisson_null_model.as_deref(),
      Some("intercept_only_with_same_fixed_offset")
    );
    assert_eq!(saved.poisson_covariance_correction, Some(correction));
    assert_eq!(
      saved.poisson_mcfadden_r_squared,
      Some(fit.mcfadden_r_squared)
    );
    assert_eq!(saved.poisson_zero_count, Some(fit.zero_count));
    assert_eq!(saved.poisson_count_sum, Some(fit.count_sum));
    assert_eq!(saved.covariance, covariance);
    assert_eq!(saved.covariance_matrix, fit.covariance);
    assert_eq!(saved.sample, fit.sample.clone().unwrap());
    assert_eq!(saved.reference_distribution, "asymptotic_standard_normal");
    assert_eq!(saved.inference_degrees_of_freedom, None);
    assert_eq!(saved.log_likelihood, Some(fit.log_likelihood));
    assert_eq!(
      saved.log_likelihood_convention.as_deref(),
      Some("poisson_count_pmf")
    );
    assert_eq!(saved.mcfadden_r_squared, None);
    assert_eq!(
      saved.cluster_count,
      fit.cluster.as_ref().map(|c| c.group_count)
    );
    for (copy, original) in saved.coefficients.iter().zip(fit.coefficients.iter()) {
      assert_eq!(copy.value, original.value);
      assert_eq!(copy.standard_error, Some(original.standard_error));
      assert_eq!(copy.statistic, original.statistic);
      assert_eq!(copy.p_value, original.p_value);
    }
    let serialized = serde_json::to_value(&saved).unwrap();
    assert_eq!(
      serde_json::from_value::<tabdat_domain::EstimateSnapshot>(serialized).unwrap(),
      saved
    );
  }
  let saved = table(&mut session, "model robust_count clustered");
  let active = session.state();
  let before = run(&mut session, "estat margins");
  assert_eq!(session.state(), active);
  assert_eq!(run(&mut session, "estat margins"), before);
  run(&mut session, "predict expected, n");
  run(&mut session, "poisson y x");
  run(&mut session, "estimates store no_offset");
  let no_offset = table(&mut session, "no_offset").models.remove(0);
  assert_eq!(no_offset.poisson_offset_variable, None);
  assert_eq!(no_offset.poisson_offset_coefficient, None);
  assert_eq!(
    no_offset.poisson_null_model.as_deref(),
    Some("intercept_only_estimated_mean")
  );
  assert_eq!(no_offset.poisson_covariance_correction, Some(1.0));
  assert!(
    serde_json::to_value(&no_offset)
      .unwrap()
      .get("poisson_offset_variable")
      .is_none()
  );
  run(&mut session, "poisson y x, offset(w) noconstant");
  run(&mut session, "estimates store no_constant");
  assert_eq!(
    table(&mut session, "no_constant").models[0]
      .poisson_null_model
      .as_deref(),
    Some("all_coefficients_zero_with_same_fixed_offset")
  );
  run(&mut session, "poisson y x, noconstant");
  run(&mut session, "estimates store no_constant_or_offset");
  assert_eq!(
    table(&mut session, "no_constant_or_offset").models[0]
      .poisson_null_model
      .as_deref(),
    Some("unit_mean_all_coefficients_zero")
  );
  run(&mut session, "replace w = w+1");
  run(&mut session, "regress y x");
  assert_eq!(table(&mut session, "model robust_count clustered"), saved);
  let state = session.state();
  assert!(error(&mut session, "estimates store model").contains("already stored"));
  assert_eq!(session.state(), state);
  assert!(error(&mut session, "poisson absent x").contains("unknown"));
  assert!(session.state().estimation.is_none());
  assert_eq!(table(&mut session, "model robust_count clustered"), saved);
}

#[test]
fn poisson_named_snapshot_preserves_missing_offset_and_cluster_sample() {
  let fixture = Fixture::new();
  let path = fixture.0.join("missing_offset.csv");
  fs::write(&path, "y,x,w,g\n0,-2,0,a\n1,-1,1,a\n0,0,,b\n1,1,0,b\n0,2,1,c\n1,3,0,c\n1,0.5,1,d\n0,1.5,0,d\n0,-0.5,1,e\n1,2.5,0,e\n").unwrap();
  let mut session = Session::new();
  run(&mut session, &format!("use \"{}\"", path.display()));
  let ExecutionResult::Poisson(fit) = run(&mut session, "poisson y x, offset(w) cluster(g)") else {
    panic!()
  };
  run(&mut session, "estimates store incomplete");
  let saved = table(&mut session, "incomplete").models.remove(0);
  assert_eq!(saved.sample, fit.sample.unwrap());
  assert_eq!(saved.sample.retained_indices, [0, 1, 3, 4, 5, 6, 7, 8, 9]);
  assert_eq!(saved.sample.dropped_observations, 1);
  assert_eq!(saved.sample.cluster_groups.as_ref().unwrap().len(), 9);
  assert_eq!(saved.cluster_count, Some(5));
  assert_eq!(saved.poisson_offset_variable.as_deref(), Some("w"));
}

#[test]
fn weighted_and_iv_reports_keep_fit_time_roles_covariance_weights_and_samples() {
  use tabdat_domain::LinearReportSpecification as Spec;
  let fixture = Fixture::new();
  let mut session = fixture.load();
  let requests = [
    (
      "weighted",
      "regress y x if x > 0, wls(w) robust",
      Spec::Wls {
        variable: "w".into(),
      },
      4,
    ),
    (
      "diagonal",
      "regress y x, gls(w) cluster(g)",
      Spec::Gls {
        variable: "w".into(),
      },
      4,
    ),
    (
      "structural",
      "ivregress 2sls y w, endog(x) iv(z) cluster(g)",
      Spec::TwoStageLeastSquares {
        exogenous: vec!["w".into()],
        endogenous: vec!["x".into()],
        instruments: vec!["z".into()],
      },
      4,
    ),
  ];
  for (name, command, spec, df) in requests {
    let ExecutionResult::Regression(fit) = run(&mut session, command) else {
      panic!()
    };
    let before = session.state().estimation;
    run(&mut session, &format!("estimates store {name}"));
    let saved = table(&mut session, name).models.remove(0);
    assert_eq!(saved.linear_specification, Some(spec));
    assert_eq!(saved.estimator, fit.estimator);
    assert_eq!(saved.predictors, fit.predictors);
    assert_eq!(saved.coefficients, fit.coefficients);
    assert_eq!(saved.covariance, fit.covariance);
    assert_eq!(saved.covariance_matrix, fit.least_squares.covariance.matrix);
    assert_eq!(
      saved.covariance_parameter_names,
      fit.least_squares.parameter_names
    );
    assert_eq!(saved.r_squared, fit.r_squared);
    assert_eq!(saved.root_mse, fit.root_mse);
    assert_eq!(saved.reference_distribution, "student_t");
    assert_eq!(saved.inference_degrees_of_freedom, Some(df));
    assert_eq!(
      saved.df_residual,
      Some(fit.least_squares.degrees_of_freedom())
    );
    assert_eq!(saved.sample, fit.least_squares.sample.unwrap());
    assert_eq!(saved.cluster_count, (name != "weighted").then_some(5));
    assert!(saved.log_likelihood.is_none() && saved.log_likelihood_convention.is_none());
    assert_eq!(session.state().estimation, before);
    let json = serde_json::to_value(&saved).unwrap();
    assert_eq!(
      serde_json::from_value::<tabdat_domain::EstimateSnapshot>(json).unwrap(),
      saved
    );
  }
  let names = "structural weighted diagonal";
  let comparison = table(&mut session, names);
  assert_eq!(comparison.parameter_names, ["intercept", "w", "x"]);
  assert!(comparison.models[0].sample.weights.is_none());
  assert_eq!(
    comparison.models[1].sample.retained_indices,
    [3, 4, 5, 6, 7, 9]
  );
  assert_eq!(
    comparison.models[1].sample.weights.as_deref().unwrap(),
    [1., 2., 3., 1., 2., 1.]
  );
  assert_eq!(
    comparison.models[2].sample.weights.as_deref().unwrap(),
    [1., 0.5, 1. / 3., 1., 0.5, 1. / 3., 1., 0.5, 1. / 3., 1.]
  );
  run(&mut session, "replace w = 0");
  run(&mut session, "regress y x");
  assert!(!error(&mut session, "regress y x, gls(w)").is_empty());
  assert!(session.state().estimation.is_none());
  assert_eq!(table(&mut session, names), comparison);
}

#[test]
fn criteria_are_opt_in_and_classical_ols_does_not_count_a_profiled_scale() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  for (name, cmd) in [
    ("classic", "regress y x"),
    ("robust", "regress y x, robust"),
    ("binary", "probit y x"),
    ("logistic", "logit y x"),
  ] {
    run(&mut s, cmd);
    run(&mut s, &format!("estimates store {name}"));
  }
  let before = s.state();
  let plain = table(&mut s, "classic binary logistic");
  assert!(plain.criteria.is_none());
  let request = table(&mut s, "classic binary logistic, criteria");
  assert_eq!(plain.models, request.models);
  for (r, c) in request.models.iter().zip(request.criteria.unwrap()) {
    assert_eq!(r.name, c.name);
    assert_eq!(c.parameter_count, 2);
    let ll = r.log_likelihood.unwrap();
    assert!((c.aic.unwrap() - (4.0 - 2.0 * ll)).abs() < 1e-12);
    assert!((c.bic.unwrap() - (2.0 * 10_f64.ln() - 2.0 * ll)).abs() < 1e-12);
  }
  assert!(error(&mut s, "estimates table robust classic, criteria").contains("classical OLS"));
  assert_eq!(s.state(), before);
}

#[test]
fn retained_condition_uses_expanded_fit_time_design_precision_and_structural_iv_columns() {
  // Base R svd on sweep(X * sqrt(precision), 2, column_lengths, "/").
  let fixture = Fixture::new();
  for (fit, estimator, kappa, columns, constant) in [
    (
      "regress y x if x > 0, wls(w) robust",
      "wls",
      4.981651096842652,
      2,
      true,
    ),
    (
      "regress y x, gls(w) cluster(g)",
      "gls",
      1.483824049878314,
      2,
      true,
    ),
    (
      "ivregress 2sls y w, endog(x) iv(z) cluster(g)",
      "2sls",
      5.132789041816196,
      3,
      true,
    ),
    ("regress y i.z##c.x", "ols", 3.662304560929215, 4, true),
    (
      "regress y w x, noconstant",
      "ols",
      1.560684381801957,
      2,
      false,
    ),
  ] {
    let mut s = fixture.load();
    run(&mut s, fit);
    run(&mut s, "estimates store original");
    let before = s.state();
    let ExecutionResult::Condition(r) = run(&mut s, "estat condition") else {
      panic!()
    };
    assert_eq!(r.source, tabdat_runtime::ConditionSource::Retained);
    assert_eq!(r.estimator.as_deref(), Some(estimator));
    assert_eq!(
      r.weight_variable.as_deref(),
      matches!(estimator, "wls" | "gls").then_some("w")
    );
    assert_eq!(r.include_intercept, constant);
    assert_eq!(r.total_observations, 10);
    assert_eq!(r.eligible_rows, None);
    assert_eq!(r.diagnostics.rank, columns);
    assert_eq!(r.parameter_names.len(), columns);
    assert!(
      (r.diagnostics.condition_number.unwrap() - kappa).abs() < 6e-14,
      "{fit}"
    );
    if estimator == "wls" {
      assert_eq!(r.retained_indices, [3, 4, 5, 6, 7, 9]);
    }
    if estimator == "2sls" {
      assert!(!r.parameter_names.iter().any(|v| v == "z"));
    }
    assert_eq!(s.state(), before);
    run(&mut s, "replace w = 0");
    run(&mut s, "replace x = 0");
    let edited = s.state();
    assert_eq!(
      run(&mut s, "estat condition"),
      ExecutionResult::Condition(r)
    );
    assert!(error(&mut s, "condition x").contains("zero column"));
    assert_eq!(s.state(), edited);
    run(&mut s, "estimates table original");
  }
}

#[test]
fn retained_condition_failures_leave_ineligible_fits_untouched() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  for cmd in ["describe", "regress y x, noconstant", "logit y x"] {
    run(&mut s, cmd);
    let before = s.state();
    assert!(!error(&mut s, "estat condition").is_empty());
    assert_eq!(s.state(), before);
  }
  run(&mut s, "predict probability, pr");
}

#[test]
fn hettest_uses_fit_time_fitted_values_and_expanded_interactions() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  run(&mut s, "regress y i.z##c.x if x != 0");
  run(&mut s, "estimates store stored");
  let before = s.state();
  let commands = [
    ("", 0.1159812752469384, 0.7334346677846907),
    (", iid", 0.5964664802647647, 0.439929408728776),
    (", fstat", 0.496846398249971, 0.503660103694729),
    (", rhs", 0.3708147446299158, 0.9462032506183718),
    (", iid rhs", 1.9070196037141958, 0.5919275581996539),
    (", rhs fstat", 0.4481002101535002, 0.7295267755813037),
  ];
  let mut saved = Vec::new();
  for (opts, expected, p) in commands {
    let result = run(&mut s, &format!("hettest{opts}"));
    assert_eq!(result, run(&mut s, &format!("estat hettest{opts}")));
    let ExecutionResult::HetTest(ref r) = result else {
      panic!()
    };
    let q = if opts.contains("rhs") { 3 } else { 1 };
    assert_eq!(r.rhs, opts.contains("rhs"));
    assert_eq!(r.directions.len(), q);
    assert_eq!(r.test.observation_count, 9);
    assert_eq!(r.test.df_numerator, q);
    assert_eq!(
      r.test.df_denominator,
      opts.contains("fstat").then_some(8 - q)
    );
    assert!((r.test.statistic - expected).abs() < 1e-13, "{r:?}");
    assert!((r.test.p_value - p).abs() < 2e-13);
    assert_eq!(r.sample.retained_indices, [0, 1, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(s.state(), before);
    saved.push(result);
  }
  run(&mut s, "replace y = 0");
  run(&mut s, "replace x = 1");
  let edited = s.state();
  for ((opts, _, _), expected) in commands.into_iter().zip(saved) {
    assert_eq!(run(&mut s, &format!("hettest{opts}")), expected);
  }
  assert_eq!(s.state(), edited);
  run(&mut s, "estimates table stored");
}

#[test]
fn hettest_fails_atomically_outside_its_fit_contract() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  for fit in [
    "describe",
    "regress y x, robust",
    "regress y x, cluster(g)",
    "regress y x, wls(w)",
    "regress y x, gls(w)",
    "regress y x, noconstant",
    "ivregress 2sls y w, endog(x) iv(z)",
    "logit y x",
  ] {
    run(&mut s, fit);
    let state = s.state();
    for text in ["hettest", "estat hettest, rhs iid"] {
      assert!(error(&mut s, text).contains("OLS"), "{fit}");
      assert_eq!(s.state(), state);
    }
  }
  run(&mut s, "predict probability, pr");
}

#[test]
fn saved_linear_sums_use_fit_time_weights_centering_and_structural_iv_residuals() {
  // Base R weighted lm or, for the just-identified IV model,
  // solve(crossprod(Z,X),crossprod(Z,y)) followed by structural errors.
  let fixture = Fixture::new();
  let mut s = fixture.load();
  for (name, cmd, tss, rss) in [
    ("ols", "regress y x, robust", 2.5, 2.22943722943723),
    ("origin", "regress y x, noconstant", 5., 3.714285714285714),
    (
      "weighted",
      "regress y x if x > 0, wls(w)",
      2.4,
      2.257142857142857,
    ),
    (
      "gls",
      "regress y x, gls(w) cluster(g)",
      1.5726495726495726,
      1.292913081090926,
    ),
    (
      "iv",
      "ivregress 2sls y w, endog(x) iv(z) cluster(g)",
      2.5,
      256.28099173553653,
    ),
  ] {
    run(&mut s, cmd);
    run(&mut s, &format!("estimates store {name}"));
    let before = s.state();
    let saved = table(&mut s, name).models.remove(0);
    let sums = saved.linear_sums_of_squares.unwrap();
    assert_eq!(s.state(), before);
    assert!((sums.total - tss).abs() < 2e-14);
    // The weak fixture leaves little projected variation in x.
    assert!(
      (sums.residual - rss).abs() <= 1e-13 * rss,
      "{name} {sums:?}"
    );
    assert_eq!(sums.model, sums.total - sums.residual);
    assert!(
      (sums.residual - saved.root_mse.unwrap().powi(2) * saved.df_residual.unwrap() as f64).abs()
        < 1e-12
    );
    if name == "iv" {
      assert!(sums.model < -250.);
      assert_eq!(saved.df_residual, Some(7));
      assert_eq!(saved.inference_degrees_of_freedom, Some(4));
    }
    let mut legacy = serde_json::to_value(&saved).unwrap();
    legacy
      .as_object_mut()
      .unwrap()
      .remove("linear_sums_of_squares");
    let decoded: tabdat_domain::EstimateSnapshot = serde_json::from_value(legacy).unwrap();
    assert_eq!(decoded.linear_sums_of_squares, None);
    assert!(
      serde_json::to_value(decoded)
        .unwrap()
        .get("linear_sums_of_squares")
        .is_none()
    );
  }
  let names = "ols origin weighted gls iv";
  let before = table(&mut s, names);
  run(&mut s, "replace y = 0");
  run(&mut s, "replace w = 0");
  assert_eq!(table(&mut s, names), before);
}

#[test]
fn gmm_reports_keep_the_fixed_weight_roles_and_original_units_across_mutations() {
  use tabdat_domain::LinearReportSpecification::TwoStepGmm;
  let f = Fixture::new();
  fs::write(
    f.0.join("data.csv"),
    include_str!("../../tabdat-stats/tests/fixtures/cluster_gmm/data.csv"),
  )
  .unwrap();
  let mut s = f.load();
  run(&mut s, "generate w = z2 * z2");
  run(&mut s, "ivregress 2sls y w, endog(x) iv(z1 z2) robust");
  run(&mut s, "estimates store pilot");
  let ExecutionResult::LinearGmm(row) = run(&mut s, "ivregress gmm y w, endog(x) iv(z1 z2) robust")
  else {
    panic!()
  };
  run(&mut s, "estimates store rowgmm");
  let ExecutionResult::ClusterGmm(book) = run(
    &mut s,
    "ivregress gmm y, endog(x) iv(z1 z2) noconstant cluster(id)",
  ) else {
    panic!()
  };
  run(&mut s, "estimates store book");
  let ExecutionResult::LinearGmm(exact) =
    run(&mut s, "ivregress gmm y w, endog(x) iv(z1) cluster(id)")
  else {
    panic!()
  };
  let current = s.state().estimation;
  run(&mut s, "estimates store exactgmm");
  assert_eq!(s.state().estimation, current);
  let want = table(&mut s, "book exactgmm pilot rowgmm");
  assert_eq!(want.parameter_names, ["x", "intercept", "w"]);
  for (i, fit, cov) in [
    (0, &book, "fixed_weight_sandwich_cr0"),
    (1, &exact, "fixed_weight_sandwich_cr0"),
    (3, &row, "fixed_weight_sandwich_hc0"),
  ] {
    let saved = &want.models[i];
    assert_eq!(saved.estimator, "two_step_linear_gmm");
    assert_eq!(&saved.sample, &fit.sample);
    assert_eq!(saved.covariance, cov);
    assert_eq!(saved.covariance_matrix, fit.result.fixed_covariance);
    assert_eq!(saved.reference_distribution, "asymptotic_standard_normal");
    assert_eq!(saved.inference_degrees_of_freedom, None);
    assert_eq!(saved.cluster_variable, fit.cluster_variable);
    assert_eq!(
      saved.cluster_count,
      fit.cluster_variable.as_ref().map(|_| 16)
    );
    assert_eq!(
      saved.linear_specification,
      Some(TwoStepGmm {
        exogenous: fit.exogenous.clone(),
        endogenous: vec!["x".into()],
        instruments: fit.instruments.clone(),
        hansen_j: fit.hansen_j()
      })
    );
    assert!(
      saved.linear_sums_of_squares.is_none()
        && saved.log_likelihood.is_none()
        && saved.root_mse.is_none()
        && saved.r_squared.is_none()
        && saved.df_residual.is_none()
    );
    for (a, b) in saved.coefficients.iter().zip(fit.result.estimates()) {
      assert_eq!(a.name, b.name);
      assert_eq!(a.value, b.value);
      assert_eq!(a.standard_error, Some(b.standard_error));
      assert_eq!(a.statistic, Some(b.statistic));
      assert_eq!(a.p_value, Some(b.p_value));
    }
  }
  assert_eq!(want.models[2].reference_distribution, "student_t");
  assert_ne!(
    want.models[0].covariance_matrix,
    book.result.updated_covariance
  );
  assert!(exact.hansen_j().is_none());
  run(&mut s, "drop z1 z2 id");
  run(&mut s, "replace y = 42");
  let before = s.state();
  for cmd in [
    "estimates store book",
    "estimates table pilot rowgmm, criteria",
    "estimates store wrong, covariance(working)",
  ] {
    error(&mut s, cmd);
    assert_eq!(s.state(), before);
  }
  error(&mut s, "ivregress gmm y, endog(x) iv(z1) robust");
  assert!(s.state().estimation.is_none());
  assert_eq!(table(&mut s, "book exactgmm pilot rowgmm"), want);
}

#[test]
fn into_creates_an_inactive_stable_relation_preserving_fit_order_and_nulls() {
  use tabdat_domain::CellValue::{Float, Null, SignedInteger, Text};
  let fixture = Fixture::new();
  let mut s = fixture.load();
  run(&mut s, "label variable x \"Price score\"");
  run(&mut s, "regress y x z, cluster(g)");
  run(&mut s, "estimates store OLS");
  run(&mut s, "probit y x, robust");
  run(&mut s, "estimates store binary");
  let expected = table(&mut s, "binary OLS");
  let old = serde_json::to_value(&expected).unwrap();
  assert!(old.get("coefficient_table").is_none());
  assert_eq!(
    serde_json::from_value::<tabdat_domain::EstimateTableResult>(old).unwrap(),
    expected
  );
  let rows = run(&mut s, "head 20");
  let state = s.state();
  let mut published = table(&mut s, "binary OLS, into(결과)");
  let dataset = published.coefficient_table.take().unwrap();
  assert_eq!(published, expected);
  assert_eq!(dataset.row_count, 5);
  assert_eq!(dataset.columns.len(), 23);
  let mut after = s.state();
  assert_eq!(after.named_tables.remove("결과"), Some(dataset.clone()));
  assert_eq!(after, state);
  assert_eq!(run(&mut s, "head 20"), rows);
  run(&mut s, "predict p, pr");
  run(&mut s, "estimates drop binary OLS");
  run(&mut s, "use 결과");
  let ExecutionResult::Head(data) = run(&mut s, "head 20") else {
    panic!()
  };
  assert_eq!(
    data.columns,
    dataset
      .columns
      .iter()
      .map(|c| c.name.clone())
      .collect::<Vec<_>>()
  );
  let mut rows = data.rows.iter();
  for (i, m) in expected.models.iter().enumerate() {
    for (j, c) in m.coefficients.iter().enumerate() {
      let row = rows.next().unwrap();
      assert_eq!(row[0], SignedInteger(i as i128));
      assert_eq!(row[1], Text(m.name.clone()));
      assert_eq!(row[2], Text(m.estimator.clone()));
      assert_eq!(row[3], Text(m.outcome.clone()));
      assert_eq!(row[4], Text(m.covariance.clone()));
      assert_eq!(row[5], Text(m.reference_distribution.clone()));
      assert_eq!(row[8], SignedInteger(10));
      assert_eq!(row[11], SignedInteger(j as i128));
      assert_eq!(row[12], Text(c.name.clone()));
      assert_eq!(row[13], Float(c.value));
      assert_eq!(row[14], Float(c.standard_error.unwrap()));
      assert_eq!(row[15], Float(c.statistic.unwrap()));
      assert_eq!(row[16], Float(c.p_value.unwrap()));
      if i == 0 {
        assert_eq!(&row[6..8], &[Null, Null]);
        assert_eq!(&row[9..11], &[Null, Null]);
        assert!(row[17..].iter().all(|value| *value == Null));
      } else {
        assert_eq!(&row[6..8], &[Text("g".into()), SignedInteger(5)]);
        assert_eq!(&row[9..11], &[SignedInteger(4), SignedInteger(7)]);
        let ss = m.linear_sums_of_squares.unwrap();
        assert_eq!(
          &row[17..],
          &[
            Text("linear".into()),
            SignedInteger(10),
            Float(m.r_squared.unwrap()),
            Float(m.root_mse.unwrap()),
            Float(ss.total),
            Float(ss.residual)
          ]
        );
      }
    }
  }
  assert_eq!(rows.next(), None);
}

#[test]
fn invalid_table_requests_preserve_prior_data_registry_and_typed_state() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  run(&mut s, "regress y z");
  run(&mut s, "estimates store M");
  table(&mut s, "M, into(fits)");
  let before = s.state();
  for command in [
    "estimates table M, into(fits)",
    "estimates table M absent, into(fresh)",
  ] {
    assert!(error(&mut s, command).contains("estimates"));
    assert_eq!(s.state(), before);
  }
  for (names, name) in [
    (vec!["M"], "active"),
    (vec!["M"; 9], "new_table"),
    (vec!["M", "M"], "new_table"),
  ] {
    let invalid = Command::Estimates {
      command: EstimatesCommand::TableInto {
        reports: names.into_iter().map(String::from).collect(),
        table_name: name.into(),
      },
    };
    assert!(s.execute(invalid).is_err());
    assert_eq!(s.state(), before);
  }
  table(&mut s, "M, into(Fits)");
  table(&mut s, "M, into(fresh)");
  run(&mut s, "use fits");
  let first = run(&mut s, "head 3");
  for name in ["Fits", "fresh"] {
    run(&mut s, &format!("use {name}"));
    assert_eq!(run(&mut s, "head 3"), first);
  }
}
