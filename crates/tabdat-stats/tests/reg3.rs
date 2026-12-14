use tabdat_stats::{Reg3Spec, StatsError, SurEquation, fit_reg3};

fn eq(y: &str, x: &[&str]) -> SurEquation {
  SurEquation {
    outcome: y.into(),
    predictors: x.iter().map(|s| s.to_string()).collect(),
  }
}
fn spec(iterate: bool) -> Reg3Spec {
  Reg3Spec {
    equations: vec![
      eq("y", &["w", "a", "t"]),
      eq("w", &["y", "b"]),
      eq("h", &["c", "a"]),
    ],
    endogenous: vec!["t".into()],
    exogenous: vec!["z".into()],
    ireg3: iterate,
  }
}
fn numbers(s: &str) -> Vec<Vec<f64>> {
  s.lines()
    .skip(1)
    .map(|l| {
      l.split(',')
        .map(|x| x.parse().unwrap_or(f64::NAN))
        .collect()
    })
    .collect()
}
fn rows() -> Vec<Vec<f64>> {
  numbers(include_str!("fixtures/reg3/sample.csv"))
    .into_iter()
    .filter(|r| r.iter().all(|x| x.is_finite()))
    .map(|r| r[1..].to_vec())
    .collect()
}
fn check(x: f64, y: f64) {
  // Independent dense projections and successive QR solves differ in
  // reduction order. Also protect tiny nonzero tail probabilities.
  let tol = if y != 0. && y.abs() < 1e-7 {
    y.abs() * 1e-8
  } else {
    1e-10 * (1. + y.abs())
  };
  assert!((x - y).abs() <= tol, "{x} vs {y}");
}

macro_rules! fixture {
  ($iter:expr,$s:literal) => {
    if $iter {
      include_str!(concat!("fixtures/reg3/iterated_", $s, ".csv"))
    } else {
      include_str!(concat!("fixtures/reg3/single_", $s, ".csv"))
    }
  };
}

#[test]
fn single_and_iterated_structural_systems_match_independent_dense_block_gls() {
  let input = rows();
  assert_eq!(input.len(), 56);
  for iterate in [false, true] {
    let model = spec(iterate);
    let design = model.design(input.len()).unwrap();
    assert_eq!(design.columns, ["y", "w", "a", "t", "b", "h", "c", "z"]);
    assert_eq!(design.endogenous, ["y", "w", "h", "t"]);
    assert_eq!(design.instruments, ["a", "b", "c", "z"]);
    let result = fit_reg3(&model, &input).unwrap();
    let fit = &result.model;
    assert_eq!(fit.observation_count, 56);
    assert_eq!(
      fit.parameter_names(),
      [
        "y__intercept",
        "y__w",
        "y__a",
        "y__t",
        "w__intercept",
        "w__y",
        "w__b",
        "h__intercept",
        "h__c",
        "h__a"
      ]
    );
    let expected = numbers(fixture!(iterate, "coefficients"));
    let mut count = 0;
    for (i, b) in fit.coefficients.iter().enumerate() {
      let fields = [
        b.value,
        b.standard_error.unwrap(),
        b.statistic.unwrap(),
        b.p_value.unwrap(),
        fit.lower[i],
        fit.upper[i],
        result.two_stage_coefficients[i],
      ];
      for (&x, &y) in fields
        .iter()
        .chain(&fit.covariance_matrix[i])
        .zip(&expected[i])
      {
        check(x, y);
        count += 1;
      }
    }
    for (eq, r) in fit
      .equations
      .iter()
      .zip(numbers(fixture!(iterate, "equations")))
    {
      for (x, y) in [eq.rmse, eq.r_squared, eq.chi2, eq.df as f64, eq.p_value]
        .into_iter()
        .zip(r)
      {
        check(x, y);
        count += 1;
      }
    }
    for (v, r) in [
      (
        &result.initial_residual_covariance,
        fixture!(iterate, "initial"),
      ),
      (&result.residual_covariance, fixture!(iterate, "sigma")),
    ] {
      for (x, y) in v.iter().flatten().zip(numbers(r).iter().flatten()) {
        check(*x, *y);
        count += 1;
      }
    }
    assert_eq!(result.iteration.is_some(), iterate);
    if let Some(it) = &result.iteration {
      assert!(it.iterations > 1 && it.iterations <= 100);
      assert!(it.max_relative_step <= it.tolerance && it.max_covariance_change <= it.tolerance);
      assert_ne!(
        result.residual_covariance,
        result.initial_residual_covariance
      );
    } else {
      assert_eq!(
        result.residual_covariance,
        result.initial_residual_covariance
      );
    }
    let mut lines = fixture!(iterate, "stages").lines().skip(1);
    for (j, e) in result.first_stage.iter().enumerate() {
      assert_eq!(e.outcome, fit.equations[j].outcome);
      for diag in &e.diagnostics {
        let fields = lines.next().unwrap().split(',').collect::<Vec<_>>();
        assert_eq!(j + 1, fields[0].parse::<usize>().unwrap());
        assert_eq!(diag.endogenous, fields[1]);
        assert_eq!(diag.observation_count, 56);
        for (x, y) in [
          diag.numerator_df as f64,
          diag.denominator_df as f64,
          diag.partial_r_squared.unwrap(),
          diag.shea_partial_r_squared.unwrap(),
          diag.f_statistic.unwrap(),
          diag.p_value.unwrap(),
        ]
        .into_iter()
        .zip(&fields[2..])
        {
          check(x, y.parse().unwrap());
          count += 1;
        }
      }
    }
    assert!(lines.next().is_none());
    assert!(result.first_stage[2].diagnostics.is_empty());
    let contrast = fit
      .lincom(&[0., 1., 0., 0., 0., -1., 0., 0., 0., 0.], 0., 95.)
      .unwrap();
    let joint = fit
      .test(
        &[1, 5, 8].map(|j| {
          let mut r = vec![0.; 10];
          r[j] = 1.;
          r
        }),
        &[0.; 3],
      )
      .unwrap();
    assert_eq!(joint.degrees_of_freedom, 3);
    for (v, r) in [
      fit.observation_count as f64,
      contrast.estimate,
      contrast.standard_error,
      contrast.p_value,
      joint.statistic,
      joint.p_value,
    ]
    .iter()
    .zip(&numbers(fixture!(iterate, "tests"))[0])
    {
      check(*v, *r);
      count += 1;
    }
    assert_eq!(count, 227);
  }
}

