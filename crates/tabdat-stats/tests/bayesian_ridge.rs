use tabdat_stats::{EstimationProblem, EstimationSample, fit_bayesian_ridge};

fn sample(tag: &str) -> EstimationProblem {
  let mut input = include_str!("fixtures/bayesian_ridge/inputs.csv").lines();
  let header = input.next().unwrap().split(',').collect::<Vec<_>>();
  let columns: &[usize] = match tag {
    "dependent" => &[1, 2, 3, 6, 7],
    "wide" => &[1, 2, 3, 4, 5, 6, 7],
    _ => &[1, 2, 3],
  };
  let rows = if tag == "wide" { 6 } else { 16 };
  let mut y = Vec::new();
  let mut x = Vec::new();
  for line in input.take(rows) {
    let fields = line
      .split(',')
      .map(|v| v.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    y.push(fields[0]);
    x.push(columns.iter().map(|j| fields[*j]).collect::<Vec<_>>());
  }
  let names = columns
    .iter()
    .map(|j| header[*j].to_owned())
    .collect::<Vec<_>>();
  EstimationProblem::new("y", names, y, x)
    .unwrap()
    .with_sample(EstimationSample::all_retained(rows))
    .with_intercept(tag != "no_intercept")
}

#[test]
fn evidence_steps_and_conditional_slope_posterior_match_independent_cholesky_solves() {
  let mut checked = 0;
  for (tag, reference) in [
    (
      "default",
      include_str!("fixtures/bayesian_ridge/default_ref.csv"),
    ),
    (
      "strict",
      include_str!("fixtures/bayesian_ridge/strict_ref.csv"),
    ),
    (
      "no_intercept",
      include_str!("fixtures/bayesian_ridge/no_intercept_ref.csv"),
    ),
    (
      "one_step",
      include_str!("fixtures/bayesian_ridge/one_step_ref.csv"),
    ),
    (
      "dependent",
      include_str!("fixtures/bayesian_ridge/dependent_ref.csv"),
    ),
    ("wide", include_str!("fixtures/bayesian_ridge/wide_ref.csv")),
  ] {
    let problem = sample(tag);
    let limit = if tag == "one_step" { 1 } else { 300 };
    let tol = if tag == "strict" { 1e-10 } else { 0.001 };
    let fit = fit_bayesian_ridge(&problem, limit, tol).unwrap();
    assert_eq!(fit.sample, problem.sample);
    assert_eq!(fit.predictors, problem.predictor_names);
    assert_eq!(fit.coefficients.len(), problem.parameter_count());
    assert_eq!(fit.converged, tag != "one_step");
    assert_eq!(
      fit.converged,
      fit.last_slope_change.is_some_and(|v| v < tol)
    );
    let offset = usize::from(problem.include_intercept);
    for (j, post) in fit.posterior.iter().enumerate() {
      let point = &fit.coefficients[j + offset];
      assert_eq!(post.name, problem.predictor_names[j]);
      assert_eq!(post.mean, point.value);
      assert_eq!(point.name, post.name);
      assert_eq!(
        (point.standard_error, point.statistic, point.p_value),
        (None, None, None)
      );
    }
    for line in reference.lines().skip(1) {
      let (key, value) = line.split_once(',').unwrap();
      let expected: f64 = value.parse().unwrap();
      let mut parts = key.split('/');
      let field = parts.next().unwrap();
      let mut index = || parts.next().unwrap().parse::<usize>().unwrap() - 1;
      let actual = match field {
        "n" => fit.observation_count as f64,
        "iterations" => fit.n_iter as f64,
        "converged" => f64::from(fit.converged),
        "alpha" => fit.alpha,
        "lambda" => fit.lambda_,
        "effective_parameters" => fit.effective_slope_parameters,
        "rss" => fit.residual_sum_of_squares,
        "r_squared" => fit.r_squared.unwrap(),
        "intercept" => {
          if problem.include_intercept {
            fit.coefficients[0].value
          } else {
            0.
          }
        }
        "slope" => fit.posterior[index()].mean,
        "cov" => fit.posterior_covariance[index()][index()],
        "sd" => fit.posterior[index()].sd,
        "lower" => fit.posterior[index()].lower,
        "upper" => fit.posterior[index()].upper,
        _ => panic!("{key}"),
      };
      // Different matrix decompositions and normal quantiles. Exact counts.
      let bound = if matches!(field, "n" | "iterations" | "converged") {
        0.
      } else {
        1e-10 * (1. + expected.abs())
      };
      assert!(
        (actual - expected).abs() <= bound,
        "{tag} {key} {actual} vs {expected}"
      );
      checked += 1;
    }
  }
  assert_eq!(checked, 260);
}

#[test]
fn unpenalized_offset_is_fixed_and_constant_columns_retain_prior_uncertainty() {
  let mut p = sample("dependent");
  let base = fit_bayesian_ridge(&p, 300, 1e-10).unwrap();
  assert_eq!(base.posterior[4].mean, 0.);
  assert!((base.posterior_covariance[4][4] - 1. / base.lambda_).abs() < 1e-12);
  assert!((base.posterior[3].mean - 2. * base.posterior[0].mean).abs() < 1e-11);
  p.response.fill(7.);
  let exact = fit_bayesian_ridge(&p, 300, 0.001).unwrap();
  assert_eq!(exact.coefficients[0].value, 7.);
  assert_eq!(exact.r_squared, Some(1.));
  assert!(exact.posterior.iter().all(|b| b.mean == 0. && b.sd > 0.));
  let mut single = sample("default");
  for r in &mut single.design_matrix {
    r.fill(3.);
  }
  let null = fit_bayesian_ridge(&single, 300, 0.001).unwrap();
  assert_eq!(null.effective_slope_parameters, 0.);
  assert!(null.r_squared.unwrap().abs() < 1e-12);
}

#[test]
fn no_unbounded_iterations_invalid_samples_or_silent_covariance_substitutions() {
  let valid = sample("default");
  for (maxit, tol) in [
    (0, 1.),
    (10_001, 1.),
    (300, 0.),
    (300, -1.),
    (1, f64::INFINITY),
    (10, f64::NAN),
  ] {
    assert!(fit_bayesian_ridge(&valid, maxit, tol).is_err());
  }
  for k in 0..8 {
    let mut p = valid.clone();
    match k {
      0 => p.weights = Some(vec![1.; 16]),
      1 => p.sample.as_mut().unwrap().cluster_groups = Some(vec!["x".into(); 16]),
      2 => p.predictor_names[0] = "z".into(),
      3 => p.predictor_names[0] = "y".into(),
      4 => p.predictor_names[0] = "intercept".into(),
      5 => p.design_matrix[0][0] = f64::MAX,
      6 => p.response[0] = 1e300,
      _ => p = EstimationProblem::new("y", vec!["x".into()], vec![1.], vec![vec![1.]]).unwrap(),
    }
    assert!(fit_bayesian_ridge(&p, 300, 0.001).is_err(), "{k}");
  }
}

#[test]
fn extreme_scales_fail_instead_of_silently_returning_prior_only_slopes() {
  // N = 4. The nonzero column has norm 2*s after scaling. Above the
  // Jacobi floor the orthogonal design has a closed-form posterior.
  let fit = |s: f64| {
    let p = EstimationProblem::new(
      "y",
      vec!["a".into(), "b".into()],
      vec![3., 1., -1., -3.],
      vec![vec![1., s], vec![1., -s], vec![-1., s], vec![-1., -s]],
    )
    .unwrap();
    fit_bayesian_ridge(&p, 300, 1e-9)
  };
  for s in [1e-300, f64::EPSILON, 2. * f64::EPSILON] {
    assert!(fit(s).unwrap_err().to_string().contains("predictor scale"));
  }
  let s = 4. * f64::EPSILON;
  let ok = fit(s).unwrap();
  let slope = ok.alpha * 4. * s / (ok.lambda_ + ok.alpha * 4. * s * s);
  assert!((ok.posterior[1].mean / slope - 1.).abs() < 1e-12);
  let mut p = sample("default");
  for row in &mut p.design_matrix {
    row[0] *= 1e150;
    row[1] *= 1e-250;
  }
  assert!(fit_bayesian_ridge(&p, 300, 1e-9).is_err());
}
