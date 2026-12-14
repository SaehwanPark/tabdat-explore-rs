use tabdat_stats::{
  EstimationProblem, EstimationSample, ExponentialPredictionKind::*,
  exponential_predict_row as predict, fit_exponential_inverse_gaussian as fit,
};

fn sample() -> (EstimationProblem, Vec<f64>) {
  let t = [
    0.05, 0.10, 0.17, 0.27, 0.33, 0.5, 0.8, 1.2, 2.3, 3.1, 6.1, 13.5,
  ];
  let time = t.into_iter().chain(t.map(|v| v * 0.6)).collect();
  let x = (0..24).map(|i| vec![f64::from(i >= 12)]).collect();
  let event = (1..=24)
    .map(|i| f64::from(!matches!(i, 3 | 8 | 12 | 17 | 23)))
    .collect();
  (
    EstimationProblem::new("t", vec!["x".into()], time, x).unwrap(),
    event,
  )
}

// fixtures/exponential/frailty.R uses BFGS and Richardson derivatives of
// d * (eta - log1p(2*u)/2) + (1-sqrt(1+2*u))/v, u=v*t*exp(eta).
// The 2e-8 bound covers the nested differences used for observed information.
fn close(a: f64, b: f64) {
  assert!((a - b).abs() < 2e-8, "{a} vs {b}");
}

#[test]
fn joint_information_and_both_sandwiches_match_numerical_r_derivatives() {
  let (problem, events) = sample();
  // Lower triangles for the intercept, x and log variance, respectively.
  for (i, expected) in [
    [
      0.61467150462,
      -0.28746550170,
      0.57706312184,
      0.53201065708,
      0.01953545863,
      0.89676964608,
    ],
    [
      0.36616143766,
      -0.33386401869,
      0.65454258177,
      0.13650206582,
      0.04817236757,
      0.44183971129,
    ],
    [
      0.26258785627,
      -0.07295479366,
      0.19944056817,
      0.10648158672,
      -0.02016432171,
      0.31659471540,
    ],
  ]
  .into_iter()
  .enumerate()
  {
    let mut s = EstimationSample::all_retained(24);
    let cluster = (i == 2).then_some("site");
    if i == 2 {
      s.cluster_groups = Some((0..24).map(|j| (j % 6).to_string()).collect());
    }
    let r = fit(
      &problem.clone().with_sample(s),
      "d",
      &events,
      i == 1,
      cluster,
    )
    .unwrap();
    let f = r.inverse_gaussian_frailty.as_ref().unwrap();
    assert_eq!(
      (r.observation_count, r.failure_count, r.censored_count),
      (24, 19, 5)
    );
    assert_eq!(r.robust, i > 0);
    assert_eq!(
      r.cluster.as_ref().map(|v| v.group_count),
      cluster.map(|_| 6)
    );
    close(r.covariance_correction, [1., 24. / 23., 6. / 5.][i]);
    close(r.coefficients[0].value, 0.38222462090);
    close(r.coefficients[1].value, 0.67758975892);
    close(f.log_variance, 1.57133788573);
    close(f.variance, 1.57133788573_f64.exp());
    close(f.null_variance, 1.64689257577_f64.exp());
    close(r.log_likelihood, -28.32281767120);
    close(r.normalized_log_likelihood, -42.83765372986);
    close(r.null_log_likelihood, -28.71821700321);
    close(r.null_normalized_log_likelihood, -43.23305306187);
    close(r.likelihood_ratio, 2. * (28.71821700321 - 28.32281767120));
    assert_eq!(r.likelihood_ratio_df, 1);
    assert_eq!(r.likelihood_ratio_p_value.is_some(), i == 0);
    assert_eq!(r.covariance_matrix.len(), 3);
    for (j, row) in r.covariance_matrix.iter().enumerate() {
      assert_eq!(row.len(), 3);
      for (k, &entry) in row.iter().enumerate() {
        let m = j.max(k);
        close(entry, expected[m * (m + 1) / 2 + j.min(k)]);
      }
    }
    close(f.log_standard_error, expected[5].sqrt());
    close(f.standard_error, f.variance * expected[5].sqrt());
    close(
      f.confidence_lower.unwrap(),
      (f.log_variance - 1.95996398454 * f.log_standard_error).exp(),
    );
    close(
      f.confidence_upper.unwrap(),
      (f.log_variance + 1.95996398454 * f.log_standard_error).exp(),
    );
    close(
      r.omnibus_wald.statistic.unwrap(),
      r.coefficients[1].value.powi(2) / expected[2],
    );
    for j in 0..24 {
      let rate = (0.38222462090 + problem.design_matrix[j][0] * 0.67758975892).exp();
      let factor = (1. + 2. * rate * f.variance * problem.response[j]).sqrt();
      let cumulative = (factor - 1.) / f.variance;
      close(r.fitted_xb[j], rate.ln());
      close(r.fitted_hazard[j], rate / factor);
      close(r.fitted_cumulative_hazard[j], cumulative);
      close(r.fitted_survival[j], (-cumulative).exp());
    }
  }
}

