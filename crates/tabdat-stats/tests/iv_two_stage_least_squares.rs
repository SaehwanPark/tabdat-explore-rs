use tabdat_stats::{
  CovarianceType, EstimationSample, InstrumentalVariablesProblem, IvOptions, StatsError,
  anderson_rubin_test, fit_two_stage_least_squares,
};

fn close(actual: f64, expected: f64) {
  assert!(
    (actual - expected).abs() < 1e-8,
    "expected {expected:.12}, got {actual:.12}"
  );
}

fn reference_problem() -> InstrumentalVariablesProblem {
  let n = 60;
  let mut exogenous = Vec::with_capacity(n);
  let mut endogenous = Vec::with_capacity(n);
  let mut instruments = Vec::with_capacity(n);
  let mut response = Vec::with_capacity(n);
  let mut cluster_groups = Vec::with_capacity(n);

  for index in 1..=n {
    let i = index as f64;
    let w = (i / 7.0).sin() + i / 90.0;
    let z1 = (i / 5.0).cos() + i / 70.0;
    let z2 = (i / 11.0).sin() - (i / 13.0).cos() + i / 200.0;
    let v1 = (i / 3.0).sin() + (i / 9.0).cos();
    let v2 = (i / 4.0).cos() - (i / 6.0).sin();
    let x1 = 0.3 + 0.4 * w + 0.9 * z1 + 0.2 * z2 + v1;
    let x2 = -0.2 + 0.2 * w - 0.3 * z1 + 1.1 * z2 + v2;
    let y =
      1.2 + 0.5 * w + 1.7 * x1 - 0.6 * x2 + (i / 1.7).sin() + (i / 2.3).cos() + (i / 5.9).sin();
    exogenous.push(vec![w]);
    endogenous.push(vec![x1, x2]);
    instruments.push(vec![z1, z2]);
    response.push(y);
    cluster_groups.push(format!("g{}", (index - 1) / 5));
  }

  InstrumentalVariablesProblem {
    outcome: "y".into(),
    exogenous_names: vec!["w".into()],
    endogenous_names: vec!["x1".into(), "x2".into()],
    instrument_names: vec!["z1".into(), "z2".into()],
    response,
    exogenous,
    endogenous,
    instruments,
    include_intercept: true,
    sample: Some(
      EstimationSample::new((0..n).collect(), n, 0, None, Some(cluster_groups)).unwrap(),
    ),
  }
}

#[test]
fn two_endogenous_regressors_match_independent_r_reference() {
  // Reference: tests/fixtures/iv_two_stage_least_squares_reference.R (R 4.6.1).
  let problem = reference_problem();
  let classical = fit_two_stage_least_squares(&problem, &IvOptions::default()).unwrap();
  assert_eq!(
    classical.regression.parameter_names,
    ["intercept", "w", "x1", "x2"]
  );
  assert_eq!(classical.regression.fit_statistics.observation_count, 60);
  assert_eq!(classical.regression.fit_statistics.degrees_of_freedom, 56);
  for (coefficient, expected) in classical.regression.coefficients.iter().zip([
    1.79978251178494,
    0.49573876410341,
    1.43920781503306,
    -1.39990592983552,
  ]) {
    close(coefficient.value, expected);
  }
  for (coefficient, expected) in classical.regression.coefficients.iter().zip([
    0.33823320989461,
    0.29268754864960,
    0.20893192110474,
    0.27176608904457,
  ]) {
    close(coefficient.standard_error.unwrap(), expected);
  }
  assert_eq!(classical.first_stage.len(), 2);
  for (diagnostic, (expected_f, expected_partial_r2)) in classical.first_stage.iter().zip([
    (56.6351625385778, 0.6691682374068),
    (20.50542024171924, 0.42274492499052),
  ]) {
    assert_eq!(diagnostic.numerator_df, 2);
    assert_eq!(diagnostic.denominator_df, 56);
    close(diagnostic.f_statistic.unwrap(), expected_f);
    close(diagnostic.partial_r_squared.unwrap(), expected_partial_r2);
  }

  for (diagnostic, expected) in classical
    .first_stage
    .iter()
    .zip([0.46058071111269, 0.29097041265132])
  {
    close(diagnostic.shea_partial_r_squared.unwrap(), expected);
  }

  let robust = fit_two_stage_least_squares(
    &problem,
    &IvOptions {
      covariance_type: CovarianceType::RobustHc1,
    },
  )
  .unwrap();
  for (coefficient, expected) in robust.regression.coefficients.iter().zip([
    0.34043925118168,
    0.26737827214256,
    0.17393281558833,
    0.26258134979964,
  ]) {
    close(coefficient.standard_error.unwrap(), expected);
  }

  let clustered = fit_two_stage_least_squares(
    &problem,
    &IvOptions {
      covariance_type: CovarianceType::Cluster("group".into()),
    },
  )
  .unwrap();
  for ((classical, robust), clustered) in classical
    .first_stage
    .iter()
    .zip(&robust.first_stage)
    .zip(&clustered.first_stage)
  {
    assert_eq!(
      classical.shea_partial_r_squared,
      robust.shea_partial_r_squared
    );
    assert_eq!(
      classical.shea_partial_r_squared,
      clustered.shea_partial_r_squared
    );
  }
  for (coefficient, expected) in clustered.regression.coefficients.iter().zip([
    0.57024986793111,
    0.44391982639610,
    0.22706712234890,
    0.43337204386643,
  ]) {
    close(coefficient.standard_error.unwrap(), expected);
  }
}

