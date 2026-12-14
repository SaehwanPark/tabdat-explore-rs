use tabdat_stats::{
  ControlFunctionCovariance::{Cluster, Homoskedastic, Robust},
  EstimationSample, InstrumentalVariablesProblem, fit_control_function,
};

fn values(line: &str) -> Vec<f64> {
  line.split(',').map(|s| s.parse().unwrap()).collect()
}

fn sample(include_intercept: bool, clustered: bool) -> InstrumentalVariablesProblem {
  let rows: Vec<_> = include_str!("fixtures/control_function/inputs.csv")
    .lines()
    .skip(1)
    .map(values)
    .collect();
  let mut sample = EstimationSample::all_retained(rows.len());
  if clustered {
    sample.cluster_groups = Some(rows.iter().map(|r| r[5].to_string()).collect());
  }
  InstrumentalVariablesProblem {
    outcome: "y".into(),
    exogenous_names: vec!["w".into()],
    endogenous_names: vec!["x".into()],
    instrument_names: vec!["z".into(), "q".into()],
    response: rows.iter().map(|r| r[0]).collect(),
    exogenous: rows.iter().map(|r| vec![r[1]]).collect(),
    endogenous: rows.iter().map(|r| vec![r[2]]).collect(),
    instruments: rows.iter().map(|r| r[3..5].to_vec()).collect(),
    include_intercept,
    sample: Some(sample),
  }
}

fn check(x: f64, y: f64) {
  // QR and a finite difference Jacobian with two step sizes use different
  // summation orders. Preserve relative accuracy even in the small p tails.
  let tolerance = if y.abs() < 1e-7 {
    1e-8 * y.abs() + 1e-100
  } else {
    1e-11 * (1.0 + y.abs())
  };
  assert!((x - y).abs() <= tolerance, "{x} vs {y}");
}

#[test]
fn cfregress_stacked_inference_and_predictions_match_independent_r() {
  let mut stats = 0;
  let mut forecasts = 0;
  for (intercept, reference, prediction) in [
    (
      true,
      include_str!("fixtures/control_function/included_ref.csv"),
      include_str!("fixtures/control_function/included_pred.csv"),
    ),
    (
      false,
      include_str!("fixtures/control_function/origin_ref.csv"),
      include_str!("fixtures/control_function/origin_pred.csv"),
    ),
  ] {
    for (index, mode) in [Homoskedastic, Robust, Cluster("id")]
      .into_iter()
      .enumerate()
    {
      let p = sample(intercept, index == 2);
      let fit = fit_control_function(&p, mode).unwrap();
      assert_eq!(fit.sample, p.sample);
      assert_eq!(fit.observation_count, 120);
      assert_eq!(fit.robust, index == 1);
      assert_eq!(
        fit.cluster.as_ref().map(|c| c.group_count),
        (index == 2).then_some(24)
      );
      assert_eq!(
        fit.covariance_multiplier,
        [1.0, 120. / 119., 24. / 23.][index]
      );
      let mut actual = vec![fit.first_stage_r_squared.unwrap(), fit.r_squared.unwrap()];
      for b in fit.first_stage_coefficients.iter().chain(&fit.coefficients) {
        actual.extend([
          b.value,
          b.standard_error,
          b.statistic.unwrap(),
          b.p_value.unwrap(),
          b.confidence_lower.unwrap(),
          b.confidence_upper.unwrap(),
        ]);
      }
      actual.extend(fit.covariance_matrix.iter().flatten());
      let expected: Vec<_> = reference
        .lines()
        .skip(1)
        .map(|line| values(line)[index])
        .collect();
      assert_eq!(actual.len(), expected.len());
      for (x, y) in actual.into_iter().zip(expected) {
        check(x, y);
        stats += 1;
      }
      assert_eq!(prediction.lines().count() - 1, p.response.len());
      for (i, line) in prediction.lines().skip(1).enumerate() {
        let expected = values(line);
        let xb = fit
          .predict(&p.exogenous[i], p.endogenous[i][0], &p.instruments[i])
          .unwrap();
        check(xb, expected[0]);
        check(p.response[i] - xb, expected[1]);
        forecasts += 2;
      }
    }
  }
  assert_eq!((stats, forecasts), (564, 1440));
}

