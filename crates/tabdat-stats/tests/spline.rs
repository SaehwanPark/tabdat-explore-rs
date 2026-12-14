use tabdat_stats::{MAX_SPLINE_KNOTS, RestrictedCubicSpline};

fn numbers(text: &str) -> Vec<f64> {
  text
    .split_ascii_whitespace()
    .map(|s| s.parse().unwrap())
    .collect()
}

#[test]
fn all_columns_match_exact_rational_truncated_power_including_extreme_tails() {
  let mut checks = 0;
  for line in include_str!("fixtures/spline/basis.csv").lines().skip(1) {
    let fields: Vec<_> = line.split(',').collect();
    let spline = RestrictedCubicSpline::new(numbers(fields[0])).unwrap();
    let values = spline.evaluate(fields[1].parse().unwrap()).unwrap();
    let reference = numbers(fields[2]);
    assert_eq!(values.len(), reference.len());
    for (a, b) in values.iter().zip(reference) {
      // Binary knots are exact. A small relative allowance covers scaled
      // products and division. Expected zeros must remain exactly zero.
      assert!(
        (*a - b).abs() <= 32. * f64::EPSILON * b.abs(),
        "{line}: {a} vs {b}"
      );
      checks += 1;
    }
  }
  assert_eq!(checks, 412);
}

#[test]
fn units_translation_and_tail_linearity_do_not_depend_on_sample_or_order() {
  let knots = vec![-5., -1., 0., 2., 7., 11.];
  let basis = RestrictedCubicSpline::new(knots.clone()).unwrap();
  let shifted =
    RestrictedCubicSpline::new(knots.iter().map(|x| x * 8. + 1_000_000.).collect()).unwrap();
  for x in [-7., -1., -1.25, 0.5, 7., 10.75, 11., 25., 300.] {
    let a = basis.evaluate(x).unwrap();
    let b = shifted.evaluate(8. * x + 1_000_000.).unwrap();
    assert_eq!(a[0], x);
    assert_eq!(b[0], 8. * x + 1_000_000.);
    for j in 1..a.len() {
      assert_eq!(8. * a[j], b[j]);
    }
  }
  for j in 0..knots.len() - 1 {
    let f = |x| basis.evaluate(x).unwrap()[j];
    assert_eq!(f(13.) - f(12.), f(12.) - f(11.));
  }
}

#[test]
fn reject_missing_unordered_unrepresentable_and_numerically_duplicate_knots() {
  for knots in [
    vec![],
    vec![1., 2.],
    vec![1., 3., 2.],
    vec![0., 0., 1.],
    vec![0., 1., f64::INFINITY],
    vec![f64::NAN, 1., 3.],
    vec![-f64::MAX, 0., f64::MAX],
    vec![0., 1e30, 1e30 + 1.],
  ] {
    assert!(RestrictedCubicSpline::new(knots).is_err());
  }
  let knots = |n| (0..n).map(|i| i as f64).collect();
  assert!(RestrictedCubicSpline::new(knots(MAX_SPLINE_KNOTS + 1)).is_err());
  let max = RestrictedCubicSpline::new(knots(MAX_SPLINE_KNOTS)).unwrap();
  assert_eq!(max.evaluate(8.).unwrap().len(), MAX_SPLINE_KNOTS - 1);
  for x in [f64::INFINITY, f64::NAN, f64::MAX] {
    assert!(max.evaluate(x).is_err());
  }
}
