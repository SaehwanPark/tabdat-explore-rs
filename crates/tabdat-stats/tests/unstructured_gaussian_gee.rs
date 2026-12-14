use tabdat_stats::{
  EstimationProblem, EstimationSample, UnstructuredGaussianGeeOptions, bootstrap_ar1_gaussian_gee,
  fit_ar1_gaussian_gee, fit_unstructured_gaussian_gee,
};

fn synthetic(period_count: usize, group_count: usize) -> (EstimationProblem, Vec<usize>, Vec<f64>) {
  let mut response = Vec::new();
  let mut design = Vec::new();
  let mut keys = Vec::new();
  let mut retained = Vec::new();
  let mut periods = Vec::new();
  for group in 0..group_count {
    for period in 0..period_count {
      let x = (group as f64 * 0.17).sin() + period as f64 * 0.13;
      let seed = (group as u64 * 1_000_003 + period as u64 * 97_409 + 1) % 2_147_483_647;
      let uniform = (seed * 48_271 % 2_147_483_647) as f64 / 2_147_483_647.0;
      let noise = 0.5 * (uniform - 0.5);
      design.push(vec![x]);
      response.push(1.4 + 0.35 * x + noise);
      keys.push(format!("g{group:03}"));
      retained.push(group * period_count + period);
      periods.push(period);
    }
  }
  let n = response.len();
  let sample = EstimationSample::new(retained, n, 0, None, Some(keys)).unwrap();
  let problem = EstimationProblem::new("y", vec!["x".into()], response, design)
    .unwrap()
    .with_intercept_name("_cons")
    .with_sample(sample);
  (
    problem,
    periods,
    (0..period_count)
      .map(|period| period as f64 + 2000.0)
      .collect(),
  )
}

#[test]
fn ar1_rejects_both_singular_correlation_endpoints() {
  let (mut problem, periods, time_values) = synthetic(2, 15);
  for sign in [1.0_f64, -1.0] {
    for (index, &period) in periods.iter().enumerate() {
      let group = (index / 2) as f64 - 7.0;
      problem.design_matrix[index][0] = group;
      problem.response[index] =
        3.0 + 0.4 * group + sign.powi(period as i32) * (group * group - 56.0 / 3.0);
    }
    let error = fit_ar1_gaussian_gee(&problem, "id", "year", &time_values, &periods)
      .unwrap_err()
      .to_string();
    assert!(
      error.contains("singular or out of range"),
      "{sign}: {error}"
    );
  }
}

#[test]
fn ar1_bootstrap_repeated_groups_match_explicit_distinct_copies() {
  let (problem, periods, time_values) = synthetic(4, 80);
  let bootstrap =
    bootstrap_ar1_gaussian_gee(&problem, "id", "year", &time_values, &periods, 3, 10001).unwrap();
  let draws = &bootstrap.replicate_cluster_indices[0];
  assert!(
    draws
      .iter()
      .collect::<std::collections::BTreeSet<_>>()
      .len()
      < 80
  );
  let mut design = Vec::new();
  let mut response = Vec::new();
  let mut labels = Vec::new();
  for (copy, &group) in draws.iter().enumerate() {
    for period in 0..4 {
      let row = group * 4 + period;
      design.push(problem.design_matrix[row].clone());
      response.push(problem.response[row]);
      labels.push(format!("{copy:03}"));
    }
  }
  let n = response.len();
  let sample = EstimationSample::new((0..n).collect(), n, 0, None, Some(labels)).unwrap();
  let expanded = EstimationProblem::new("y", vec!["x".into()], response, design)
    .unwrap()
    .with_intercept_name("_cons")
    .with_sample(sample);
  let direct = fit_ar1_gaussian_gee(&expanded, "id", "year", &time_values, &periods).unwrap();
  assert!((direct.rho - bootstrap.replicate_rhos[0]).abs() < 1e-13);
  assert!((direct.fit.phi - bootstrap.replicate_phis[0]).abs() < 1e-13);
  for (coefficient, estimate) in direct
    .fit
    .working
    .coefficients
    .iter()
    .zip(&bootstrap.replicate_coefficients[0])
  {
    assert!((coefficient.value - estimate).abs() < 1e-13);
  }
}

#[test]
fn ar1_bootstrap_aborts_an_unidentified_replicate_without_redraw() {
  let (mut problem, periods, time_values) = synthetic(4, 3);
  for (index, row) in problem.design_matrix.iter_mut().enumerate() {
    row[0] = (index / 4) as f64;
  }
  // For seed 7 the independent Xoshiro oracle draws group 2 three times.
  // Its constant design is unidentified, although the pooled design has rank.
  let error = bootstrap_ar1_gaussian_gee(&problem, "id", "year", &time_values, &periods, 2, 7)
    .unwrap_err()
    .to_string();
  assert!(error.contains("replicate 1 failed"), "{error}");
}