#[test]
fn shea_handles_no_intercept_and_is_independent_of_the_outcome() {
  let mut problem = reference_problem();
  problem.include_intercept = false;
  let fit = fit_two_stage_least_squares(&problem, &IvOptions::default()).unwrap();
  for (diagnostic, expected) in fit
    .first_stage
    .iter()
    .zip([0.63244977946811, 0.41428783098388])
  {
    close(diagnostic.shea_partial_r_squared.unwrap(), expected);
  }
  // Constant/zero outcomes must not turn a design diagnostic into 0/0.
  for outcome in [0.0, 3.0] {
    problem.response.fill(outcome);
    let changed = fit_two_stage_least_squares(&problem, &IvOptions::default()).unwrap();
    for (before, after) in fit.first_stage.iter().zip(changed.first_stage) {
      close(
        after.shea_partial_r_squared.unwrap(),
        before.shea_partial_r_squared.unwrap(),
      );
    }
  }
}

#[test]
fn single_endogenous_shea_equals_ordinary_partial_r_squared() {
  let mut problem = reference_problem();
  problem.endogenous_names.pop();
  for row in &mut problem.endogenous {
    row.pop();
  }
  // Two excluded instruments for one endogenous regressor: overidentified design.
  for intercept in [true, false] {
    problem.include_intercept = intercept;
    let fit = fit_two_stage_least_squares(&problem, &IvOptions::default()).unwrap();
    let diagnostic = &fit.first_stage[0];
    close(
      diagnostic.shea_partial_r_squared.unwrap(),
      diagnostic.partial_r_squared.unwrap(),
    );
  }
}

#[test]
fn two_stage_least_squares_rejects_underidentification_and_rank_failure() {
  let mut underidentified = reference_problem();
  underidentified.instrument_names.pop();
  for row in &mut underidentified.instruments {
    row.pop();
  }
  assert!(matches!(
    fit_two_stage_least_squares(&underidentified, &IvOptions::default()),
    Err(StatsError::Underidentified {
      endogenous_regressors: 2,
      excluded_instruments: 1
    })
  ));

  let mut rank_deficient = reference_problem();
  for row in &mut rank_deficient.instruments {
    row[1] = row[0];
  }
  assert!(matches!(
    fit_two_stage_least_squares(&rank_deficient, &IvOptions::default()),
    Err(StatsError::SingularMatrix(_))
  ));
}

