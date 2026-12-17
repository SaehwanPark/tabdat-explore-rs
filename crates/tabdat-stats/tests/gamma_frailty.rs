use tabdat_stats::{
  EstimationProblem, EstimationSample, ExponentialPredictionKind, WeibullOptions,
  WeibullPredictionKind, exponential_predict_row, fit_exponential_gamma, fit_weibull_gamma,
  weibull_predict_row,
};

const TIME: [f64; 80] = [
  0.4137, 0.2409, 0.4461, 2.9388, 1.2569, 0.6604, 1.1457, 10.4277, 3.5000, 0.5464, 4.0499, 0.1609,
  8.9727, 0.3495, 1.3811, 1.3670, 1.6233, 1.2808, 0.4017, 9.8567, 0.3559, 0.0977, 2.2558, 3.7598,
  3.5557, 2.3729, 0.8518, 0.4381, 0.1181, 0.7249, 0.9388, 0.0902, 4.4971, 0.1214, 3.0021, 3.3158,
  13.9598, 5.7049, 2.9951, 0.2377, 1.9383, 1.1173, 0.3798, 0.9377, 1.9952, 9.4010, 2.9566, 0.1526,
  0.4249, 0.4423, 1.9784, 0.6045, 0.0686, 3.0755, 2.2328, 1.7090, 0.0472, 0.0610, 0.5812, 1.5503,
  2.9971, 1.3534, 1.5067, 0.0488, 4.1771, 2.6037, 2.3011, 0.1386, 0.1803, 0.8628, 0.3807, 0.5433,
  0.8277, 3.2298, 0.8289, 5.5870, 0.1007, 1.8799, 0.0994, 0.6240,
];

const EVENT: [f64; 80] = [
  1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0,
  1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0,
  0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
  1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0,
  1.0, 0.0, 0.0, 1.0,
];

const X1: [f64; 80] = [
  0.5855, 0.7095, -0.1093, -0.4535, 0.6059, -1.8180, 0.6301, -0.2762, -0.2842, -0.9193, -0.1162,
  1.8173, 0.3706, 0.5202, -0.7505, 0.8169, -0.8864, -0.3316, 1.1207, 0.2987, 0.7796, 1.4558,
  -0.6443, -1.5531, -1.5977, 1.8051, -0.4816, 0.6204, 0.6121, -0.1623, 0.8119, 2.1968, 2.0492,
  1.6324, 0.2543, 0.4912, -0.3241, -1.6621, 1.7677, 0.0258, 1.1285, -2.3804, -1.0603, 0.9371,
  0.8545, 1.4607, -1.4131, 0.5674, 0.5832, -1.3068, -0.5404, 1.9477, 0.0536, 0.3517, -0.6710,
  0.2780, 0.6912, 0.8238, 2.1451, -2.3469, 0.1496, -1.3425, 0.5533, 1.5900, -0.5869, -1.8324,
  0.8881, 1.5935, 0.5169, -1.2957, 0.0546, -0.7846, -1.0494, 2.3305, 1.4027, 0.9426, 0.8263,
  -0.8115, 0.4762, 1.0213,
];

const X2: [f64; 80] = [
  1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0,
  1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
  0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0,
  1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0,
  1.0, 1.0, 0.0, 0.0,
];

fn problem(clustered: bool) -> EstimationProblem {
  let design: Vec<Vec<f64>> = X1.iter().zip(X2).map(|(&a, b)| vec![a, b]).collect();
  let mut p = EstimationProblem::new(
    "time",
    vec!["x1".into(), "x2".into()],
    TIME.to_vec(),
    design,
  )
  .expect("problem");
  if clustered {
    let groups: Vec<String> = (0..80).map(|i| format!("g{}", i / 5 + 1)).collect();
    p = p.with_sample(EstimationSample {
      total_observations: 80,
      dropped_observations: 0,
      retained_indices: (0..80).collect(),
      weights: None,
      cluster_groups: Some(groups),
    });
  }
  p
}

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
  let diff = (actual - expected).abs();
  assert!(
    diff <= tol,
    "{label}: expected {expected:.12}, got {actual:.12} (diff {diff:.3e} > {tol:.3e})"
  );
}