#[test]
fn balanced_two_and_ten_period_panels_fit_with_symmetric_unit_diagonal_r() {
  for period_count in [2, 10] {
    let (problem, periods, time_values) = synthetic(period_count, 80);
    let fit = fit_unstructured_gaussian_gee(
      &problem,
      "id",
      "year",
      &time_values,
      &periods,
      &UnstructuredGaussianGeeOptions::default(),
    )
    .unwrap_or_else(|error| panic!("T={period_count}: {error}"));
    assert_eq!(fit.observation_count, 80 * period_count);
    assert_eq!(fit.group_count, 80);
    assert_eq!(fit.period_count, period_count);
    assert!(fit.phi.is_finite() && fit.phi > 0.0);
    assert!(fit.max_abs_scaled_score <= 1e-6);
    assert_eq!(fit.correlation_matrix.len(), period_count);
    for row in 0..period_count {
      assert_eq!(fit.correlation_matrix[row][row], 1.0);
      for column in 0..period_count {
        assert_eq!(
          fit.correlation_matrix[row][column],
          fit.correlation_matrix[column][row]
        );
      }
    }
    assert!(fit.working.covariance != fit.sandwich.covariance);
    assert_eq!(fit.fitted_means.len(), fit.observation_count);
    assert_eq!(
      fit.sample.retained_indices,
      (0..fit.observation_count).collect::<Vec<_>>()
    );
  }
}

#[test]
fn physical_row_permutation_preserves_fit_and_maps_fitted_values_to_that_order() {
  let (problem, periods, time_values) = synthetic(4, 100);
  let baseline = fit_unstructured_gaussian_gee(
    &problem,
    "id",
    "year",
    &time_values,
    &periods,
    &Default::default(),
  )
  .unwrap();
  let n = problem.response.len();
  let permutation = (0..n).rev().collect::<Vec<_>>();
  let response = permutation
    .iter()
    .map(|&index| problem.response[index])
    .collect::<Vec<_>>();
  let design = permutation
    .iter()
    .map(|&index| problem.design_matrix[index].clone())
    .collect::<Vec<_>>();
  let old_sample = problem.sample.as_ref().unwrap();
  let keys = permutation
    .iter()
    .map(|&index| old_sample.cluster_groups.as_ref().unwrap()[index].clone())
    .collect::<Vec<_>>();
  let sample = EstimationSample::new(permutation.clone(), n, 0, None, Some(keys)).unwrap();
  let permuted_problem = EstimationProblem::new("y", vec!["x".into()], response, design)
    .unwrap()
    .with_intercept_name("_cons")
    .with_sample(sample);
  let permuted_periods = permutation
    .iter()
    .map(|&index| periods[index])
    .collect::<Vec<_>>();
  let permuted = fit_unstructured_gaussian_gee(
    &permuted_problem,
    "id",
    "year",
    &time_values,
    &permuted_periods,
    &Default::default(),
  )
  .unwrap();
  for (actual, expected) in permuted
    .working
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .zip(
      baseline
        .working
        .coefficients
        .iter()
        .map(|coefficient| coefficient.value),
    )
  {
    assert!((actual - expected).abs() < 1e-10);
  }
  for (actual, expected) in permuted
    .correlation_matrix
    .iter()
    .flatten()
    .zip(baseline.correlation_matrix.iter().flatten())
  {
    assert!((actual - expected).abs() < 1e-10);
  }
  for (actual, source_index) in permuted.fitted_means.iter().zip(&permutation) {
    assert!((actual - baseline.fitted_means[*source_index]).abs() < 1e-10);
  }
}

#[test]
fn incomplete_duplicate_period_and_singular_r_fail_explicitly() {
  let (problem, mut periods, time_values) = synthetic(3, 40);
  let mut incomplete = periods.clone();
  incomplete[0] = 1;
  assert!(
    fit_unstructured_gaussian_gee(
      &problem,
      "id",
      "year",
      &time_values,
      &incomplete,
      &Default::default(),
    )
    .is_err()
  );

  periods.fill(0);
  assert!(
    fit_unstructured_gaussian_gee(
      &problem,
      "id",
      "year",
      &time_values,
      &periods,
      &Default::default(),
    )
    .is_err()
  );

  let group_count = 40;
  let period_count = 3;
  let mut response = Vec::new();
  let mut design = Vec::new();
  let mut keys = Vec::new();
  let mut indices = Vec::new();
  let mut time = Vec::new();
  for group in 0..group_count {
    for period in 0..period_count {
      let x = period as f64;
      response.push(3.0 + 0.4 * x + (group as f64 - 19.5));
      design.push(vec![x]);
      keys.push(format!("g{group:03}"));
      indices.push(period);
      time.push(group * period_count + period);
    }
  }
  let n = response.len();
  let sample = EstimationSample::new(time, n, 0, None, Some(keys)).unwrap();
  let singular_r = EstimationProblem::new("y", vec!["x".into()], response, design)
    .unwrap()
    .with_intercept_name("_cons")
    .with_sample(sample);
  let error = fit_unstructured_gaussian_gee(
    &singular_r,
    "id",
    "year",
    &[0.0, 1.0, 2.0],
    &indices,
    &Default::default(),
  )
  .unwrap_err();
  assert!(error.to_string().contains("positive definite"), "{error}");
}

