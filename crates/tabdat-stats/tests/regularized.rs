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

mod cv {
  use super::{data, values};
  use tabdat_stats::{CvEstimator::*, EstimationProblem, fit_regularized_cv};

  #[test]
  fn independent_folds_grid_selection_and_full_refit() {
    macro_rules! fixtures {
      ($name:literal) => {
        (
          include_str!(concat!("fixtures/regularized_cv/", $name, ".csv")),
          include_str!(concat!("fixtures/regularized_cv/", $name, "_fit.csv")),
        )
      };
    }
    let mut scores = 0;
    let mut fitted = 0;
    for (kind, ratios, constant, (grid, refit)) in [
      (Cvlasso, &[][..], true, fixtures!("lasso")),
      (Cvridge, &[], true, fixtures!("ridge")),
      (Cvelasticnet, &[0., 0.5, 1.], true, fixtures!("elastic")),
      (Cvelasticnet, &[0.9, 0., 0.2], false, fixtures!("origin")),
    ] {
      let input = data().with_intercept(constant);
      let result = fit_regularized_cv(&input, kind, 5, ratios).unwrap();
      assert_eq!(result.seed, 42);
      assert_eq!(result.fold_sizes, [4, 3, 3, 3, 3]);
      assert_eq!(result.estimator, kind);
      assert_eq!(result.fit.sample, input.sample);
      assert_eq!(result.fit.include_intercept, constant);
      assert_eq!(result.grid.len(), grid.lines().count() - 1);
      for (i, (row, line)) in result.grid.iter().zip(grid.lines().skip(1)).enumerate() {
        let mut cols = line.split(',');
        assert_eq!(row.alpha, cols.next().unwrap().parse::<f64>().unwrap());
        let ratio = cols.next().unwrap();
        assert_eq!(
          row.l1_ratio,
          (ratio != "NA").then(|| ratio.parse().unwrap())
        );
        assert_eq!(row.fold_mse.len(), 5);
        for &value in row.fold_mse.iter().chain([&row.mean_mse]) {
          let expected = cols.next().unwrap().parse::<f64>().unwrap();
          // Allow the 1e-12 scaled KKT residual to propagate through
          // squared predictions. The nearest competing means differ by >1e-6.
          assert!(
            (value - expected).abs() <= 2e-10 * expected.abs().max(1.),
            "{kind:?} {i}: {value} vs {expected}"
          );
          scores += 1;
        }
        assert_eq!(
          cols.next(),
          Some(if i == result.selected_index { "1" } else { "0" })
        );
        assert!(cols.next().is_none());
      }
      let best = &result.grid[result.selected_index];
      assert_eq!(result.fit.alpha, best.alpha);
      assert_eq!(result.fit.l1_ratio, best.l1_ratio);
      let mut actual = values(&result.fit);
      for line in refit.lines().skip(1) {
        let (key, number) = line.split_once(',').unwrap();
        let expected = number.parse::<f64>().unwrap();
        let value = actual.remove(key).unwrap();
        assert!(
          (value - expected).abs() <= 2e-10 * expected.abs().max(1.),
          "{key} {value} vs {expected}"
        );
        fitted += 1;
      }
      assert!(actual.is_empty());
    }
    assert_eq!((scores, fitted), (384, 48));
  }

  #[test]
  fn repeated_and_tied_candidates_keep_user_order_and_first_minimum() {
    let mut d = data();
    d.response.fill(4.);
    let fit = fit_regularized_cv(&d, Cvelasticnet, 16, &[0.8, 0.1, 0.8, 0.]).unwrap();
    assert_eq!(fit.grid.len(), 32);
    assert!(fit.grid.iter().all(|r| r.mean_mse == 0.));
    assert_eq!(fit.selected_index, 0);
    assert_eq!(fit.fit.alpha, 0.0001);
    assert_eq!(fit.fit.l1_ratio, Some(0.8));
    assert_eq!(fit.fit.r_squared, None);
    assert_eq!(fit.fit.penalized_intercept, Some(4.));
    assert_eq!(
      fit,
      fit_regularized_cv(&d, Cvelasticnet, 16, &[0.8, 0.1, 0.8, 0.]).unwrap()
    );
  }

  #[test]
  fn validation_outcomes_and_outliers_never_enter_training_moments() {
    let mut input = data();
    let mut outlier = input.clone();
    // First validation block includes row 6. Changing it cannot train
    // the first fold, regardless of the new validation error.
    for i in [6, 15, 11, 10] {
      input.response[i] = 0.;
      outlier.response[i] = 0.;
    }
    outlier.response[6] = 1_000.;
    for kind in [Cvlasso, Cvridge] {
      let a = fit_regularized_cv(&input, kind, 5, &[]).unwrap();
      let b = fit_regularized_cv(&outlier, kind, 5, &[]).unwrap();
      for (r, t) in a.grid.iter().zip(&b.grid) {
        let mut train = input.clone();
        train.response.clear();
        train.design_matrix.clear();
        for i in 0..16 {
          if ![6, 15, 11, 10].contains(&i) {
            train.response.push(input.response[i]);
            train.design_matrix.push(input.design_matrix[i].clone());
          }
        }
        train.sample = None;
        let x = &input.design_matrix[6];
        let fit =
          tabdat_stats::fit_regularized(&train, a.fit.estimator, r.alpha, None, false).unwrap();
        let expected = fit.penalized_intercept.unwrap()
          + x
            .iter()
            .zip(fit.penalized_slopes)
            .map(|(x, b)| x * b)
            .sum::<f64>();
        let actual = (1_000_000. - 4. * (t.fold_mse[0] - r.fold_mse[0])) / 2000.;
        assert!((actual - expected).abs() < 1e-9);
      }
    }
  }

  #[test]
  fn reject_malformed_grids_nonfinite_errors_and_infeasible_work() {
    let mut d = data();
    for k in [0, 1, 17, 21, usize::MAX] {
      assert!(fit_regularized_cv(&d, Cvridge, k, &[]).is_err());
    }
    for ratios in [
      &[][..],
      &[-0.1],
      &[1.1],
      &[f64::NAN],
      &[0.5; 17],
      &[f64::from_bits(1)],
    ] {
      assert!(fit_regularized_cv(&d, Cvelasticnet, 5, ratios).is_err());
    }
    assert!(fit_regularized_cv(&d, Cvlasso, 5, &[1.]).is_err());
    d.response[6] = 1e190;
    assert!(fit_regularized_cv(&d, Cvlasso, 5, &[]).is_err());
    let large = EstimationProblem::new(
      "y",
      (1..=64).map(|i| format!("x{i}")).collect(),
      vec![0.; 2000],
      vec![vec![0.; 64]; 2000],
    )
    .unwrap();
    assert!(
      fit_regularized_cv(&large, Cvridge, 20, &[])
        .unwrap_err()
        .to_string()
        .contains("work limit")
    );
  }
}