#[test]
fn anderson_rubin_matches_independent_r_auxiliary_regressions() {
  let mut problem = reference_problem();
  // R 4.6.1: fixtures/anderson_rubin_reference.R, stats::lm/anova.
  for (null, expected_f, expected_p) in [
    ([1.7, -0.6], 5.422_721_819_930_05, 0.00703483761854517),
    ([0.0, 0.0], 48.5717213299665, 5.84129841873989e-13),
  ] {
    let result = anderson_rubin_test(&problem, &null).unwrap();
    assert_eq!(result.endogenous, ["x1", "x2"]);
    assert_eq!(result.null_values, null);
    assert_eq!(result.observation_count, 60);
    assert_eq!((result.numerator_df, result.denominator_df), (2, 56));
    close(result.statistic, expected_f);
    assert!((result.p_value - expected_p).abs() < expected_p * 1e-8 + 1e-16);
  }
  problem.include_intercept = false;
  let result = anderson_rubin_test(&problem, &[1.7, -0.6]).unwrap();
  close(result.statistic, 5.980_243_980_002_168);
  close(result.p_value, 0.00438858080705134);
  assert_eq!(result.denominator_df, 57);
  problem.exogenous_names.clear();
  for row in &mut problem.exogenous {
    row.clear();
  }
  let result = anderson_rubin_test(&problem, &[1.7, -0.6]).unwrap();
  close(result.statistic, 1.445372093898745);
  close(result.p_value, 0.244019559181223);
  assert_eq!(result.denominator_df, 58);
  problem = reference_problem();
  problem.endogenous_names.pop();
  for row in &mut problem.endogenous {
    row.pop();
  }
  let result = anderson_rubin_test(&problem, &[1.7]).unwrap();
  assert_eq!(result.numerator_df, 2);
  close(result.statistic, 13.5321584392006);
  close(result.p_value, 1.60567933602485e-5);
}

#[test]
fn anderson_rubin_does_not_divide_by_first_stage_relevance() {
  let mut problem = reference_problem();
  let baseline = anderson_rubin_test(&problem, &[0.0, 0.0]).unwrap();
  for strength in [1e-8, 0.0] {
    for row in &mut problem.endogenous {
      for value in row {
        *value *= strength;
      }
    }
    let result = anderson_rubin_test(&problem, &[0.0, 0.0]).unwrap();
    assert_eq!(result, baseline);
  }
}

#[test]
fn anderson_rubin_rejects_invalid_nulls_and_undefined_auxiliary_variance() {
  let mut problem = reference_problem();
  assert!(anderson_rubin_test(&problem, &[0.0]).is_err());
  assert!(anderson_rubin_test(&problem, &[f64::NAN, 0.0]).is_err());
  assert!(anderson_rubin_test(&problem, &[f64::MAX, f64::MAX]).is_err());
  let mut large_outcome = problem.clone();
  for value in &mut large_outcome.response {
    *value *= 1e200;
  }
  assert!(anderson_rubin_test(&large_outcome, &[0.0, 0.0]).is_err());
  for row in &mut problem.instruments {
    row[1] = row[0];
  }
  assert!(matches!(
    anderson_rubin_test(&problem, &[0.0, 0.0]),
    Err(StatsError::SingularMatrix(_))
  ));
  problem = reference_problem();
  problem.sample = None;
  problem.response.truncate(5);
  problem.exogenous.truncate(5);
  problem.endogenous.truncate(5);
  problem.instruments.truncate(5);
  problem.instrument_names.push("z3".into());
  for (index, row) in problem.instruments.iter_mut().enumerate() {
    row.push((index as f64).powi(2));
  }
  assert!(matches!(
    anderson_rubin_test(&problem, &[0.0, 0.0]),
    Err(StatsError::ZeroDegreesOfFreedom { .. })
  ));
  problem = reference_problem();
  problem.response.fill(0.0);
  assert!(matches!(
    anderson_rubin_test(&problem, &[0.0, 0.0]),
    Err(StatsError::IncompatibleHypothesis(_))
  ));
}

#[test]
fn clustered_two_stage_least_squares_requires_two_sample_clusters() {
  let mut problem = reference_problem();
  let sample = problem.sample.as_mut().unwrap();
  sample.cluster_groups = Some(vec!["one".to_owned(); sample.retained_count()]);
  assert!(matches!(
    fit_two_stage_least_squares(
      &problem,
      &IvOptions {
        covariance_type: CovarianceType::Cluster("group".into()),
      }
    ),
    Err(StatsError::InsufficientObservations(_))
  ));
}