#[test]
fn exponential_gamma_frailty_matches_r_model_robust_cluster_and_predictions() {
  let p = problem(false);
  let fit = fit_exponential_gamma(&p, "event", &EVENT, false, None).expect("fit");
  assert!(fit.inverse_gaussian_frailty.is_none());
  let f = fit.gamma_frailty.as_ref().expect("gamma frailty");

  assert_close(fit.log_likelihood, -78.948341461608, 1e-8, "exp ll");
  assert_close(fit.coefficients[0].value, -0.452165049363, 1e-7, "b0");
  assert_close(fit.coefficients[1].value, 0.656244386404, 1e-7, "b1");
  assert_close(fit.coefficients[2].value, -0.939843344883, 1e-7, "b2");
  assert_close(f.log_variance, 0.461978164966, 1e-6, "lnth");

  assert_close(
    fit.coefficients[0].standard_error,
    0.390762397094,
    1e-6,
    "se b0",
  );
  assert_close(
    fit.coefficients[1].standard_error,
    0.244099421953,
    1e-6,
    "se b1",
  );
  assert_close(
    fit.coefficients[2].standard_error,
    0.520623699772,
    1e-6,
    "se b2",
  );
  assert_close(f.log_standard_error, 0.429942770217, 1e-6, "se lnth");

  let row0 = [X1[0], X2[0]];
  let t0 = Some(TIME[0]);
  assert_close(
    exponential_predict_row(&fit, &row0, t0, ExponentialPredictionKind::Xb).unwrap(),
    -1.007777306007,
    1e-7,
    "exp xb",
  );
  assert_close(
    exponential_predict_row(&fit, &row0, t0, ExponentialPredictionKind::Hazard).unwrap(),
    0.294452439004,
    1e-7,
    "exp hazard",
  );
  assert_close(
    exponential_predict_row(&fit, &row0, t0, ExponentialPredictionKind::CumulativeHazard).unwrap(),
    0.135369858375,
    1e-7,
    "exp cumhaz",
  );
  assert_close(
    exponential_predict_row(&fit, &row0, t0, ExponentialPredictionKind::Survival).unwrap(),
    0.873392820294,
    1e-7,
    "exp survival",
  );

  // Robust sandwich
  let rob = fit_exponential_gamma(&p, "event", &EVENT, true, None).expect("robust");
  let rf = rob.gamma_frailty.as_ref().unwrap();
  assert_close(
    rob.coefficients[0].standard_error,
    0.332819030204,
    1e-6,
    "rob se b0",
  );
  assert_close(
    rob.coefficients[1].standard_error,
    0.222229869774,
    1e-6,
    "rob se b1",
  );
  assert_close(
    rob.coefficients[2].standard_error,
    0.538125980416,
    1e-6,
    "rob se b2",
  );
  assert_close(rf.log_standard_error, 0.376321534334, 1e-6, "rob se lnth");

  // Cluster sandwich
  let pc = problem(true);
  let clu = fit_exponential_gamma(&pc, "event", &EVENT, false, Some("grp")).expect("cluster");
  let cf = clu.gamma_frailty.as_ref().unwrap();
  assert_close(
    clu.coefficients[0].standard_error,
    0.329526799402,
    1e-6,
    "clu se b0",
  );
  assert_close(
    clu.coefficients[1].standard_error,
    0.257262448366,
    1e-6,
    "clu se b1",
  );
  assert_close(
    clu.coefficients[2].standard_error,
    0.621868193750,
    1e-6,
    "clu se b2",
  );
  assert_close(cf.log_standard_error, 0.393172582499, 1e-6, "clu se lnth");
}

#[test]
fn weibull_gamma_frailty_matches_r_estimates_se_and_predictions() {
  let p = problem(false);
  let fit = fit_weibull_gamma(&p, "event", &EVENT, &WeibullOptions::default()).expect("fit");
  assert!(fit.inverse_gaussian_frailty.is_none());
  let f = fit.gamma_frailty.as_ref().expect("gamma frailty");

  assert_close(fit.log_likelihood, -77.423919944276, 1e-7, "weib ll");
  assert_close(fit.coefficients[0].value, 1.689306453665, 1e-4, "weib b0");
  assert_close(fit.coefficients[1].value, 1.676329220799, 1e-4, "weib b1");
  assert_close(fit.coefficients[2].value, -0.928581722895, 1e-4, "weib b2");
  assert_close(fit.shape.log_value, 0.943128654314, 1e-4, "weib lna");
  assert_close(f.log_variance, 2.182794191465, 1e-4, "weib lnth");

  assert_close(
    fit.coefficients[0].standard_error,
    2.360562634107,
    2e-3,
    "weib se b0",
  );
  assert_close(
    fit.coefficients[1].standard_error,
    1.046591869028,
    1e-3,
    "weib se b1",
  );
  assert_close(
    fit.coefficients[2].standard_error,
    1.140897947727,
    1e-3,
    "weib se b2",
  );
  assert_close(
    fit.shape.log_standard_error,
    0.593247559828,
    1e-3,
    "weib se lna",
  );
  assert_close(f.log_standard_error, 0.850105468865, 1e-3, "weib se lnth");

  let row0 = [X1[0], X2[0]];
  let t0 = Some(TIME[0]);
  assert_close(
    weibull_predict_row(&fit, &row0, t0, WeibullPredictionKind::Xb).unwrap(),
    1.742215489548,
    1e-4,
    "weib xb",
  );
  assert_close(
    weibull_predict_row(&fit, &row0, t0, WeibullPredictionKind::Hazard).unwrap(),
    0.587799926366,
    1e-4,
    "weib hazard",
  );
  assert_close(
    weibull_predict_row(&fit, &row0, t0, WeibullPredictionKind::CumulativeHazard).unwrap(),
    0.206601131219,
    1e-4,
    "weib cumhaz",
  );
  assert_close(
    weibull_predict_row(&fit, &row0, t0, WeibullPredictionKind::Survival).unwrap(),
    0.813344002827,
    1e-4,
    "weib survival",
  );
}
