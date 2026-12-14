#[path = "fixtures/cluster-quantile-bootstrap/problem.rs"]
mod input;
use tabdat_stats::{
  QuantileCovariance::{Cluster, Iid, Robust},
  fit_quantile,
};

#[test]
fn quantile_restrictions_and_current_profiles_use_the_same_full_covariance() {
  for mode in [Iid, Robust, Cluster("group")] {
    let mut p = input::problem().with_intercept_name("constant");
    if mode != Cluster("group") {
      p.sample.as_mut().unwrap().cluster_groups = None;
    }
    let m = fit_quantile(&p, 0.5, mode).unwrap();
    let w = [1., -2., 0.25];
    let estimate =
      m.coefficients[0].value - 2. * m.coefficients[1].value + 0.25 * m.coefficients[2].value;
    let v = &m.covariance_matrix;
    let variance = v[0][0] + 4. * v[1][1] + v[2][2] / 16. - 4. * v[0][1] + 0.5 * v[0][2] - v[1][2];
    let profile = m.index_inference(Some(90.)).unwrap().predict(&w).unwrap();
    let result = m.lincom(&w, -1., 90.).unwrap();
    assert!((result.estimate - estimate + 1.).abs() < 1e-13);
    assert!((result.standard_error - variance.sqrt()).abs() < 1e-13);
    assert!((profile.estimate - estimate).abs() < 1e-13);
    let (low, high) = profile.interval.unwrap();
    assert!((low - 1. - result.ci_lower).abs() < 1e-12);
    assert!((high - 1. - result.ci_upper).abs() < 1e-12);
    let test = m.test(&[w.to_vec()], &[1.]).unwrap();
    assert_eq!(test.degrees_of_freedom, 1);
    assert!((test.statistic - result.statistic.unwrap().powi(2)).abs() < 1e-12);
    assert!((test.p_value - result.p_value).abs() < 1e-12);
  }
}

#[test]
fn quantile_limits_reject_malformed_and_degenerate_restrictions() {
  let p = input::problem().with_intercept(false);
  let mut m = fit_quantile(&p, 0.5, Cluster("group")).unwrap();
  let r = vec![vec![1., 0.], vec![0., 1.]];
  let t = m.test(&r, &[0., 0.]).unwrap();
  assert_eq!(t.degrees_of_freedom, 2);
  let index = m.index_inference(None).unwrap();
  assert!(index.predict(&[1., 2., 3.]).is_err());
  assert_eq!(index.predict(&[0., 0.]).unwrap().standard_error, 0.);
  assert!(m.index_inference(Some(100.)).is_err());
  assert!(m.lincom(&[0., 0.], 1., 95.).is_err());
  assert!(m.lincom(&[1.], 0., 95.).is_err());
  assert!(m.lincom(&[1., f64::NAN], 0., 95.).is_err());
  assert!(m.test(&[r[0].clone(), r[0].clone()], &[0., 0.]).is_err());
  assert!(m.test(&r, &[0.]).is_err());
  m.sandwich.as_mut().unwrap().cluster_count = Some(2);
  assert!(m.test(&r, &[0., 0.]).is_err());
  assert!(m.test(&r[..1], &[0.]).is_ok());
  m.covariance_parameter_names.swap(0, 1);
  assert!(m.lincom(&[1., 1.], 0., 95.).is_err());
  assert!(m.test(&r[..1], &[0.]).is_err());
  assert!(m.index_inference(None).is_err());
  m.covariance_parameter_names.swap(0, 1);
  m.coefficients.swap(0, 1);
  assert!(m.index_inference(None).is_err());
}
