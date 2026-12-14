use tabdat_stats::{
  EstimationProblem, EstimationSample, GompertzOptions, PhInference, WeibullOptions,
  fit_exponential, fit_gompertz, fit_weibull,
};

fn sample() -> (EstimationProblem, Vec<f64>) {
  let mut time = Vec::new();
  let mut events = Vec::new();
  let mut design = Vec::new();
  for line in include_str!("fixtures/exponential/input.csv")
    .lines()
    .skip(1)
  {
    let row: Vec<_> = line
      .split(',')
      .take(4)
      .map(|x| x.parse::<f64>().unwrap())
      .collect();
    time.push(row[0]);
    events.push(row[1]);
    design.push(row[2..].to_vec());
  }
  (
    EstimationProblem::new("t", vec!["x".into(), "z".into()], time, design).unwrap(),
    events,
  )
}
fn close(x: f64, y: f64) {
  assert!((x - y).abs() <= 2e-12 * (1. + y.abs()), "{x} {y}");
}

#[test]
fn ancillary_contrasts_retain_cross_covariance_and_use_natural_gamma_or_log_shape() {
  let (p, d) = sample();
  let w = fit_weibull(&p, "d", &d, &WeibullOptions::default()).unwrap();
  let g = fit_gompertz(&p, "d", &d, &GompertzOptions::default()).unwrap();
  for (model, name, value, coef, v) in [
    (
      PhInference::Weibull(&w),
      "lnshape",
      w.shape.log_value,
      w.coefficients[1].value,
      &w.covariance_matrix,
    ),
    (
      PhInference::Gompertz(&g),
      "gamma",
      g.shape.value,
      g.coefficients[1].value,
      &g.covariance_matrix,
    ),
  ] {
    assert_eq!(model.parameter_names(), ["intercept", "x", "z", name]);
    let weights = [0., 1., 0., -2.];
    let contrast = model.lincom(&weights, 1., 95.).unwrap();
    close(contrast.estimate, coef - 2. * value + 1.);
    let variance = v[1][1] + 4. * v[3][3] - 4. * v[1][3];
    assert!(v[1][3].abs() > 1e-8);
    close(contrast.standard_error.powi(2), variance);
    let test = model.test(&[weights.to_vec()], &[-1.]).unwrap();
    close(test.statistic, contrast.statistic.unwrap().powi(2));
    close(test.p_value, contrast.p_value);
    assert!(model.ratio("x-2*shape".into(), &weights, 0.).is_err());
    assert!(model.ratio("x+1".into(), &[0., 1., 0., 0.], 1.).is_err());
    assert!(model.ratio("x+a".into(), &[1., 1., 0., 0.], 0.).is_err());
    assert!(model.ratio("0".into(), &[0.; 4], 0.).is_err());
  }
}
#[test]
fn clustered_rank_duplicate_rows_invalid_weights_and_empty_contrasts_fail() {
  let (p, d) = sample();
  let groups = (0..72).map(|i| (i % 2).to_string()).collect::<Vec<_>>();
  let p =
    p.with_sample(EstimationSample::new((0..72).collect(), 72, 0, None, Some(groups)).unwrap());
  let r = fit_exponential(&p, "d", &d, false, Some("site")).unwrap();
  let model = PhInference::Exponential(&r);
  assert!(
    model
      .test(&[vec![0., 1., 0.], vec![0., 0., 1.]], &[0., 0.])
      .is_err()
  );
  assert!(model.test(&[vec![0., 1., 0.]], &[0.]).is_ok());
  assert!(model.lincom(&[0.; 3], 0., 95.).is_err());
  assert!(model.lincom(&[0., 1.], 0., 95.).is_err());
  assert!(model.lincom(&[0., 1., f64::NAN], 0., 95.).is_err());
  let (p, d) = sample();
  let r = fit_exponential(&p.with_intercept(false), "d", &d, true, None).unwrap();
  let model = PhInference::Exponential(&r);
  assert!(!model.include_intercept());
  assert!(
    model
      .test(&[vec![0., 1.], vec![0., 2.]], &[0., 0.])
      .is_err()
  );
  let ratio = model.ratio("x".into(), &[1., 0.], 0.).unwrap();
  close(
    ratio.hazard_ratio.value.unwrap(),
    r.coefficients[0].value.exp(),
  );
  close(
    ratio.hazard_ratio.confidence_lower.unwrap(),
    r.coefficients[0].confidence_lower.unwrap().exp(),
  );
  let reversed = model.ratio("-x".into(), &[-1., 0.], 0.).unwrap();
  close(
    reversed.hazard_ratio.confidence_upper.unwrap() * ratio.hazard_ratio.confidence_lower.unwrap(),
    1.,
  );
  let large = model.ratio("c x".into(), &[1e6, 0.], 0.).unwrap();
  assert!(large.log_hazard_ratio.value.is_finite() && large.hazard_ratio.value.is_none());
}