#[test]
fn cfregress_uses_positions_and_respects_changes_in_units() {
  let mut p = sample(true, false);
  let original = fit_control_function(&p, Robust).unwrap();
  p.exogenous_names[0] = "cf_residual".into();
  p.instrument_names[0] = "intercept".into();
  for row in &mut p.endogenous {
    row[0] *= 1e-9;
  }
  for row in &mut p.instruments {
    row[0] *= 1e10;
  }
  let fit = fit_control_function(&p, Robust).unwrap();
  assert_eq!(
    fit.covariance_parameter_names,
    [
      "first:intercept_2",
      "first:cf_residual",
      "first:intercept",
      "first:q",
      "main:intercept_2",
      "main:cf_residual",
      "main:x",
      "main:cf_residual_2"
    ]
  );
  let scales = [1e-9, 1e-9, 1e-19, 1e-9, 1.0, 1.0, 1e9, 1e9];
  for (i, row) in fit.covariance_matrix.iter().enumerate() {
    for (j, v) in row.iter().enumerate() {
      check(v / scales[i] / scales[j], original.covariance_matrix[i][j]);
    }
  }
  check(
    fit.predict(&[0.3], 3e-9, &[2e10, 1.]).unwrap(),
    original.predict(&[0.3], 3., &[2., 1.]).unwrap(),
  );
  assert!(fit.predict(&[], 0., &[2., 1.]).is_err());
  assert!(fit.predict(&[0.], 0., &[f64::NAN, 1.]).is_err());
}

#[test]
fn cfregress_rejects_nonidentified_designs_and_bad_samples() {
  let base = sample(true, false);
  let mut p = base.clone();
  p.instrument_names[0] = "w".into();
  assert!(fit_control_function(&p, Homoskedastic).is_err());
  p = base.clone();
  for z in &mut p.instruments {
    z[1] = z[0];
  }
  assert!(fit_control_function(&p, Homoskedastic).is_err());
  p = base.clone();
  for (z, x) in p.instruments.iter().zip(&mut p.endogenous) {
    x[0] = z[0];
  }
  assert!(fit_control_function(&p, Robust).is_err());
  p = base.clone();
  for (i, ((z, w), x)) in p
    .instruments
    .iter_mut()
    .zip(&mut p.exogenous)
    .zip(&mut p.endogenous)
    .enumerate()
  {
    z[0] = (i % 2) as f64;
    z[1] = ((i / 2) % 2) as f64;
    w[0] = ((i / 4) % 3) as f64;
    x[0] = ((i / 12) % 2) as f64;
  }
  assert!(fit_control_function(&p, Homoskedastic).is_err());
  p = base.clone();
  p.sample.as_mut().unwrap().retained_indices[1] = 0;
  assert!(fit_control_function(&p, Robust).is_err());
  assert!(fit_control_function(&base, Cluster("id")).is_err());
  p = sample(true, true);
  assert!(fit_control_function(&p, Robust).is_err());
  p.sample.as_mut().unwrap().cluster_groups = Some(vec!["only".into(); 120]);
  assert!(fit_control_function(&p, Cluster("id")).is_err());
  p.sample
    .as_mut()
    .unwrap()
    .cluster_groups
    .as_mut()
    .unwrap()
    .pop();
  assert!(fit_control_function(&p, Cluster("id")).is_err());
  p = base;
  p.response.truncate(4);
  p.exogenous.truncate(4);
  p.endogenous.truncate(4);
  p.instruments.truncate(4);
  p.sample = None;
  assert!(fit_control_function(&p, Homoskedastic).is_err());
}
