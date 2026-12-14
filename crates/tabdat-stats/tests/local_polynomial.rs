use tabdat_stats::{MAX_LOCAL_ROWS, local_polynomial};

fn row(line: &str) -> Vec<f64> {
  line.split(',').map(|v| v.parse().unwrap()).collect()
}

#[test]
fn fit_and_hc1_slope_and_level_match_independent_weighted_qr_on_tied_grids() {
  let data = include_str!("fixtures/local_polynomial/sample.csv")
    .lines()
    .skip(1)
    .map(|line| {
      let r = row(line);
      (r[0], r[1])
    })
    .collect::<Vec<_>>();
  let expected = include_str!("fixtures/local_polynomial/estimates.csv")
    .lines()
    .skip(1)
    .map(row)
    .collect::<Vec<_>>();
  assert_eq!(data.len(), 54);
  assert_eq!(expected.len(), 60);
  let mut checks = 0;
  for window in expected.as_chunks::<20>().0 {
    let grid = window.iter().map(|r| r[0]).collect::<Vec<_>>();
    for degree in 0..=1 {
      let results = local_polynomial(&data, &grid, window[0][1], degree).unwrap();
      let mut reversed = data.clone();
      reversed.reverse();
      assert_eq!(
        results,
        local_polynomial(&reversed, &grid, window[0][1], degree).unwrap()
      );
      for (actual, r) in results.iter().zip(window) {
        assert_eq!(actual.neighbors as f64, r[if degree == 0 { 2 } else { 5 }]);
        let values = if degree == 0 {
          assert!(actual.slope.is_none() && actual.slope_se.is_none());
          vec![(actual.mean, r[3]), (actual.se, r[4])]
        } else {
          vec![
            (actual.mean, r[6]),
            (actual.slope, r[7]),
            (actual.se, r[8]),
            (actual.slope_se, r[9]),
          ]
        };
        for (value, target) in values {
          // R uses lm.wfit with unscaled centered columns. Allow for different
          // rounding at one-sided extrapolation points and in the HC1 inverse.
          let value = value.unwrap();
          assert!(
            (value - target).abs() < 2e-11 * (1. + target.abs()),
            "{value} vs {target}"
          );
          checks += 1;
        }
      }
    }
  }
  assert_eq!(checks, 360);
}

#[test]
fn zero_weights_sparse_support_and_saturated_fits_have_distinct_results() {
  let sample = [(0., 0.), (0., 4.), (1., 5.), (2., 9.), (9., 1.)];
  let grid = [0., 1.5, 9., 0., 50.];
  let c = local_polynomial(&sample, &grid, 1., 0).unwrap();
  assert_eq!(c[0], c[3]);
  assert_eq!(c[0].neighbors, 2);
  assert_eq!(c[0].mean, Some(2.));
  assert!((c[0].se.unwrap() - 2.).abs() < 1e-14);
  assert_eq!(c[2].mean, Some(1.));
  assert!(c[2].se.is_none());
  let l = local_polynomial(&sample, &grid, 1., 1).unwrap();
  assert_eq!(l[0], l[3]);
  for i in [0, 2, 4] {
    assert_eq!(l[i].neighbors, c[i].neighbors);
    assert!(l[i].mean.is_none() && l[i].slope.is_none());
  }
  assert_eq!(l[4].neighbors, 0);
  assert!((l[1].mean.unwrap() - 7.).abs() < 1e-13);
  assert!((l[1].slope.unwrap() - 4.).abs() < 1e-13);
  assert!(l[1].se.is_none() && l[1].slope_se.is_none());
  // The point immediately inside the boundary must have positive weight.
  let adjacent = local_polynomial(&[(1_f64.next_down(), 5.)], &[0.], 1., 0).unwrap();
  assert_eq!(adjacent[0].mean, Some(5.));
}

#[test]
fn exact_lines_uneven_scales_and_bandwidth_units() {
  for (scale, response) in [(1., 1.), (1e-180, 1e-170), (1e190, 1e-90), (1e290, 1e305)] {
    let input = [-4., -2., -0.5, 0., 1.5, 3., 5.].map(|x| (x * scale, (3. + 4. * x) * response));
    let grid = [0., 1., 1., -0., -3.5].map(|x| x * scale);
    let fits = local_polynomial(&input, &grid, 4.5 * scale, 1).unwrap();
    assert_eq!(fits[1], fits[2]);
    assert_eq!(fits[0], fits[3]);
    for (point, t) in fits.iter().zip(grid) {
      assert!((point.mean.unwrap() / response - 3. - 4. * (t / scale)).abs() < 1e-12);
      assert!((point.slope.unwrap() / (response / scale) - 4.).abs() < 1e-12);
      assert!(point.se.unwrap() / response < 1e-12);
      assert!(point.slope_se.unwrap() / (response / scale) < 1e-12);
    }
  }
}

#[test]
fn invalid_training_evaluations_and_work_fail_before_results() {
  let sample = [(0., 1.), (1., 2.)];
  assert!(local_polynomial(&[], &[0.], 1., 0).is_err());
  assert!(local_polynomial(&sample, &[], 1., 0).is_err());
  assert!(local_polynomial(&sample, &[1.], 1., 2).is_err());
  for h in [0., -1., f64::NAN, f64::INFINITY] {
    assert!(local_polynomial(&sample, &[0.], h, 0).is_err());
  }
  for x in [f64::NAN, f64::NEG_INFINITY] {
    assert!(local_polynomial(&[(x, 1.)], &[0.], 1., 0).is_err());
    assert!(local_polynomial(&[(0., x)], &[0.], 1., 0).is_err());
    assert!(local_polynomial(&sample, &[x], 1., 1).is_err());
  }
  let many = vec![(1., 1.); MAX_LOCAL_ROWS + 1];
  assert!(local_polynomial(&many, &[1.], 1., 0).is_err());
  let grid = (0..5001).map(f64::from).collect::<Vec<_>>();
  assert!(local_polynomial(&many[..5000], &grid, 1., 0).is_err());
  assert_eq!(
    local_polynomial(&many[..5000], &vec![1.; 5001], 1., 0)
      .unwrap()
      .len(),
    5001
  );
  assert!(local_polynomial(&[(0., -1.), (1e-310, 1.)], &[0.], 1., 1).is_err());
}
