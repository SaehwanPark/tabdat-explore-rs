use tabdat_stats::{DmlOptions, EstimationProblem, fit_linear_dml};

fn rows(s: &str) -> Vec<Vec<f64>> {
  s.lines()
    .skip(1)
    .map(|r| r.split(',').map(|v| v.parse().unwrap()).collect())
    .collect()
}

fn data() -> (EstimationProblem, Vec<f64>) {
  let input = rows(include_str!("fixtures/dml/input.csv"));
  let y = input.iter().map(|r| r[0]).collect();
  let d = input.iter().map(|r| r[1]).collect();
  let x = input.iter().map(|r| r[2..].to_vec()).collect();
  (
    EstimationProblem::new("y", vec!["x1".into(), "x2".into(), "x3".into()], y, x).unwrap(),
    d,
  )
}

fn check(a: f64, b: f64) {
  // Separate optimization stopping rules and t probability routines.
  // Much tighter than the display precision.
  assert!((a - b).abs() < 2e-9 * (1. + b.abs()), "{a} != {b}");
}

#[test]
fn held_out_folds_predictions_point_estimate_and_both_covariances_match_sklearn_and_statsmodels() {
  let (mut problem, d) = data();
  let reference = rows(include_str!("fixtures/dml/reference.csv"));
  assert_eq!(reference.len(), 4);
  for r in reference {
    let options = DmlOptions {
      seed: r[0] as u32,
      folds: r[1] as usize,
      alpha: r[2],
      robust: r[4] == 1.,
    };
    problem.include_intercept = r[3] == 1.;
    let fit = fit_linear_dml(&problem, "d", &d, &options).unwrap();
    assert_eq!(fit.observation_count, 137);
    assert_eq!(fit.df_residual, 136);
    assert_eq!(fit.diagnostics.len(), options.folds);
    assert_eq!(
      fit
        .diagnostics
        .iter()
        .map(|f| f.validation_count)
        .sum::<usize>(),
      137
    );
    assert_eq!(
      fit
        .diagnostics
        .iter()
        .map(|f| f.validation_treated)
        .sum::<usize>(),
      fit.count_treated
    );
    let held = if problem.include_intercept {
      include_str!("fixtures/dml/intercept.csv")
    } else {
      include_str!("fixtures/dml/origin.csv")
    };
    let held = rows(held);
    assert_eq!(held.len(), 137);
    for (i, v) in held.iter().enumerate() {
      assert_eq!(fit.assignment[i], v[0] as usize);
      check(fit.outcome_fit[i], v[1]);
      check(fit.treatment_fit[i], v[2]);
    }
    let b = &fit.coefficients[0];
    assert_eq!(b.name, "ATE");
    let actual = [
      b.value,
      b.standard_error.unwrap(),
      b.statistic.unwrap(),
      b.p_value.unwrap(),
      fit.lci.unwrap(),
      fit.uci.unwrap(),
      fit.outcome_rmse,
      fit.treatment_rmse,
      fit.raw_min,
      fit.raw_max,
      fit.raw_mean,
      fit.clipped_min,
      fit.clipped_max,
      fit.clipped_mean,
      fit.outside as f64,
    ];
    assert_eq!(actual.len() + 5, r.len());
    for (obs, expected) in actual.iter().zip(&r[5..]) {
      check(*obs, *expected);
    }
    assert!(fit.outside > 0);
    assert!(
      fit
        .diagnostics
        .iter()
        .all(|f| f.max_relative_kkt_error <= 1e-12)
    );
  }
}

