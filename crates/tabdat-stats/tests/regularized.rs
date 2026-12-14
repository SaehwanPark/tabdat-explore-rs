use std::collections::BTreeMap;
use tabdat_stats::{
  EstimationProblem, EstimationSample, RegularizedEstimator::*, RegularizedResult, fit_regularized,
};

fn data() -> EstimationProblem {
  let mut x = Vec::new();
  let mut y = Vec::new();
  for row in include_str!("fixtures/bayesian_ridge/inputs.csv")
    .lines()
    .skip(1)
  {
    let cells = row
      .split(',')
      .take(4)
      .map(|s| s.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    y.push(cells[0]);
    x.push(cells[1..].to_vec());
  }
  EstimationProblem::new("y", vec!["x".into(), "z".into(), "w".into()], y, x)
    .unwrap()
    .with_sample(EstimationSample::all_retained(16))
}

fn values(r: &RegularizedResult) -> BTreeMap<String, f64> {
  let mut v = BTreeMap::from([
    ("n".into(), r.observation_count as f64),
    ("alpha".into(), r.alpha),
    ("l1".into(), r.l1_penalty),
    ("l2".into(), r.l2_penalty),
    ("objective".into(), r.penalized_objective),
    ("selected".into(), r.selected_predictors.len() as f64),
    (
      "screen_intercept".into(),
      r.penalized_intercept.unwrap_or(0.),
    ),
    ("rss".into(), r.rss),
    ("r_squared".into(), r.r_squared.unwrap()),
  ]);
  for (name, slope) in r.predictors.iter().zip(&r.penalized_slopes) {
    v.insert(format!("screen_{name}"), *slope);
  }
  if let Some(cov) = &r.covariance_matrix {
    v.insert("df".into(), r.residual_df.unwrap() as f64);
    v.insert("root_mse".into(), r.root_mse.unwrap());
    v.insert("adjusted".into(), r.adjusted_r_squared.unwrap());
    for c in &r.coefficients {
      for (name, value) in [
        ("coef", c.value),
        ("se", c.standard_error.unwrap()),
        ("t", c.statistic.unwrap()),
        ("p", c.p_value.unwrap()),
      ] {
        v.insert(format!("{name}_{}", c.name), value);
      }
    }
    for (i, val) in cov.iter().flatten().enumerate() {
      v.insert(format!("V{}", i + 1), *val);
    }
  }
  v
}

#[test]
fn independent_split_problem_and_lm_fit_check_screen_coefficients_df_and_covariance() {
  macro_rules! fixture {
    ($name:literal) => {
      include_str!(concat!("fixtures/regularized/", $name, ".csv"))
    };
  }
  let mut checked = 0;
  for (kind, alpha, ratio, constant, robust, reference) in [
    (Lasso, 0.55, None, true, false, fixture!("lasso")),
    (Ridge, 2.5, None, true, false, fixture!("ridge")),
    (
      Elasticnet,
      0.35,
      Some(0.6),
      true,
      false,
      fixture!("elastic"),
    ),
    (
      Elasticnet,
      0.35,
      Some(0.6),
      false,
      false,
      fixture!("origin"),
    ),
    (Postlasso, 0.55, None, true, false, fixture!("refit")),
    (Postlasso, 0.55, None, true, true, fixture!("hc1")),
    (Postlasso, 0.55, None, false, true, fixture!("bare")),
    (Postlasso, 1000., None, true, false, fixture!("empty")),
  ] {
    let input = data().with_intercept(constant);
    let fit = fit_regularized(&input, kind, alpha, ratio, robust).unwrap();
    assert_eq!(fit.sample, input.sample);
    assert_eq!(fit.include_intercept, constant);
    assert_eq!(
      fit.coefficients.len(),
      fit.prediction_names().len() + usize::from(constant)
    );
    assert_eq!(
      fit.covariance.as_deref(),
      (kind == Postlasso).then_some(if robust { "robust" } else { "nonrobust" })
    );
    if kind != Ridge {
      assert!(fit.kkt_error.unwrap() <= 1e-12);
    }
    if kind != Postlasso {
      assert!(
        fit
          .coefficients
          .iter()
          .all(|c| c.standard_error.is_none() && c.p_value.is_none())
      );
    }
    let mut actual = values(&fit);
    for line in reference.lines().skip(1) {
      let (key, value) = line.split_once(',').unwrap();
      let expected = value.parse::<f64>().unwrap();
      let a = actual
        .remove(key)
        .unwrap_or_else(|| panic!("missing {key}"));
      let tol = if key.starts_with("p_") { 1e-12 } else { 2e-10 };
      assert!(
        (a - expected).abs() <= tol * expected.abs().max(1.),
        "{kind:?} {key}: {a} vs {expected}"
      );
      checked += 1;
    }
    assert!(actual.is_empty());
  }
  assert_eq!(checked, 176);
}

#[test]
fn elastic_net_endpoints_use_lasso_or_ridge_scaled_by_n() {
  let input = data();
  for (ratio, model, weight) in [(0., Ridge, 16.), (1., Lasso, 1.)] {
    let pure = fit_regularized(&input, model, 0.35 * weight, None, false).unwrap();
    let mix = fit_regularized(&input, Elasticnet, 0.35, Some(ratio), false).unwrap();
    assert_eq!(mix.coefficients, pure.coefficients);
    assert_eq!(mix.penalized_objective, pure.penalized_objective);
    assert_eq!(mix.r_squared, pure.r_squared);
  }
}

#[test]
fn collinear_and_constant_columns_do_not_require_unpenalized_ols_rank() {
  let mut d = data();
  for row in &mut d.design_matrix {
    row[1] = row[0];
    row[2] = 5.;
  }
  let r = fit_regularized(&d, Ridge, 0.5, None, false).unwrap();
  assert!((r.penalized_slopes[0] - r.penalized_slopes[1]).abs() < 1e-12);
  assert_eq!(r.penalized_slopes[2], 0.);
  let l = fit_regularized(&d, Lasso, 0.55, None, false).unwrap();
  assert_eq!(l.selected_predictors, ["x"]);
  let e = fit_regularized(&d, Elasticnet, 0.8, Some(0.5), false).unwrap();
  assert!((e.penalized_slopes[0] - e.penalized_slopes[1]).abs() < 1e-10);
  d.response.fill(2.);
  for model in [Lasso, Ridge] {
    let fit = fit_regularized(&d, model, 0.1, None, false).unwrap();
    assert_eq!(fit.r_squared, None);
    assert_eq!(fit.penalized_intercept, Some(2.));
    assert_eq!(fit.penalized_slopes, [0.; 3]);
  }
}

#[test]
fn inadmissible_penalties_bad_names_and_unidentified_refits_fail() {
  let d = data();
  for a in [0., -1., f64::NAN, f64::INFINITY] {
    assert!(fit_regularized(&d, Lasso, a, None, false).is_err());
  }
  for r in [None, Some(-0.1), Some(1.1), Some(f64::NAN)] {
    assert!(fit_regularized(&d, Elasticnet, 1., r, false).is_err());
  }
  assert!(fit_regularized(&d, Ridge, 1., Some(0.), false).is_err());
  assert!(fit_regularized(&d, Lasso, 1., None, true).is_err());
  let origin = d.clone().with_intercept(false);
  assert!(fit_regularized(&origin, Postlasso, 1000., None, false).is_err());
  let mut bad = d.clone();
  bad.predictor_names[2] = "x".into();
  assert!(fit_regularized(&bad, Ridge, 1., None, false).is_err());
  let weighted = d.with_weights(vec![1.; 16]);
  assert!(fit_regularized(&weighted, Lasso, 1., None, false).is_err());
  let tiny = EstimationProblem::new(
    "y",
    vec!["x".into()],
    vec![1., 2.],
    vec![vec![0.], vec![1.]],
  )
  .unwrap();
  assert!(fit_regularized(&tiny, Postlasso, 0.1, None, false).is_err());
}
