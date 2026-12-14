use tabdat_stats::{NormalEstimate, hazard_ratios};

fn estimate(value: f64, se: f64) -> NormalEstimate {
  NormalEstimate {
    name: "x".into(),
    value,
    standard_error: se,
    statistic: (se > 0.).then_some(value / se),
    p_value: None,
    confidence_lower: (se > 0.).then_some(value - 1.959963984540054 * se),
    confidence_upper: (se > 0.).then_some(value + 1.959963984540054 * se),
  }
}

#[test]
fn delta_errors_and_asymmetric_intervals_use_log_scale_tests() {
  // Independent R values for b = log(2), SE = .5, qnorm(.975).
  let mut b = estimate(2.0f64.ln(), 0.5);
  b.p_value = Some(0.16565703800339704);
  let rows = hazard_ratios(&[b.clone(), estimate(-b.value, 0.5)]);
  let hr = &rows[0];
  assert_eq!(hr.value, Some(2.));
  assert_eq!(hr.standard_error, Some(1.));
  assert_eq!(hr.statistic, b.statistic);
  assert_eq!(hr.p_value, b.p_value);
  assert!((hr.confidence_lower.unwrap() - 0.750635714826353).abs() < 2e-14);
  assert!((hr.confidence_upper.unwrap() - 5.328816523105794).abs() < 2e-14);
  assert!((hr.confidence_lower.unwrap() * rows[1].confidence_upper.unwrap() - 1.).abs() < 1e-14);
  assert_eq!(rows[1].standard_error, Some(0.25));
  assert!(hazard_ratios(&[]).is_empty());
}

#[test]
fn positive_scale_representation_is_checked_for_each_value_separately() {
  let h = hazard_ratios(&[
    estimate(709., 1.),
    estimate(-746., 100.),
    estimate(713., 1e-5),
    estimate(0., 0.),
  ]);
  assert!(h[0].value.is_some() && h[0].confidence_upper.is_none());
  assert!(h[0].confidence_lower.is_some());
  assert!(h[1].value.is_none() && h[1].confidence_lower.is_none());
  assert!(h[1].standard_error.is_some_and(|v| v > 0.));
  assert!(h[1].confidence_upper.is_some());
  assert!(h[2].value.is_none() && h[2].standard_error.unwrap().is_finite());
  assert_eq!(h[2].statistic, Some(713. / 1e-5));
  assert_eq!((h[3].value, h[3].standard_error), (Some(1.), Some(0.)));
  assert_eq!((h[3].statistic, h[3].confidence_upper), (None, None));
}