#[test]
fn slope_null_refits_frailty_even_when_no_intercept_is_fitted() {
  let (p, d) = sample();
  let r = fit(&p.clone().with_intercept(false), "d", &d, false, None).unwrap();
  let f = r.inverse_gaussian_frailty.unwrap();
  close(r.coefficients[0].value, 0.87806311451);
  close(f.log_variance, 1.26071623528);
  close(f.null_variance, 0.7878266751_f64.exp());
  close(r.log_likelihood, -28.45529795525);
  close(r.null_log_likelihood, -29.51626651458);
  close(r.covariance_matrix[0][1], 0.26110984891);
  let base = EstimationProblem::new("t", vec![], p.response, vec![vec![]; 24]).unwrap();
  let b = fit(&base, "d", &d, false, None).unwrap();
  close(b.coefficients[0].value, 0.75946759313);
  close(
    b.inverse_gaussian_frailty.unwrap().log_variance,
    1.64689257577,
  );
  assert_eq!(b.likelihood_ratio_df, 0);
  assert_eq!(b.likelihood_ratio, 0.);
  assert_eq!(b.likelihood_ratio_p_value, None);
  assert_eq!(b.omnibus_wald.statistic, None);
}

#[test]
fn predictions_distinguish_time_zero_from_missing_time_and_handle_extreme_exposure() {
  let (mut p, d) = sample();
  let mut r = fit(&p, "d", &d, false, None).unwrap();
  let x = &[1.];
  let xb = predict(&r, x, None, Xb).unwrap();
  close(predict(&r, x, Some(0.), Hazard).unwrap(), xb.exp());
  assert_eq!(predict(&r, x, Some(0.), Survival).unwrap(), 1.);
  assert_eq!(predict(&r, x, Some(0.), CumulativeHazard).unwrap(), 0.);
  for time in [None, Some(-1.), Some(f64::NAN), Some(f64::INFINITY)] {
    for kind in [Hazard, Survival, CumulativeHazard] {
      assert!(predict(&r, x, time, kind).is_err());
    }
  }
  for t in &mut p.response {
    *t *= 14.;
  }
  let b = fit(&p, "d", &d, false, None).unwrap();
  close(b.fitted_xb[0], r.fitted_xb[0] - 14_f64.ln());
  close(b.normalized_log_likelihood, r.normalized_log_likelihood);
  close(b.log_likelihood, r.log_likelihood - 19. * 14_f64.ln());
  close(b.fitted_hazard[12], r.fitted_hazard[12] / 14.);
  close(b.fitted_survival[12], r.fitted_survival[12]);
  r.coefficients[0].value = 1000.;
  assert!(predict(&r, x, Some(0.), Hazard).is_err());
  assert!(predict(&r, x, Some(1.), Hazard).unwrap().is_finite());
  assert!(
    predict(&r, x, Some(1.), CumulativeHazard)
      .unwrap()
      .is_finite()
  );
  assert_eq!(predict(&r, x, Some(1.), Survival).unwrap(), 0.);
}

#[test]
fn boundary_fit_is_rejected_but_zero_null_variance_only_suppresses_lr_inference() {
  let (mut p, d) = sample();
  for v in &mut p.response {
    *v *= 0.002;
  }
  let r = fit(&p.clone().with_intercept(false), "d", &d, false, None).unwrap();
  assert_eq!(r.inverse_gaussian_frailty.unwrap().null_variance, 0.);
  assert!(r.likelihood_ratio > 0.);
  assert!(r.likelihood_ratio_p_value.is_none());
  p.response.fill(1.);
  let err = fit(&p, "d", &[1.; 24], false, None)
    .unwrap_err()
    .to_string();
  assert!(err.contains("zero-variance boundary"), "{err}");
}

#[test]
fn invalid_designs_or_event_codes_fail_before_inference() {
  let (mut p, mut d) = sample();
  assert!(fit(&p, "d", &d[..23], false, None).is_err());
  assert!(fit(&p, "d", &[0.; 24], false, None).is_err());
  assert!(fit(&p, "d", &d, true, Some("site")).is_err());
  d[0] = 2.;
  assert!(fit(&p, "d", &d, false, None).is_err());
  d[0] = 1.;
  p.predictor_names[0] = "LnFrailty".into();
  assert!(
    fit(&p, "d", &d, false, None)
      .unwrap_err()
      .to_string()
      .contains("reserved")
  );
  p.predictor_names[0] = "x".into();
  p.design_matrix.fill(vec![1.]);
  assert!(fit(&p, "d", &d, false, None).is_err());
}
