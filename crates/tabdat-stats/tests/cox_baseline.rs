use tabdat_stats::{
  CoxBaselineCurve, CoxOptions, CoxPredictionKind::*, CoxProblem, cox_predict_row, fit_cox,
  fit_cox_with_kp,
};

fn sample() -> CoxProblem {
  CoxProblem {
    time_variable: "t".into(),
    failure_variable: "d".into(),
    predictor_names: vec![],
    time: vec![2., 5., 3., 1., 2., 1., 3., 5., 4., 1., 7., 7.],
    events: vec![1., 1., 0., 1., 1., 1., 0., 0., 1., 0., 1., 1.],
    design_matrix: vec![vec![]; 12],
    sample: None,
  }
}

fn close(x: f64, y: f64) {
  // CSV has 15 significant digits. Allow log-domain accumulation, the independent
  // product-limit root and R's normal quantile for the transformed endpoints.
  assert!(
    (x - y).abs() <= 2e-13 * (1.0 + y.abs()),
    "{x:.17} vs {y:.17}"
  );
}

#[test]
fn ties_censor_only_times_and_terminal_failure_match_survfit() {
  let fit = fit_cox_with_kp(&sample(), &CoxOptions::default()).unwrap();
  let curves = [CumulativeHazard, Survival, KpSurvival]
    .map(|kind| (kind, CoxBaselineCurve::new(&fit, kind, 90.).unwrap()));
  let mut checks = 0;
  for line in include_str!("fixtures/cox_baseline/baseline.csv")
    .lines()
    .skip(1)
  {
    let x: Vec<Option<f64>> = line
      .split(',')
      .map(|s| (s != "NA").then(|| s.parse().unwrap()))
      .collect();
    let t = x[0].unwrap();
    let jump = cox_predict_row(&fit, &[], Some(t), HazardJump).unwrap();
    close(jump, x[3].unwrap());
    checks += 1;
    let (references, tail) = x[4..].as_chunks::<4>();
    assert_eq!(references.len(), curves.len());
    assert!(tail.is_empty());
    for ((kind, curve), expected) in curves.iter().zip(references) {
      let row = curve.at(t).unwrap();
      assert_eq!(
        row.value,
        cox_predict_row(&fit, &[], Some(t), *kind).unwrap()
      );
      for (actual, reference) in [Some(row.value), row.standard_error, row.lower, row.upper]
        .into_iter()
        .zip(expected)
      {
        assert_eq!(actual.is_some(), reference.is_some());
        if let Some(value) = actual {
          close(value, reference.unwrap());
        }
        checks += 1;
      }
    }
  }
  assert_eq!(checks, 78);
}

#[test]
fn steps_hold_between_failures_but_jumps_do_not_and_uncertainty_respects_level() {
  let fit = fit_cox_with_kp(&sample(), &CoxOptions::default()).unwrap();
  for kind in [CumulativeHazard, Survival, KpSurvival] {
    let a = CoxBaselineCurve::new(&fit, kind, 95.).unwrap();
    let b = CoxBaselineCurve::new(&fit, kind, 99.99999999999999).unwrap();
    let start = a.at(0.).unwrap();
    assert_eq!(start.standard_error, Some(0.));
    assert_eq!(
      (start.lower, start.upper),
      (Some(start.value), Some(start.value))
    );
    assert_eq!(a.at(0.9).unwrap(), start);
    assert_eq!(a.at(2.).unwrap(), a.at(3.9).unwrap());
    assert_eq!(a.at(7.).unwrap(), a.at(200.).unwrap());
    let narrow = a.at(2.).unwrap();
    let wide = b.at(2.).unwrap();
    assert!(wide.lower < narrow.lower && narrow.upper < wide.upper);
    assert_eq!(narrow.standard_error, wide.standard_error);
    for t in [-1., f64::NAN, f64::INFINITY] {
      assert!(a.at(t).is_err());
    }
  }
  for t in [0., 0.5, 1.5, 3., 6., 100.] {
    assert_eq!(cox_predict_row(&fit, &[], Some(t), HazardJump).unwrap(), 0.);
  }
}

#[test]
fn adjusted_jumps_are_centered_breslow_increments_and_uncertainty_is_restricted() {
  let mut p = sample();
  let fit = fit_cox(&p, &CoxOptions::default()).unwrap();
  for kind in [Xb, HazardJump, KpSurvival] {
    assert!(CoxBaselineCurve::new(&fit, kind, 95.).is_err());
  }
  for level in [0., f64::MIN_POSITIVE, 100., f64::NAN] {
    assert!(CoxBaselineCurve::new(&fit, Survival, level).is_err());
  }
  let robust = fit_cox(
    &p,
    &CoxOptions {
      robust: true,
      ..Default::default()
    },
  )
  .unwrap();
  assert!(CoxBaselineCurve::new(&robust, Survival, 95.).is_err());
  p.predictor_names.push("x".into());
  p.design_matrix = (0..12).map(|i| vec![i as f64]).collect();
  let adjusted = fit_cox_with_kp(&p, &CoxOptions::default()).unwrap();
  assert!(CoxBaselineCurve::new(&adjusted, CumulativeHazard, 95.).is_err());
  for x in [-2., 5.5, 10.] {
    let at = |time, kind| cox_predict_row(&adjusted, &[x], Some(time), kind).unwrap();
    for knot in &adjusted.baseline {
      close(
        at(knot.time, HazardJump),
        at(knot.time, CumulativeHazard) - at(knot.time - 0.5, CumulativeHazard),
      );
    }
    assert_eq!(at(3., HazardJump), 0.);
  }
}
