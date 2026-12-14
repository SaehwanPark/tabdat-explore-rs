use tabdat_stats::{MAX_SUR_ROWS, SurEquation, fit_sur, validate_sur_design};

fn equation(outcome: &str, predictors: &[&str]) -> SurEquation {
  SurEquation {
    outcome: outcome.into(),
    predictors: predictors.iter().map(|s| s.to_string()).collect(),
  }
}
fn equations() -> Vec<SurEquation> {
  vec![
    equation("y1", &["a", "b"]),
    equation("y2", &["b"]),
    equation("y3", &["c3", "a"]),
  ]
}
fn numbers(s: &str) -> Vec<Vec<f64>> {
  s.lines()
    .skip(1)
    .map(|l| {
      l.split(',')
        .map(|s| s.parse().unwrap_or(f64::NAN))
        .collect()
    })
    .collect()
}
fn rows() -> Vec<Vec<f64>> {
  numbers(include_str!("fixtures/sureg/sample.csv"))
    .iter()
    .filter(|r| r.iter().all(|x| x.is_finite()))
    .map(|r| [4, 1, 2, 5, 2, 6, 3, 1].map(|i| r[i]).to_vec())
    .collect()
}
fn check(x: f64, y: f64) {
  // Raw GLS normal equations and nested whitening QR differ in reduction
  // order. Check tiny nonzero probabilities relatively as well.
  let tol = if y != 0. && y.abs() < 1e-7 {
    y.abs() * 1e-9
  } else {
    3e-11 * (1. + y.abs())
  };
  assert!((x - y).abs() <= tol, "{x} vs {y}");
}

#[test]
fn three_equation_gls_matches_dense_r_reference_including_cross_equation_covariance() {
  let fit = fit_sur(&equations(), &rows()).unwrap();
  assert_eq!(fit.observation_count, 45);
  assert_eq!(
    fit.parameter_names(),
    [
      "y1__intercept",
      "y1__a",
      "y1__b",
      "y2__intercept",
      "y2__b",
      "y3__intercept",
      "y3__c3",
      "y3__a"
    ]
  );
  let expected = numbers(include_str!("fixtures/sureg/system_coef.csv"));
  assert_eq!(expected.len(), 8);
  let mut count = 0;
  for (i, b) in fit.coefficients.iter().enumerate() {
    let v = [
      b.value,
      b.standard_error.unwrap(),
      b.statistic.unwrap(),
      b.p_value.unwrap(),
      fit.lower[i],
      fit.upper[i],
    ];
    for (x, y) in v.iter().chain(&fit.covariance_matrix[i]).zip(&expected[i]) {
      check(*x, *y);
      count += 1;
    }
  }
  let diagnostics = numbers(include_str!("fixtures/sureg/system_equations.csv"));
  for (eq, expected) in fit.equations.iter().zip(&diagnostics) {
    for (x, y) in [eq.rmse, eq.r_squared, eq.chi2, eq.df as f64, eq.p_value]
      .iter()
      .zip(expected)
    {
      check(*x, *y);
      count += 1;
    }
  }
  for (matrix, csv) in [
    (
      &fit.residual_covariance,
      include_str!("fixtures/sureg/system_sigma.csv"),
    ),
    (
      &fit.residual_correlation,
      include_str!("fixtures/sureg/system_correlation.csv"),
    ),
  ] {
    for (v, w) in matrix.iter().flatten().zip(numbers(csv).iter().flatten()) {
      check(*v, *w);
      count += 1;
    }
  }
  let test = &numbers(include_str!("fixtures/sureg/system_tests.csv"))[0];
  let contrast = fit
    .lincom(&[0., 1., 0., 0., 0., 0., 0., -1.], 0., 95.)
    .unwrap();
  let restrictions = [1, 4, 7].map(|i| {
    let mut r = vec![0.; 8];
    r[i] = 1.;
    r
  });
  let joint = fit.test(&restrictions, &[0.; 3]).unwrap();
  assert_eq!(joint.degrees_of_freedom, 3);
  for (v, w) in [
    fit.observation_count as f64,
    fit.independence_chi2,
    fit.independence_df as f64,
    fit.independence_p_value,
    contrast.estimate,
    contrast.standard_error,
    contrast.p_value,
    joint.statistic,
    joint.p_value,
  ]
  .iter()
  .zip(test)
  {
    check(*v, *w);
    count += 1;
  }
  assert_eq!(count, 154);
}

