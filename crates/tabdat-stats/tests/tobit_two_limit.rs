use tabdat_stats::{
  EstimationProblem, TobitOptions, fit_tobit_limits, tobit_average_marginal_effects,
  tobit_predict_row,
};

const Y: [f64; 100] = [
  1.358777, 0.000000, 3.000000, 1.298885, 1.507751, 0.000000, 0.000000, 0.000000, 0.824680,
  1.405928, 2.177729, 0.000000, 0.010784, 2.313085, 0.000000, 2.815207, 3.000000, 0.900725,
  0.000000, 1.967920, 0.556658, 0.000000, 1.055776, 1.785479, 1.653541, 3.000000, 0.174804,
  2.054507, 3.000000, 3.000000, 0.000000, 3.000000, 1.559094, 3.000000, 1.220712, 2.956286,
  3.000000, 1.351160, 2.718088, 0.000000, 0.123913, 1.853679, 2.307666, 1.548041, 0.000000,
  3.000000, 0.910153, 0.000000, 0.996398, 2.070115, 0.000000, 1.894588, 0.062187, 0.000000,
  0.320696, 3.000000, 0.000000, 0.000000, 0.691976, 1.815366, 0.110304, 2.793696, 0.000000,
  0.691932, 0.000000, 2.266068, 0.192258, 3.000000, 0.987821, 3.000000, 2.222039, 0.000000,
  2.358532, 0.000000, 0.817742, 1.939402, 2.452957, 0.397139, 0.977551, 3.000000, 0.000000,
  3.000000, 0.810831, 0.000000, 0.000000, 3.000000, 0.000000, 1.447297, 2.676050, 3.000000,
  0.000000, 2.622910, 1.804189, 2.904073, 0.000000, 0.357578, 0.543342, 0.000000, 1.937727,
  1.187546,
];

const X1: [f64; 100] = [
  0.5206, -1.0797, 0.1392, -0.0847, -0.6666, -2.5161, -0.7351, -1.0201, 0.1136, -0.4738, -0.4082,
  -0.7304, -0.2214, -0.2258, -2.5469, 1.3470, 0.6164, 0.2176, -0.8047, 0.6897, -0.3287, -0.1647,
  -1.3920, 1.4658, 0.0482, 1.9081, 1.7309, 0.0581, 0.6453, 1.7256, -0.5290, 0.1664, -0.2547,
  0.3328, 0.1824, 1.1646, 0.5935, -0.8918, 0.5773, -0.8249, -1.1573, 0.7780, -1.2042, 0.3067,
  -0.8337, 1.4181, 0.7118, -0.4025, 0.7994, 0.4265, -1.1699, -0.2062, -0.9306, 0.4494, -0.6448,
  -0.2314, -1.2364, -0.9610, 0.1340, -0.9991, -0.1415, 0.1673, -0.1988, -0.2912, -1.7344, -0.2727,
  -1.7999, 1.1527, -1.0033, 0.1482, 0.5195, 0.0054, 1.3470, -0.8470, 0.4434, -0.9771, 2.1245,
  0.6877, -0.3434, 0.7852, -1.1556, 1.5089, -1.1555, -1.5568, -0.0552, 0.8492, -0.0111, -0.7603,
  1.1758, 2.4144, -1.9585, 1.4736, -0.4749, 0.9812, -1.8244, -0.2606, -0.9588, -0.4903, -1.0773,
  0.3694,
];

const X2: [f64; 100] = [
  1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
  0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0,
  0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
  1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
  1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0,
  1.0, 0.0, 0.0, 0.0, 0.0,
];

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
  let diff = (actual - expected).abs();
  assert!(
    diff <= tol,
    "{label}: expected {expected:.12}, got {actual:.12} (diff {diff:.3e} > {tol:.3e})"
  );
}

#[test]
fn two_limit_tobit_matches_r_estimates_predictions_and_ames() {
  let design: Vec<Vec<f64>> = X1.iter().zip(X2).map(|(&a, b)| vec![a, b]).collect();
  let problem =
    EstimationProblem::new("y", vec!["x1".into(), "x2".into()], Y.to_vec(), design).unwrap();
  let fit = fit_tobit_limits(&problem, 0.0, Some(3.0), &TobitOptions::default()).unwrap();

  assert_eq!(fit.left_censored_count, 27);
  assert_eq!(fit.uncensored_count, 57);
  assert_eq!(fit.right_censored_count, 16);
  assert_eq!(fit.upper_limit, Some(3.0));

  assert_close(fit.log_likelihood, -129.058210809669, 1e-8, "ll");
  assert_close(fit.coefficients[0].value, 1.621296333579, 1e-6, "b0");
  assert_close(fit.coefficients[1].value, 1.270496921270, 1e-6, "b1");
  assert_close(fit.coefficients[2].value, -0.786604946790, 1e-6, "b2");
  assert_close(fit.scale.log_value, 0.279796122274, 1e-6, "lnsigma");

  assert_close(
    fit.coefficients[0].standard_error,
    0.190927770446,
    1e-5,
    "se b0",
  );
  assert_close(
    fit.coefficients[1].standard_error,
    0.171874884769,
    1e-5,
    "se b1",
  );
  assert_close(
    fit.coefficients[2].standard_error,
    0.298003897680,
    1e-5,
    "se b2",
  );
  assert_close(
    fit.scale.log_standard_error,
    0.102750384403,
    1e-5,
    "se lnsigma",
  );

  let (xb, pr, mean) = tobit_predict_row(&fit, &[X1[0], X2[0]]).unwrap();
  assert_close(xb, 1.496112084003, 1e-6, "xb");
  assert_close(pr, 0.743164287240, 1e-6, "pr");
  assert_close(mean, 1.497110634354, 1e-6, "mean");

  let ames = tobit_average_marginal_effects(&fit).unwrap();
  assert_close(ames.effects[0].value, 0.724908651166, 1e-6, "ame x1");
  assert_close(ames.effects[1].value, -0.448813941562, 1e-6, "ame x2");
  assert_close(
    ames.effects[0].standard_error,
    0.058863015459,
    1e-5,
    "ame se x1",
  );
  assert_close(
    ames.effects[1].standard_error,
    0.162290125304,
    1e-5,
    "ame se x2",
  );

  // Rejects upper <= lower
  assert!(fit_tobit_limits(&problem, 3.0, Some(3.0), &TobitOptions::default()).is_err());
  assert!(fit_tobit_limits(&problem, 3.0, Some(2.0), &TobitOptions::default()).is_err());
}