fn overidentified_stages() -> InstrumentalVariablesProblem {
  let mut p = reference_problem();
  p.instrument_names.push("z3".into());
  for (i, row) in p.instruments.iter_mut().enumerate() {
    let t = (i + 1) as f64;
    row.push((t / 2.6).sin() + (t / 1.8).cos());
  }
  p
}

fn stage_match(actual: f64, expected: f64) {
  // R LAPACK eigenvalues on cross-products vs QR and Jacobi. Relative
  // even for tiny F tails, which must not round to zero.
  assert!(
    (actual - expected).abs() < 2e-10 * expected.abs(),
    "{actual} vs {expected}"
  );
}

#[test]
fn first_stage_report_matches_independent_r_all_covariances() {
  // tests/fixtures/first_stage_report.R. 5 auxiliary parameters vs 4 structural.
  let p = overidentified_stages();
  let mut rows = vec![];
  for (cov, fs, ps, correction, denom) in [
    (
      CovarianceType::NonRobust,
      [37.15895362530116, 13.73779540289959],
      [2.933209224660542e-13, 8.408359257360958e-7],
      1.,
      55,
    ),
    (
      CovarianceType::RobustHc1,
      [42.92463559376528, 10.25521002434502],
      [1.977571081410957e-14, 1.829153174695591e-5],
      60. / 55.,
      55,
    ),
    (
      CovarianceType::Cluster("group".into()),
      [22.609554792581815, 2.658014251292421],
      [5.237903304962872e-5, 0.1001754901618095],
      12. / 11. * 59. / 55.,
      11,
    ),
  ] {
    let r = tabdat_stats::first_stage_report(&p, &cov).unwrap();
    assert_eq!(r.sample, *p.sample.as_ref().unwrap());
    assert_eq!(r.excluded_instruments, p.instrument_names);
    assert_eq!(r.exogenous, p.exogenous_names);
    assert_eq!(
      (
        r.observation_count,
        r.auxiliary_parameter_count,
        r.residual_df
      ),
      (60, 5, 55)
    );
    assert_eq!((r.numerator_df, r.denominator_df), (3, denom));
    assert_eq!(r.cluster_group_count, (denom == 11).then_some(12));
    stage_match(r.covariance_correction, correction);
    if cov == CovarianceType::NonRobust {
      stage_match(r.minimum_eigenvalue.unwrap(), 6.731685126831485);
      assert!(r.minimum_eigenvalue_unavailable_reason.is_none());
    } else {
      assert!(r.minimum_eigenvalue.is_none());
      assert_eq!(
        r.minimum_eigenvalue_unavailable_reason.as_deref(),
        Some("requires_homoskedastic_covariance")
      );
    }
    assert_eq!(r.rows.len(), 2);
    let inline = fit_two_stage_least_squares(
      &p,
      &IvOptions {
        covariance_type: cov,
      },
    )
    .unwrap();
    for (i, x) in r.rows.iter().enumerate() {
      assert_eq!(x.endogenous, p.endogenous_names[i]);
      assert_eq!(x.partial_r_squared, inline.first_stage[i].partial_r_squared);
      assert_eq!(
        x.shea_partial_r_squared,
        inline.first_stage[i].shea_partial_r_squared
      );
      stage_match(
        inline.first_stage[i].f_statistic.unwrap(),
        [37.15895362530116, 13.73779540289959][i],
      );
      assert!(x.unavailable_reason.is_none());
      stage_match(x.f_statistic.unwrap(), fs[i]);
      stage_match(x.p_value.unwrap(), ps[i]);
      stage_match(
        x.r_squared.unwrap(),
        [0.7144439765628205, 0.5735222395302049][i],
      );
      stage_match(
        x.adjusted_r_squared.unwrap(),
        [0.6936762657673894, 0.5425056751324016][i],
      );
      stage_match(
        x.partial_r_squared.unwrap(),
        [0.6696237560546114, 0.4283539726925505][i],
      );
      stage_match(
        x.shea_partial_r_squared.unwrap(),
        [0.4618129059286352, 0.2954187199999658][i],
      );
      stage_match(
        x.adjusted_shea_partial_r_squared.unwrap(),
        [0.4329814544605264, 0.2576732942856783][i],
      );
    }
    rows.push(r.rows);
  }
  assert_ne!(rows[0], rows[1]);
}