#[test]
fn validation_rows_do_not_enter_either_training_fit_or_centering() {
  let (mut problem, mut d) = data();
  let opt = DmlOptions {
    alpha: 0.04,
    ..Default::default()
  };
  let a = fit_linear_dml(&problem, "d", &d, &opt).unwrap();
  assert_eq!(a, fit_linear_dml(&problem, "d", &d, &opt).unwrap());
  for (i, &f) in a.assignment.iter().enumerate() {
    if f == 1 {
      problem.response[i] += 50.;
      d[i] = 1. - d[i];
    }
  }
  let b = fit_linear_dml(&problem, "d", &d, &opt).unwrap();
  assert_ne!(a.outcome_fit, b.outcome_fit);
  assert_ne!(a.treatment_fit, b.treatment_fit);
  for (i, &f) in a.assignment.iter().enumerate() {
    if f == 1 {
      assert_eq!(a.outcome_fit[i], b.outcome_fit[i]);
      assert_eq!(a.treatment_fit[i], b.treatment_fit[i]);
    }
  }
}

#[test]
fn a_constant_or_redundant_control_and_intercept_only_fit_have_defined_solutions() {
  let (mut problem, d) = data();
  problem.predictor_names.push("constant".into());
  problem.predictor_names.push("alias".into());
  for row in &mut problem.design_matrix {
    row.extend([2., row[0]]);
  }
  let fit = fit_linear_dml(
    &problem,
    "d",
    &d,
    &DmlOptions {
      alpha: 1e6,
      ..Default::default()
    },
  )
  .unwrap();
  for f in &fit.diagnostics {
    assert_eq!((f.outcome_nonzero, f.treatment_nonzero), (0, 0));
    let mean = (fit.count_treated - f.validation_treated) as f64
      / (fit.observation_count - f.validation_count) as f64;
    for (i, &fold) in fit.assignment.iter().enumerate() {
      if fold == f.fold {
        check(fit.treatment_fit[i], mean);
      }
    }
  }
}

#[test]
fn invalid_domains_size_and_nearly_absorbed_treatment_fail_explicitly() {
  let (mut problem, d) = data();
  let opt = DmlOptions::default();
  for folds in [0, 1, 138] {
    assert!(fit_linear_dml(&problem, "d", &d, &DmlOptions { folds, ..opt }).is_err());
  }
  for alpha in [0., f64::NAN, f64::INFINITY] {
    assert!(fit_linear_dml(&problem, "d", &d, &DmlOptions { alpha, ..opt }).is_err());
  }
  assert!(fit_linear_dml(&problem, "y", &d, &opt).is_err());
  assert!(fit_linear_dml(&problem, "d", &[1.; 137], &opt).is_err());
  assert!(fit_linear_dml(&problem, "d", &d[1..], &opt).is_err());
  let mut invalid = d.clone();
  invalid[0] = 0.5;
  assert!(fit_linear_dml(&problem, "d", &invalid, &opt).is_err());
  for (row, &v) in problem.design_matrix.iter_mut().zip(&d) {
    row[0] = v;
  }
  let fail = fit_linear_dml(&problem, "d", &d, &DmlOptions { alpha: 1e-9, ..opt }).unwrap_err();
  assert!(fail.to_string().contains("near zero"), "{fail}");
  for i in 3..128 {
    problem.predictor_names.push(format!("c{i}"));
  }
  for r in &mut problem.design_matrix {
    r.resize(128, 0.);
  }
  let fail = fit_linear_dml(&problem, "d", &d, &DmlOptions { folds: 137, ..opt }).unwrap_err();
  assert!(fail.to_string().contains("work limit"), "{fail}");
}

#[test]
fn single_arm_training_is_flagged_and_constant_outcomes_have_no_test() {
  let (mut problem, mut d) = data();
  d.fill(0.);
  d[0] = 1.;
  problem.response.fill(0.);
  let fit = fit_linear_dml(&problem, "d", &d, &DmlOptions::default()).unwrap();
  assert_eq!(fit.one_arm_training_folds, 1);
  assert_eq!(fit.treatment_fit[0], 0.);
  let b = &fit.coefficients[0];
  assert_eq!(b.value, 0.);
  assert_eq!(b.standard_error, Some(0.));
  assert_eq!(
    (b.statistic, b.p_value, fit.lci, fit.uci),
    (None, None, None, None)
  );
}
