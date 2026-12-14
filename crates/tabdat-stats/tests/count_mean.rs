use tabdat_stats::{CountProbabilityLaw as Law, LinearIndexInference, PoissonEstimate};

fn parameter(value: f64) -> PoissonEstimate {
  PoissonEstimate {
    name: "x".into(),
    value,
    standard_error: 0.,
    statistic: None,
    p_value: None,
    confidence_lower: None,
    confidence_upper: None,
  }
}
fn close(a: f64, e: f64) {
  // Householder-independent quadratic form, qnorm(.95) and exp rounding.
  assert!((a - e).abs() <= 3e-13 * (1. + e.abs()), "{a} vs {e}");
}
#[test]
fn count_mean_uses_fixed_offset_and_beta_block_of_joint_covariance() {
  let b = [parameter(0.2), parameter(-0.4)];
  let joint = [vec![4., -0.5, 1.], vec![-0.5, 1., 0.25], vec![1., 0.25, 2.]];
  let poisson = [vec![4., -0.5], vec![-0.5, 1.]];
  let p = LinearIndexInference::count_log_mean(Law::Poisson, &b, &poisson, Some(90.)).unwrap();
  let nb =
    LinearIndexInference::count_log_mean(Law::Nb2 { alpha: 0.3 }, &b, &joint, Some(90.)).unwrap();
  for fixed in [0., 1.2, -2.] {
    let index = p.predict_with_offset(&[1., 2.], fixed).unwrap();
    assert_eq!(index, nb.predict_with_offset(&[1., 2.], fixed).unwrap());
    let half = 1.6448536269514722 * 6_f64.sqrt(); // qnorm(.95)*sqrt(4 - 2 + 4)
    let center = fixed - 0.6;
    close(index.estimate, center);
    close(index.standard_error, 6_f64.sqrt());
    let mean = index.exp_mean().unwrap();
    close(mean.estimate, center.exp());
    close(mean.standard_error, center.exp() * 6_f64.sqrt());
    let (lo, hi) = mean.interval.unwrap();
    close(lo, (center - half).exp());
    close(hi, (center + half).exp());
  }
}

#[test]
fn count_inference_rejects_malformed_joint_state_and_unrepresentable_limits() {
  let b = [parameter(0.2)];
  for invalid in [0., -1., f64::NAN, f64::INFINITY] {
    assert!(
      LinearIndexInference::count_log_mean(
        Law::Nb2 { alpha: invalid },
        &b,
        &[vec![1., 0.], vec![0., 1.]],
        None
      )
      .is_err()
    );
  }
  for v in [
    vec![vec![1.]],
    vec![vec![1., 0.], vec![0.]],
    vec![vec![1., 0.], vec![0., f64::INFINITY]],
  ] {
    assert!(LinearIndexInference::count_log_mean(Law::Nb2 { alpha: 1. }, &b, &v, None).is_err());
  }
  let cov = [vec![1.]];
  let fit = LinearIndexInference::count_log_mean(Law::Poisson, &b, &cov, Some(95.)).unwrap();
  assert!(fit.predict_with_offset(&[], 0.).is_err());
  assert!(fit.predict_with_offset(&[1.], f64::NAN).is_err());
  assert!(
    fit
      .predict_with_offset(&[1.], 709.)
      .unwrap()
      .exp_mean()
      .is_err()
  );
  for level in [0., 100., f64::NAN] {
    assert!(LinearIndexInference::count_log_mean(Law::Poisson, &b, &cov, Some(level)).is_err());
  }
}