#[test]
fn first_stage_root_invariant_to_units_bases_and_structural_outcome() {
  let mut p = overidentified_stages();
  p.response.fill(0.);
  for row in &mut p.instruments {
    row[2] -= 2. * row[0];
    row[0] *= -1e3;
    row.swap(1, 2);
  }
  for row in &mut p.endogenous {
    row[0] += 4. * row[1];
    row[1] *= 1e-4;
    row.swap(0, 1);
  }
  let r = tabdat_stats::first_stage_report(&p, &CovarianceType::NonRobust).unwrap();
  stage_match(r.minimum_eigenvalue.unwrap(), 6.731685126831485);
}

#[test]
fn first_stage_without_included_columns_or_intercept_matches_r() {
  let mut p = reference_problem();
  p.include_intercept = false;
  p.exogenous_names.clear();
  p.exogenous.iter_mut().for_each(Vec::clear);
  p.sample = None;
  let r = tabdat_stats::first_stage_report(&p, &CovarianceType::NonRobust).unwrap();
  assert_eq!(r.denominator_df, 58);
  stage_match(r.minimum_eigenvalue.unwrap(), 17.23075155703934);
  stage_match(
    r.rows[0].adjusted_shea_partial_r_squared.unwrap(),
    0.4340304843223396,
  );
  stage_match(
    r.rows[1].adjusted_shea_partial_r_squared.unwrap(),
    0.4196511948524022,
  );
  for row in r.rows {
    stage_match(row.r_squared.unwrap(), row.partial_r_squared.unwrap());
  }
  p.endogenous_names.truncate(1);
  for row in &mut p.endogenous {
    row.truncate(1);
  }
  let r = tabdat_stats::first_stage_report(&p, &CovarianceType::NonRobust).unwrap();
  assert_eq!(r.minimum_eigenvalue, r.rows[0].f_statistic);
  stage_match(r.minimum_eigenvalue.unwrap(), 21.41914950971244);
  assert!(tabdat_stats::first_stage_report(&p, &CovarianceType::Cluster("g".into())).is_err());
}

#[test]
fn first_stage_distinguishes_singular_errors_and_unavailable_wald_from_zero() {
  let mut p = overidentified_stages();
  p.sample.as_mut().unwrap().cluster_groups = Some((0..60).map(|i| (i % 3).to_string()).collect());
  let r = tabdat_stats::first_stage_report(&p, &CovarianceType::Cluster("g".into())).unwrap();
  for row in &r.rows {
    assert!(row.f_statistic.is_none() && row.p_value.is_none() && row.partial_r_squared.is_some());
    assert_eq!(
      row.unavailable_reason.as_deref(),
      Some("insufficient_cluster_rank")
    );
  }
  for (row, z) in p.endogenous.iter_mut().zip(&p.instruments) {
    row[1] = 2. * row[0] + z[0];
  }
  let r = tabdat_stats::first_stage_report(&p, &CovarianceType::NonRobust).unwrap();
  assert!(r.minimum_eigenvalue.is_none());
  assert_eq!(
    r.minimum_eigenvalue_unavailable_reason.as_deref(),
    Some("singular_first_stage_residuals")
  );
  assert!(r.rows.iter().all(|row| row.f_statistic.is_some()));
  for (row, z) in p.endogenous.iter_mut().zip(&p.instruments) {
    row[1] = z[0];
  }
  let r = tabdat_stats::first_stage_report(&p, &CovarianceType::NonRobust).unwrap();
  assert!(r.minimum_eigenvalue.is_none());
  assert_eq!(
    r.rows[1].unavailable_reason.as_deref(),
    Some("zero_first_stage_residual_variance")
  );
  assert_eq!(r.rows[1].partial_r_squared, Some(1.));
  assert!(r.rows[1].p_value.is_none());
  p.instruments[0].pop();
  assert!(tabdat_stats::first_stage_report(&p, &CovarianceType::NonRobust).is_err());
}