#[test]
fn changing_units_preserves_system_weights_and_structural_predictions() {
  let model = spec(true);
  let base = rows();
  for (a, b, c) in [(1e9, 1e-6, 1e-10), (1e65, 1e-65, 1e-180)] {
    let mut data = base.clone();
    for r in &mut data {
      r[0] *= a;
      r[1] *= b;
      r[7] *= c;
    }
    let before = fit_reg3(&model, &base).unwrap();
    let scaled = fit_reg3(&model, &data).unwrap();
    let units = [a, a / b, a, a, b, b / a, b, 1., 1., 1.];
    for (i, &u) in units.iter().enumerate() {
      check(
        scaled.model.coefficients[i].value / u,
        before.model.coefficients[i].value,
      );
      for (j, &w) in units.iter().enumerate() {
        check(
          scaled.model.covariance_matrix[i][j] / u / w,
          before.model.covariance_matrix[i][j],
        );
      }
    }
    let point = scaled.model.prediction(0, Some(95.)).unwrap();
    let r = &data[0];
    let p = point.predict(&[1., r[1], r[2], r[3]]).unwrap();
    let expected = &numbers(fixture!(true, "predictions"))[0];
    check(p.estimate / a, expected[2]);
    check(p.standard_error / a, expected[3]);
  }
}

#[test]
fn require_identified_equations_common_roles_full_rank_and_finite_input() {
  let model = spec(false);
  let mut data = rows();
  assert!(fit_reg3(&model, &data[..5]).is_err());
  let mut wrong = model.clone();
  wrong.equations.truncate(2);
  wrong.exogenous.clear();
  assert!(matches!(
    wrong.design(0),
    Err(StatsError::Underidentified { .. })
  ));
  for bad in ["w", "t", "not_here", "Y"] {
    let mut wrong = model.clone();
    wrong.endogenous.push(bad.into());
    assert!(wrong.design(0).is_err(), "{bad}");
  }
  for bad in ["a", "Y", "z", ""] {
    let mut wrong = model.clone();
    wrong.exogenous.push(bad.into());
    assert!(wrong.design(0).is_err(), "{bad}");
  }
  let mut wide = model.clone();
  wide.exogenous.extend((0..27).map(|j| format!("z{j}")));
  assert!(wide.design(56).is_ok());
  assert!(wide.design(50000).is_err());
  wide.exogenous.push("extra".into());
  assert!(wide.design(0).is_err());
  data[0][0] = f64::NAN;
  assert!(fit_reg3(&model, &data).is_err());
  data[0].pop();
  assert!(fit_reg3(&model, &data).is_err());
  for column in [1, 7] {
    let mut data = rows();
    for r in &mut data {
      r[column] = 2. * r[2];
    }
    assert!(fit_reg3(&model, &data).is_err());
  }
}

#[test]
fn a_perfectly_projected_predictor_has_no_f_reference() {
  let mut data = rows();
  for r in &mut data {
    r[3] = r[4] - 0.5 * r[7];
  }
  let fit = fit_reg3(&spec(false), &data).unwrap();
  let d = &fit.first_stage[0].diagnostics[1];
  assert_eq!(d.endogenous, "t");
  assert_eq!(d.partial_r_squared, Some(1.));
  assert_eq!((d.f_statistic, d.p_value), (None, None));
  assert!(fit.first_stage[0].diagnostics[0].f_statistic.is_some());
}
