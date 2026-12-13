use tabdat_stats::{EstimationProblem, EstimationSample, fit_between_effects};

fn example() -> EstimationProblem {
  let sample = EstimationSample::new(
    vec![0, 1, 3, 4, 5, 6, 8, 9, 10],
    11,
    2,
    None,
    Some(
      ["z", "a", "k", "d", "e", "f", "a", "z", "a"]
        .map(String::from)
        .to_vec(),
    ),
  )
  .unwrap();
  EstimationProblem::new(
    "y",
    vec!["x".into()],
    vec![6., 1., -2., 0., 4., 9., 4., 8., 1.],
    [2., 0., -1., 5., 4., 1., 2., 4., 1.]
      .map(|x| vec![x])
      .to_vec(),
  )
  .unwrap()
  .with_sample(sample)
}

#[test]
fn between_means_retain_singletons_and_correct_the_slope_test_on_six_units() {
  // Equal-weight R lm(y~x) on x=c(3,1,-1,5,4,1), y=c(7,2,-2,0,4,9),
  // vcov and sandwich::vcovHC(type="HC1"). QR differences are below 1e-11.
  for (robust, cov, f) in [
    (
      false,
      [7.60706724922301, -1.865884419620739, 0.861177424440341],
      0.0836863852711962,
    ),
    (
      true,
      [10.21362799428502, -2.574031035321811, 0.959607514541731],
      0.0751023982580919,
    ),
  ] {
    let problem = example();
    let result = fit_between_effects(&problem, "person", robust).unwrap();
    assert_eq!(Some(result.source_sample), problem.sample);
    let units = result.units;
    assert_eq!(
      units.iter().map(|u| u.key.as_str()).collect::<Vec<_>>(),
      ["z", "a", "k", "d", "e", "f"]
    );
    assert_eq!(
      units
        .iter()
        .map(|u| u.observation_count)
        .collect::<Vec<_>>(),
      [2, 3, 1, 1, 1, 1]
    );
    let fit = &result.regression;
    assert_eq!(fit.observation_count(), 6);
    assert_eq!(fit.degrees_of_freedom(), 4);
    for (c, b) in fit
      .coefficients
      .iter()
      .zip([2.751677852348994, 0.268456375838926])
    {
      assert!((c.value - b).abs() < 1e-11);
    }
    for (row, v) in fit
      .covariance
      .matrix
      .iter()
      .zip([[cov[0], cov[1]], [cov[1], cov[2]]])
    {
      for (a, b) in row.iter().zip(v) {
        assert!((a - b).abs() < 1e-11);
      }
    }
    assert!((fit.fit_statistics.f_statistic.unwrap() - f).abs() < 1e-11);
    assert!(
      (result.slope_test_p_value.unwrap() - fit.coefficients[1].p_value.unwrap()).abs() < 1e-11
    );
    assert!(result.confidence_intervals_95.iter().all(Option::is_some));
  }
}

#[test]
fn between_permits_time_invariant_predictors_and_skips_constant_within_correlations() {
  let mut p = example();
  for (row, x) in p
    .design_matrix
    .iter_mut()
    .zip([3., 1., -1., 5., 4., 1., 1., 3., 1.])
  {
    row[0] = x;
  }
  let r = fit_between_effects(&p, "id", false).unwrap();
  assert!(r.within_correlation_squared.is_none());
  assert!(r.overall_correlation_squared.is_some());
  for x in &mut p.design_matrix {
    x[0] = 1.0;
  }
  assert!(fit_between_effects(&p, "id", false).is_err());
}

#[test]
fn between_rejects_invalid_sample_maps_weights_aliases_and_zero_mean_degrees_of_freedom() {
  for mode in 0..12 {
    let mut p = example();
    let sample = p.sample.as_mut().unwrap();
    match mode {
      0 => sample.retained_indices[1] = 0,
      1 => sample.total_observations = 9,
      2 => sample.cluster_groups = None,
      3 => sample.cluster_groups = Some(vec!["cross".into(); 8]),
      4 => sample.weights = Some(vec![1.; 9]),
      5 => p.weights = Some(vec![1.; 9]),
      6 => p.predictor_names[0] = "_cons".into(),
      7 => p.include_intercept = false,
      8 => sample.cluster_groups = Some((0..9).map(|i| (i % 2).to_string()).collect()),
      9 => p.response.fill(5.0),
      10 => {
        p.response = p
          .design_matrix
          .iter()
          .map(|row| 1.0 + 2.0 * row[0])
          .collect()
      }
      _ => p.response[0] = f64::INFINITY,
    }
    assert!(fit_between_effects(&p, "id", true).is_err(), "mode {mode}");
  }
}