#[test]
fn score_each_equation_at_its_own_complete_current_predictors() {
  let fit = fit_sur(&equations(), &rows()).unwrap();
  let source = numbers(include_str!("fixtures/sureg/sample.csv"));
  let reference = numbers(include_str!("fixtures/sureg/system_predictions.csv"));
  let mut count = 0;
  for (i, cols) in [vec![1, 2], vec![2], vec![3, 1]].iter().enumerate() {
    let score = fit.prediction(i, Some(95.)).unwrap();
    for (row, expected) in source.iter().zip(&reference) {
      let x = std::iter::once(1.)
        .chain(cols.iter().map(|&j| row[j]))
        .collect::<Vec<_>>();
      if x.iter().any(|v| v.is_nan()) {
        continue;
      }
      let pred = score.predict(&x).unwrap();
      let (lo, hi) = pred.interval.unwrap();
      for (x, y) in [pred.estimate, pred.standard_error, lo, hi]
        .iter()
        .zip(&expected[1 + 5 * i..])
      {
        check(*x, *y);
        count += 1;
      }
    }
  }
  assert_eq!(count, 564);
  assert!(fit.prediction(3, None).is_err());
  assert!(fit.prediction(0, Some(100.)).is_err());
}

#[test]
fn same_regressors_recover_ols_and_coefficient_units_follow_input_scale() {
  let eq = [equation("a", &["x"]), equation("b", &["x"])];
  let data = rows()
    .iter()
    .map(|r| vec![r[0], r[2], r[3], r[2]])
    .collect::<Vec<_>>();
  let fit = fit_sur(&eq, &data).unwrap();
  let mut scaled = data.clone();
  for (j, y) in [0, 2].iter().enumerate() {
    let mean = |k: usize| data.iter().map(|r| r[k]).sum::<f64>() / data.len() as f64;
    let (xbar, ybar) = (mean(1), mean(*y));
    let slope = data
      .iter()
      .map(|r| (r[1] - xbar) * (r[*y] - ybar))
      .sum::<f64>()
      / data.iter().map(|r| (r[1] - xbar).powi(2)).sum::<f64>();
    check(fit.coefficients[2 * j].value, ybar - xbar * slope);
    check(fit.coefficients[2 * j + 1].value, slope);
  }
  for row in &mut scaled {
    row[0] *= 1e12;
    row[1] *= 1e-12;
    row[3] *= 1e-12;
  }
  let after = fit_sur(&eq, &scaled).unwrap();
  let units = [1e12, 1e24, 1., 1e12];
  for (i, unit) in units.iter().enumerate() {
    check(
      after.coefficients[i].value / unit,
      fit.coefficients[i].value,
    );
    for (j, other) in units.iter().enumerate() {
      check(
        after.covariance_matrix[i][j] / unit / other,
        fit.covariance_matrix[i][j],
      );
    }
  }
  check(after.independence_chi2, fit.independence_chi2);
  let restrictions = [vec![0., 1., 0., 0.], vec![0., 0., 0., 1.]];
  let before = fit.test(&restrictions, &[0.; 2]).unwrap();
  let changed = after.test(&restrictions, &[0.; 2]).unwrap();
  check(changed.statistic, before.statistic);
  assert!(fit.test(&[vec![0.; 4]], &[0.]).is_err());
  assert!(fit.test(&restrictions, &[1.]).is_err());
}

#[test]
fn reject_collisions_rank_failure_singular_error_covariance_and_over_budget_systems() {
  let mut r = rows();
  let e = equations();
  assert!(fit_sur(&e, &r[..3]).is_err());
  assert!(validate_sur_design(&e, MAX_SUR_ROWS + 1).is_err());
  assert!(validate_sur_design(&e, MAX_SUR_ROWS).is_err());
  assert!(validate_sur_design(&e[..1], 45).is_err());
  for bad in [
    equation("y1", &["x"]),
    equation("x", &["X"]),
    equation("x", &[]),
    equation("x", &["a", "A"]),
    equation("x", &["intercept"]),
  ] {
    assert!(validate_sur_design(&[e[0].clone(), bad], 45).is_err());
  }
  let collision = [equation("x__y", &["z"]), equation("x", &["y__z"])];
  assert!(validate_sur_design(&collision, 45).is_err());
  r[0][0] = f64::NAN;
  assert!(fit_sur(&e, &r).is_err());
  r[0].pop();
  assert!(fit_sur(&e, &r).is_err());
  let eq = [equation("y1", &["x"]), equation("y2", &["x"])];
  for bad in [0, 1, 2] {
    let data = rows()
      .iter()
      .map(|r| match bad {
        0 => vec![r[0], 1., r[3], r[2]],
        1 => vec![r[0], r[1], 2. * r[0], r[1]],
        _ => vec![r[0], r[1], r[1] + 1., r[1]],
      })
      .collect::<Vec<_>>();
    assert!(fit_sur(&eq, &data).is_err());
  }
}