#[test]
fn pooled_moments_use_all_periods_but_only_positive_pivots_enter_both_breads() {
  let (mut problem, periods, times) = synthetic(4, 16);
  // Independent orthogonal signs. The first two residual columns share a
  // factor much larger than the average variance, so period 1 loses weight.
  for (i, &t) in periods.iter().enumerate() {
    let sign = |bit: usize| if (i / 4) & bit == 0 { -1. } else { 1. };
    let x = sign(1) + 0.25 * t as f64;
    let e = match t {
      0 => 2. * sign(2),
      1 => 2. * sign(2) + 0.25 * sign(4),
      2 => 0.5 * sign(4),
      _ => 0.75 * sign(8),
    };
    problem.design_matrix[i][0] = x;
    problem.response[i] = 1.4 + 0.35 * x + e;
  }
  let result = tabdat_stats::fit_pooled_pivot_gaussian_gee(
    &problem,
    "id",
    "year",
    &times,
    &periods,
    &Default::default(),
  )
  .unwrap();
  let diag = result.pooled_pivot.unwrap();
  assert_eq!(diag.score_time_values, [2000., 2002., 2003.]);
  assert_eq!(diag.zero_weight_time_values, [2001.]);
  assert_eq!(diag.score_observation_count, 48);
  assert_eq!(result.observation_count, 64);
  assert_eq!(result.iterations, 1);
  assert_eq!(diag.relative_changes.len(), 1);
  assert!((result.phi - 2.21875).abs() < 1e-13);
  assert!((diag.candidate_matrix[0][1] - 4. / 2.21875).abs() < 1e-13);
  assert_eq!(result.correlation_matrix.len(), 3);
  assert_eq!(result.fitted_means.len(), 64);
  for (value, row) in result.fitted_means.iter().zip(&problem.design_matrix) {
    assert!((value - (1.4 + 0.35 * row[0])).abs() < 1e-12);
  }
  // R: A=X[t!=1,], B=solve(crossprod(A)), S=rowsum(A*e[t!=1],g[t!=1]).
  // B*mean(e^2) and B %*% crossprod(S) %*% B. QR and dense cross-products
  // differ only in summation order on this well-conditioned design.
  for (actual, expected) in [
    (
      &result.working.covariance,
      [
        [0.05353787579113924, -0.01755340189873418],
        [-0.01755340189873418, 0.04212816455696203],
      ],
    ),
    (
      &result.sandwich.covariance,
      [
        [0.04669098501842652, -0.02262007290498318],
        [-0.02262007290498318, 0.03213627623778241],
      ],
    ),
  ] {
    for (a, b) in actual.iter().flatten().zip(expected.iter().flatten()) {
      assert!((a - b).abs() < 1e-13, "{a} {b}");
    }
  }
}

#[test]
fn pooled_pivot_full_rank_and_failed_fit_guards_are_separate_from_the_default() {
  let (mut p, periods, times) = synthetic(4, 80);
  let fit = |p: &EstimationProblem, max_iterations| {
    tabdat_stats::fit_pooled_pivot_gaussian_gee(
      p,
      "id",
      "year",
      &times,
      &periods,
      &UnstructuredGaussianGeeOptions { max_iterations },
    )
  };
  let result = fit(&p, 100).unwrap();
  assert!(
    result
      .pooled_pivot
      .as_ref()
      .unwrap()
      .zero_weight_time_values
      .is_empty()
  );
  assert!(result.iterations > 1);
  assert!(
    fit(&p, 1)
      .unwrap_err()
      .to_string()
      .contains("did not converge")
  );
  let old =
    fit_unstructured_gaussian_gee(&p, "id", "year", &times, &periods, &Default::default()).unwrap();
  assert!(old.pooled_pivot.is_none());
  assert_ne!(old.phi, result.phi);
  for (i, y) in p.response.iter_mut().enumerate() {
    *y = 1. + 2. * p.design_matrix[i][0];
  }
  assert!(fit(&p, 100).is_err());
  p.design_matrix.fill(vec![1.]);
  assert!(fit(&p, 100).is_err());
}

