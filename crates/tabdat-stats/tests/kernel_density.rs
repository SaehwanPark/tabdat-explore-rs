use tabdat_stats::epanechnikov_density;

fn close(actual: f64, expected: f64) {
  assert!((actual - expected).abs() < 2e-14, "{actual} != {expected}");
}

// R 4.6.2 on the expanded vector x. For h = 0.9*min(sd(x),IQR(x)/1.349)/length(x)^.2
// (SD when IQR is zero), evaluate mean(.75*pmax(0,1-(x-t)^2/(5*h^2))/(sqrt(5)*h)).
// Small-sample tolerances allow independent rounding of SD, powers and summed terms.
#[test]
fn kernel_density_compressed_observations_match_expanded_r_and_integrate_to_one() {
  let density = epanechnikov_density(&[(-2.0, 2), (0.0, 1), (1.0, 3)], -5.5, 4.5, 10).unwrap();
  assert_eq!(density.kernel, "epanechnikov");
  close(density.bandwidth, 0.9257810999843215);
  for (x, expected) in [
    (-5.5, 0.0),
    (-2.0, 0.12478736373850749),
    (0.0, 0.20730287013888007),
    (0.5, 0.22744250113976042),
    (1.0, 0.22744250113976042),
    (4.5, 0.0),
  ] {
    let vertex = density.points.iter().find(|point| point.x == x).unwrap();
    close(vertex.density, expected);
  }
  let area = density
    .points
    .windows(2)
    .map(|pair| (pair[1].x - pair[0].x) * (pair[1].density + pair[0].density) / 2.0)
    .sum::<f64>();
  // This padded range includes the full kernel support. Trapezoids incur grid error.
  assert!((area - 1.0).abs() < 0.0001, "{area}");
}

#[test]
fn kernel_density_uses_interpolated_quartiles_and_falls_back_for_ties() {
  let sample = [(-0.5, 1), (0.1, 1), (0.4, 1), (2.0, 2), (4.5, 1)];
  let result = epanechnikov_density(&sample, -0.5, 4.5, 1).unwrap();
  close(result.bandwidth, 0.8508699351981608);
  close(result.points[256].density, 0.1508152367825324);
  close(result.points.last().unwrap().density, 0.06569946489468533);
  let tied = epanechnikov_density(&[(0.0, 5), (2.0, 1)], -0.5, 2.5, 3).unwrap();
  close(tied.bandwidth, 0.5135309578229115);
  close(
    tied.points.iter().find(|p| p.x == 0.0).unwrap().density,
    0.5442875311206861,
  );
}

#[test]
fn kernel_density_rejects_bad_support_and_unresolved_grids() {
  for sample in [
    vec![],
    vec![(1.0, 5)],
    vec![(0.0, 1), (1.0, 0)],
    vec![(0.0, 1), (f64::NAN, 1)],
    vec![(0.0, usize::MAX), (1.0, 1)],
    vec![(1.0, 1), (0.0, 1)],
    vec![(0.0, 1), (0.0, 1)],
    vec![(0.0, 1), (2.0, 1)],
    vec![(0.0, 3), (1e-7, 3), (1.0, 1)],
  ] {
    assert!(epanechnikov_density(&sample, 0.0, 1.0, 1).is_err());
  }
  let origin = 2.0_f64.powi(48);
  let sample = [(origin, 2), (origin + 1.0, 1)];
  assert!(epanechnikov_density(&sample, origin, origin + 1.0, 1).is_err());
}
