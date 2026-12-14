use tabdat_stats::{CovarianceMatrix, CovarianceType, LinearIndexInference, PostEstimationModel};

fn model() -> PostEstimationModel {
  let names = vec!["intercept".into(), "x".into()];
  PostEstimationModel {
    parameter_names: names.clone(),
    parameters: vec![0.5, -1.25],
    covariance: CovarianceMatrix::new(
      names,
      CovarianceType::NonRobust,
      vec![vec![4., -1.], vec![-1., 1.]],
    )
    .unwrap(),
    degrees_of_freedom: 7,
  }
}

#[test]
fn current_index_se_uses_cross_covariance_and_student_t_limits() {
  let m = model();
  let fit = LinearIndexInference::new(m.clone(), Some(90.)).unwrap();
  // qt(.95, 7) in R. Tolerance covers the Student tail inversion.
  let critical = 1.8945786050900062;
  for x in [-5., 0., 0.5, 1., 8.] {
    let v = fit.predict(&[1., x]).unwrap();
    let point = 0.5 - 1.25 * x;
    let se = (4. - 2. * x + x * x).sqrt();
    assert_eq!(v.estimate, point);
    assert!((v.standard_error - se).abs() < 2e-14);
    let (lo, hi) = v.interval.unwrap();
    assert!((lo - point + critical * se).abs() < 2e-12);
    assert!((hi - point - critical * se).abs() < 2e-12);
  }
  let extreme = LinearIndexInference::new(m, Some(99.99999999999999)).unwrap();
  assert!(extreme.predict(&[1., 0.]).unwrap().interval.unwrap().1 > 100.);
}

#[test]
fn mixed_units_singular_variance_and_extreme_but_representable_se_are_supported() {
  let mut m = model();
  m.parameters = vec![0., 0.];
  m.covariance.matrix = vec![vec![1e300, 0.5], vec![0.5, 1e-300]];
  let scaled = LinearIndexInference::new(m.clone(), None).unwrap();
  let p = scaled.predict(&[1e-150, 1e150]).unwrap();
  assert!((p.standard_error - 3.0_f64.sqrt()).abs() < 2e-15);
  assert_eq!(p.interval, None);
  m.covariance.matrix = vec![vec![1., -1.], vec![-1., 1.]];
  let fit = LinearIndexInference::new(m, Some(95.)).unwrap();
  for point in [[0., 0.], [1., 1.], [1e300, 1e300]] {
    let v = fit.predict(&point).unwrap();
    assert_eq!(v.standard_error, 0.);
    assert_eq!(v.interval, Some((0., 0.)));
  }
  assert_eq!(fit.predict(&[1e300, 0.]).unwrap().standard_error, 1e300);
  assert!(fit.predict(&[f64::MAX, 0.]).is_err());
}

#[test]
fn malformed_covariance_invalid_levels_and_bad_design_return_errors() {
  for level in [-1., 0., f64::MIN_POSITIVE, 100., f64::NAN, f64::INFINITY] {
    assert!(LinearIndexInference::new(model(), Some(level)).is_err());
  }
  let fit = LinearIndexInference::new(model(), None).unwrap();
  for row in [&[1.][..], &[f64::NAN, 0.], &[0., f64::MAX]] {
    assert!(fit.predict(row).is_err());
  }
  let mut m = model();
  m.degrees_of_freedom = 0;
  assert!(LinearIndexInference::new(m.clone(), Some(95.)).is_err());
  m.covariance.parameter_names.reverse();
  assert!(LinearIndexInference::new(m, None).is_err());
  for v in [-1., 0., f64::NAN, f64::INFINITY, 0.1] {
    let mut bad = model();
    bad.covariance.matrix[0][0] = v;
    assert!(LinearIndexInference::new(bad, None).is_err());
  }
  let mut bad = model();
  bad.covariance.matrix.pop();
  assert!(LinearIndexInference::new(bad, None).is_err());
}
