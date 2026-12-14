use tabdat_stats::{
  EivLogitResult, EstimationProblem, EstimationSample, eiv_logit_prediction, fit_binary_logit,
  fit_eiv_logit,
};

fn problem(column: usize) -> EstimationProblem {
  let mut x = Vec::new();
  let mut y = Vec::new();
  for line in include_str!("fixtures/eiv_logit/inputs.csv")
    .lines()
    .skip(1)
  {
    let row = line
      .split(',')
      .map(|v| v.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    y.push(row[0]);
    x.push(vec![row[column]]);
  }
  EstimationProblem::new("y", vec!["w".into()], y, x)
    .unwrap()
    .with_sample(EstimationSample::all_retained(32))
}

fn fields(f: &EivLogitResult) -> [f64; 21] {
  let a = &f.coefficients[0];
  let b = &f.coefficients[1];
  let v = &f.covariance;
  [
    f.observation_count as f64,
    f.event_count as f64,
    f.log_likelihood,
    f.null_log_likelihood,
    f.brier_score,
    a.value,
    b.value,
    a.standard_error,
    b.standard_error,
    a.statistic,
    b.statistic,
    a.p_value,
    b.p_value,
    a.confidence_lower,
    a.confidence_upper,
    b.confidence_lower,
    b.confidence_upper,
    v[0][0],
    v[0][1],
    v[1][0],
    v[1][1],
  ]
}

fn close(a: f64, b: f64, tol: f64) {
  assert!(
    (a - b).abs() <= tol * b.abs().max(1.),
    "{a} vs {b} at {tol}"
  );
}

#[test]
fn simpson_bfgs_and_numerical_information_agree_on_five_designs() {
  macro_rules! fixture {
    ($name:literal) => {
      (
        include_str!(concat!("fixtures/eiv_logit/", $name, ".csv")),
        include_str!(concat!("fixtures/eiv_logit/", $name, "_pred.csv")),
      )
    };
  }
  let mut checked = 0;
  for (col, ratio, robust, (table, probabilities)) in [
    (1, 0., false, fixture!("clean")),
    (1, 0.04, false, fixture!("low")),
    (2, 1., false, fixture!("moderate")),
    (2, 1., true, fixture!("robust")),
    (3, 4., false, fixture!("high")),
  ] {
    let d = problem(col);
    let fit = fit_eiv_logit(&d, ratio, robust).unwrap();
    assert_eq!(fit.robust, robust);
    assert_eq!(fit.sample, d.sample);
    assert_eq!(fit.coefficients[1].name, "latent(w)");
    assert_eq!(fit.quadrature_nodes, if ratio == 0. { 0 } else { 64 });
    assert!(fit.max_mean_score <= 1e-11);
    assert_eq!(fit.threshold_log_likelihood.is_none(), ratio == 0.);
    if let Some(limit) = fit.threshold_log_likelihood {
      assert!(fit.log_likelihood > limit);
    }
    assert_eq!(table.lines().count(), 22);
    for (actual, row) in fields(&fit).into_iter().zip(table.lines().skip(1)) {
      let (name, number) = row.split_once(',').unwrap();
      // Different integration rules and numerical differentiation of
      // individual scores in R, including a fairly flat high-noise fit.
      let tol = if matches!(name, "a" | "b" | "ll" | "ll0") {
        1e-8
      } else {
        5e-8
      };
      close(actual, number.parse().unwrap(), tol);
      checked += 1;
    }
    assert_eq!(probabilities.lines().count(), 33);
    for (x, row) in d.design_matrix.iter().zip(probabilities.lines().skip(1)) {
      let p = eiv_logit_prediction(&fit, x[0], Some(95.)).unwrap();
      let values = [
        p.estimate,
        p.standard_error,
        p.lower.unwrap(),
        p.upper.unwrap(),
      ];
      assert_eq!(row.split(',').count(), 4);
      for (actual, target) in values.into_iter().zip(row.split(',')) {
        close(actual, target.parse().unwrap(), 1e-8);
        checked += 1;
      }
    }
  }
  assert_eq!(checked, 745);
}

#[test]
fn no_error_equals_ordinary_logit_and_reflection_reverses_the_latent_slope() {
  let d = problem(1);
  let original = fit_binary_logit(&d).unwrap();
  let exact = fit_eiv_logit(&d, 0., false).unwrap();
  close(original.log_likelihood, exact.log_likelihood, 1e-10);
  for j in 0..2 {
    close(
      exact.coefficients[j].value,
      original.coefficients[j].value,
      1e-9,
    );
    for k in 0..2 {
      close(exact.covariance[j][k], original.covariance[j][k], 1e-9);
    }
  }
  let mut reflected = problem(2);
  let a = fit_eiv_logit(&reflected, 1., true).unwrap();
  for x in &mut reflected.design_matrix {
    x[0] = 1. - x[0];
  }
  let b = fit_eiv_logit(&reflected, 1., true).unwrap();
  close(a.log_likelihood, b.log_likelihood, 1e-11);
  close(
    a.coefficients[0].value + a.coefficients[1].value,
    b.coefficients[0].value,
    1e-10,
  );
  close(-a.coefficients[1].value, b.coefficients[1].value, 1e-10);
  for x in [-0.9, 0., 0.3, 0.8, 1., 2.] {
    let p = eiv_logit_prediction(&a, x, Some(90.)).unwrap();
    let q = eiv_logit_prediction(&b, 1. - x, Some(90.)).unwrap();
    close(p.estimate, q.estimate, 1e-11);
    close(p.standard_error, q.standard_error, 1e-10);
    close(p.upper.unwrap(), q.upper.unwrap(), 1e-10);
  }
}

#[test]
fn no_signal_and_tiny_measurement_error_have_the_expected_limits() {
  let d = problem(1);
  let small = fit_eiv_logit(&d, 1e-6, false).unwrap();
  let exact = fit_eiv_logit(&d, 0., false).unwrap();
  close(
    small.coefficients[1].value,
    exact.coefficients[1].value,
    1e-6,
  );
  let mut balanced = d;
  for j in 0..16 {
    balanced.response[j * 2] = 0.;
    balanced.response[j * 2 + 1] = 1.;
    balanced.design_matrix[j * 2 + 1][0] = balanced.design_matrix[j * 2][0];
  }
  let fit = fit_eiv_logit(&balanced, 1., false).unwrap();
  assert_eq!(fit.coefficients[1].value, 0.);
  for w in [-0.5, 0., 0.2, 0.8, 1., 1.5] {
    close(
      eiv_logit_prediction(&fit, w, None).unwrap().estimate,
      0.5,
      1e-14,
    );
  }
}

#[test]
fn finite_unidentified_and_boundary_failures_never_acquire_inference() {
  let d = problem(2);
  // Profiling at ratio 4 improves through slope 300 toward the limit
  // at latent threshold 0.47145. This proxy overlaps across both groups.
  let error = fit_eiv_logit(&d, 4., false).unwrap_err().to_string();
  assert!(
    error.contains("interior") || error.contains("endpoint") || error.contains("infinite-slope"),
    "{error}"
  );
  for r in [0., -1., 1e-7, 101., f64::INFINITY, f64::NAN] {
    assert!(fit_eiv_logit(&d, r, false).is_err());
  }
  let mut bad = d.clone();
  bad.response[0] = 0.5;
  assert!(fit_eiv_logit(&bad, 1., false).is_err());
  bad.response.fill(1.);
  assert!(fit_eiv_logit(&bad, 1., false).is_err());
  bad.response[..16].fill(0.);
  assert!(fit_eiv_logit(&bad, 1., false).is_err());
  let mut bad = d.clone();
  bad.design_matrix.fill(vec![0.2]);
  assert!(fit_eiv_logit(&bad, 1., false).is_err());
  bad.design_matrix[0][0] += 1e-9;
  assert!(fit_eiv_logit(&bad, 1., false).is_err());
  assert!(fit_eiv_logit(&d.clone().with_intercept(false), 1., false).is_err());
  assert!(fit_eiv_logit(&d.clone().with_weights(vec![1.; 32]), 1., false).is_err());
  let mut f = fit_eiv_logit(&d, 1., false).unwrap();
  for w in [f64::NAN, 1e90, -1e100] {
    assert!(eiv_logit_prediction(&f, w, None).is_err());
  }
  for l in [0., 100., f64::NAN, 101.] {
    assert!(eiv_logit_prediction(&f, 0., Some(l)).is_err());
  }
  f.covariance.pop();
  assert!(eiv_logit_prediction(&f, 0., Some(90.)).is_err());
}
