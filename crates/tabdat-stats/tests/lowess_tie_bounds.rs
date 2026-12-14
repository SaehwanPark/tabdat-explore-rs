use tabdat_stats::{smooth_lowess, smooth_lowess_with_tie_bounds};

fn close(x: f64, y: f64) {
  assert!((x - y).abs() <= 1e-10 * (1. + y.abs()), "{x} vs {y}");
}

// Exchange outcomes only inside a numeric-X group. Brute force is feasible
// on these small problems even when both ends cut through distinct groups.
fn each_order(x: &[f64], y: &mut [f64], i: usize, visit: &mut impl FnMut(&[f64])) {
  if i == x.len() {
    visit(y);
    return;
  }
  for j in i..x.len() {
    if x[i] == x[j] {
      y.swap(i, j);
      each_order(x, y, i + 1, visit);
      y.swap(i, j);
    }
  }
}

fn enumerate(x: &[f64], y: &[f64], span: f64, expected: usize) {
  let (fit, b) = smooth_lowess_with_tie_bounds(x, y, span).unwrap();
  assert_eq!(fit, smooth_lowess(x, y, span).unwrap());
  let mut lower = vec![f64::INFINITY; x.len()];
  let mut upper = vec![f64::NEG_INFINITY; x.len()];
  let mut count = 0;
  each_order(x, &mut y.to_vec(), 0, &mut |v| {
    count += 1;
    let curr = smooth_lowess(x, v, span).unwrap();
    for (i, &u) in x.iter().enumerate() {
      for (j, &z) in x.iter().enumerate() {
        if u == z {
          lower[i] = lower[i].min(curr.values[j]);
          upper[i] = upper[i].max(curr.values[j]);
        }
      }
    }
  });
  assert_eq!(count, expected);
  for i in 0..x.len() {
    close(b.lower[i], lower[i]);
    close(b.upper[i], upper[i]);
    assert!(b.lower[i] <= fit.values[i] && b.upper[i] >= fit.values[i]);
  }
}

#[test]
fn exact_extrema_cover_both_partial_edges_and_different_ranks_at_the_same_x() {
  // Four groups, with signed zero a single tie, plus a unique X at 2.
  let x = [-0., -2., 1., 0., -2., 1., 1., 0., 2.];
  let y = [5., -12., 2., 0., 17., 41., -7., -2., 10.];
  for span in [0.1, 0.3, 0.5, 0.75, 0.99] {
    enumerate(&x, &y, span, 72);
  }
  let x = [1., 2., 1., 1., 1., 1., 1.];
  let y = [10., 20., -3., 2., -9., 3., 4.];
  enumerate(&x, &y, 0.5, 720);
}

#[test]
fn coincident_windows_use_local_subset_means_and_identity_windows_cover_all_ranks() {
  let x = [2.; 5];
  let y = [1., 8., 7., 4., -1.];
  let (fit, b) = smooth_lowess_with_tie_bounds(&x, &y, 0.6).unwrap();
  assert_eq!(fit.half_window, 1);
  assert_eq!(fit.local_constant_windows, 5);
  for i in 0..5 {
    close(b.lower[i], 0.);
    close(b.upper[i], 7.5);
  }
  let (fit, b) = smooth_lowess_with_tie_bounds(&x, &y, 0.1).unwrap();
  assert_eq!(fit.values, y);
  assert_eq!(b.lower, [-1.; 5]);
  assert_eq!(b.upper, [8.; 5]);
}

#[test]
fn unique_values_have_exactly_the_stable_fit_and_do_not_rescale_across_unrelated_windows() {
  let x = [0., 2., 4., 1., 3.];
  let y = [1e-190, 3e-190, 1e190, 2e-190, 4e-190];
  let (fit, b) = smooth_lowess_with_tie_bounds(&x, &y, 0.6).unwrap();
  assert_eq!(fit.values, b.lower);
  assert_eq!(fit.values, b.upper);
  assert!(b.lower[0] > 0.);
}

#[test]
fn a_negative_local_linear_weight_cannot_reverse_the_bounds() {
  let x = [0., 0.1, 0.2, 0.7, 1., 1., 1., 1., 2., 3., 4.];
  let y = [0., 0., 0., 0., 1e12, -1e12, 0., 1., 0., 0., 0.];
  let (fit, b) = smooth_lowess_with_tie_bounds(&x, &y, 0.8).unwrap();
  // mpmath 1.4, 80-digit direct weighted normal equations with z=(X-Xi)/d.
  // At i=3 the complete X=1 group contributes 1 despite ±1e12 values.
  close(fit.values[0], -22.349334827482906);
  close(fit.values[3], 0.1010880118643177);
  close(fit.values[8], 0.08524205378121913);
  assert!(b.lower[0] < -1. && b.upper[0] > 1.);
  enumerate(&x, &y, 0.8, 24);
}

#[test]
fn smoothing_preconditions_apply_before_any_sensitivity_work() {
  for (x, y, span) in [
    (vec![1.], vec![1.], 0.8),
    (vec![1., 2.], vec![1.], 0.8),
    (vec![1., f64::NAN], vec![1., 2.], 0.8),
    (vec![1., 1.], vec![1., 2.], 0.2),
    (vec![-f64::MAX, 0., 0., 0., f64::MAX], vec![1.; 5], 1.),
    (vec![1.; 10000], vec![0.; 10000], 0.8),
  ] {
    assert!(smooth_lowess_with_tie_bounds(&x, &y, span).is_err());
  }
}

#[test]
fn cancellation_and_overflow_safe_means_work_inside_ties() {
  let y = [f64::MAX, 1e-120, -f64::MAX, 1.0, 2.0];
  let (_, b) = smooth_lowess_with_tie_bounds(&[1.; 5], &[f64::MAX; 5], 0.6).unwrap();
  assert_eq!(b.lower, [f64::MAX; 5]);
  assert_eq!(b.upper, [f64::MAX; 5]);
  let f = smooth_lowess(&[1.; 5], &y, 0.6).unwrap();
  close(f.values[1] / 1e-120, 1. / 3.);
}