#[test]
fn pivot_diagnostic_tracks_repeated_copies_and_uses_the_same_stream_as_ar1() {
  use tabdat_stats::{
    PooledPivotAttempt, diagnose_pooled_pivot_gee, fit_pooled_pivot_gaussian_gee,
  };
  let (problem, periods, times) = synthetic(4, 80);
  let r = diagnose_pooled_pivot_gee(&problem, "id", "year", &times, &periods, 5, 10001).unwrap();
  let ar = bootstrap_ar1_gaussian_gee(&problem, "id", "year", &times, &periods, 5, 10001).unwrap();
  assert_eq!(r.replicate_cluster_indices, ar.replicate_cluster_indices);
  assert_eq!(r.successful + r.failed, 5);
  assert_eq!(r.successful, 5);
  let mut counts = vec![0; 4];
  let mut same = 0;
  for (draw, attempt) in r.replicate_cluster_indices.iter().zip(&r.attempts) {
    let mut expanded = problem.clone();
    for (copy, &group) in draw.iter().enumerate() {
      for t in 0..4 {
        expanded.design_matrix[4 * copy + t] = problem.design_matrix[4 * group + t].clone();
        expanded.response[4 * copy + t] = problem.response[4 * group + t];
      }
    }
    let direct = fit_pooled_pivot_gaussian_gee(
      &expanded,
      "id",
      "year",
      &times,
      &periods,
      &Default::default(),
    )
    .unwrap();
    let PooledPivotAttempt::Converged { point } = attempt else {
      panic!("{attempt:?}")
    };
    let p = direct.pooled_pivot.unwrap();
    assert_eq!(point.score_time_values, p.score_time_values);
    assert_eq!(point.score_observation_count, p.score_observation_count);
    assert_eq!(point.iterations, direct.iterations);
    assert!((point.phi - direct.phi).abs() < 1e-13);
    assert!((point.max_abs_scaled_score - direct.max_abs_scaled_score).abs() < 1e-13);
    for (a, b) in point.coefficients.iter().zip(&direct.working.coefficients) {
      assert!((a - b.value).abs() < 1e-13);
    }
    same += usize::from(point.score_time_values == r.original.score_time_values);
    for (j, t) in times.iter().enumerate() {
      counts[j] += usize::from(point.score_time_values.contains(t));
    }
  }
  assert_eq!(r.same_score_periods, same);
  assert_eq!(r.period_selection_counts, counts);
}

#[test]
fn pivot_diagnostic_keeps_failed_draw_keys_and_never_redraws() {
  use tabdat_stats::{PooledPivotAttempt, diagnose_pooled_pivot_gee};
  let (mut problem, periods, times) = synthetic(4, 3);
  for (i, row) in problem.design_matrix.iter_mut().enumerate() {
    row[0] = (i / 4) as f64;
  }
  let run =
    |p: &EstimationProblem, b| diagnose_pooled_pivot_gee(p, "id", "year", &times, &periods, b, 7);
  let r = run(&problem, 30).unwrap();
  assert_eq!(r.replicate_cluster_indices[0], [2, 2, 2]);
  assert!(matches!(r.attempts[0], PooledPivotAttempt::Failed { .. }));
  assert_eq!(
    r.replicate_cluster_indices[..2],
    run(&problem, 2).unwrap().replicate_cluster_indices
  );
  assert_eq!(r.attempts.len(), 30);
  assert!(r.failed > 0 && r.successful > 0);
  assert_eq!(r.failed + r.successful, 30);
  assert!(r.period_selection_counts.iter().all(|&n| n <= r.successful));
  assert!(run(&problem, 1).is_err() && run(&problem, 501).is_err());
  problem.design_matrix.fill(vec![1.0]);
  assert!(
    run(&problem, 30)
      .unwrap_err()
      .to_string()
      .contains("original fit failed")
  );
}

#[test]
fn pivot_diagnostic_preserves_first_appearance_and_rejects_missing_periods_and_excess_work() {
  use tabdat_stats::diagnose_pooled_pivot_gee;
  let (mut p, mut periods, times) = synthetic(4, 80);
  p.sample
    .as_mut()
    .unwrap()
    .cluster_groups
    .as_mut()
    .unwrap()
    .reverse();
  let r = diagnose_pooled_pivot_gee(&p, "id", "year", &times, &periods, 2, 0).unwrap();
  assert_eq!(r.cluster_labels[0], "g079");
  assert_eq!(r.cluster_labels[79], "g000");
  periods[0] = 1;
  assert!(diagnose_pooled_pivot_gee(&p, "id", "year", &times, &periods, 2, 0).is_err());
  let (p, periods, times) = synthetic(10, 2501);
  assert!(
    diagnose_pooled_pivot_gee(&p, "id", "year", &times, &periods, 500, 0)
      .unwrap_err()
      .to_string()
      .contains("50000000")
  );
}
