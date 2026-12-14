use tabdat_stats::{
  DrDidEstimator::{Aipw, Ipw, Or},
  TreatmentObservation, TreatmentPanel, fit_drdid,
};

fn rows(csv: &str) -> Vec<Vec<f64>> {
  csv
    .lines()
    .skip(1)
    .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
    .collect()
}

fn panel() -> TreatmentPanel {
  let input = rows(include_str!("fixtures/drdid/pairs.csv"));
  // Interleave the two periods with all post values first and missing
  // post covariates. The unit order for resampling is first occurrence.
  let mut data = Vec::new();
  for post in [true, false] {
    for r in &input {
      data.push(TreatmentObservation {
        unit: r[0].to_string(),
        period: if post { 1995 } else { 1950 },
        treated: Some(r[1] == 1.),
        post: Some(post),
        outcome: Some(r[4 + usize::from(post)]),
        controls: vec![(!post).then_some(r[2]), (!post).then_some(r[3])],
      });
    }
  }
  TreatmentPanel {
    id_variable: "id".into(),
    time_variable: "time".into(),
    outcome: "y".into(),
    controls: vec!["x".into(), "w".into()],
    treatment_variable: "d".into(),
    post_variable: "post".into(),
    rows: data,
  }
}

fn check(a: f64, b: f64) {
  // R uses glm.fit and a numerical joint Jacobian. Allow for convergence,
  // finite differencing and 15-digit CSV, below report precision.
  assert!((a - b).abs() <= 2e-8 * (1. + b.abs()), "{a} != {b}");
}

#[test]
fn all_estimators_and_influences_match_r_joint_moments_and_paired_refits() {
  let data = panel();
  let diag = &rows(include_str!("fixtures/drdid/diagnostics.csv"))[0];
  let phi = rows(include_str!("fixtures/drdid/influences.csv"));
  let refits = rows(include_str!("fixtures/drdid/refits.csv"));
  assert_eq!((phi.len(), refits.len()), (144, 49));
  for (j, method) in [Or, Ipw, Aipw].into_iter().enumerate() {
    let s = include_str!("fixtures/drdid/reference.csv")
      .lines()
      .nth(j + 1)
      .unwrap();
    let line = s
      .split(',')
      .skip(1)
      .map(|s| s.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    let fit = fit_drdid(&data, method, false, None).unwrap();
    assert_eq!((fit.treated_units, fit.control_units), (69, 75));
    assert_eq!(fit.observation_count, 288);
    assert_eq!(fit.sample.retained_indices, (0..288).collect::<Vec<_>>());
    assert_eq!(fit.influence.len(), 144);
    for (v, reference) in fit.influence.iter().zip(&phi) {
      check(*v, reference[j]);
    }
    check(fit.influence.iter().sum::<f64>(), 0.);
    let a = &fit.analytic;
    assert_eq!(a, &fit.coefficients[0]);
    check(a.value, line[0]);
    check(a.standard_error, line[1]);
    check(a.confidence_lower.unwrap(), line[2]);
    check(a.confidence_upper.unwrap(), line[3]);
    check(a.p_value.unwrap() / line[4], 1.);
    if method == Or {
      assert!(fit.overlap.is_none());
    } else {
      let ps = fit.overlap.unwrap();
      for (observed, expected) in [
        ps.minimum,
        ps.maximum,
        ps.mean,
        ps.trimmed_controls as f64,
        ps.effective_controls,
        ps.largest_control_share,
        ps.control_weight_sum,
        fit.treated_units as f64,
      ]
      .iter()
      .zip(diag)
      {
        check(*observed, *expected);
      }
      assert!(!ps.extreme_scores);
    }
    let boot = fit_drdid(&data, method, true, Some((49, 1821))).unwrap();
    assert_eq!(a, &boot.analytic);
    let b = &boot.coefficients[0];
    check(b.value, line[0]);
    check(b.standard_error, line[5]);
    check(b.confidence_lower.unwrap(), line[6]);
    check(b.confidence_upper.unwrap(), line[7]);
    let draws = boot.bootstrap.unwrap();
    assert_eq!(
      (draws.replications, draws.seed, draws.estimates.len()),
      (49, 1821, 49)
    );
    check(draws.standard_deviation, line[8]);
    check(draws.mean, line[9]);
    for (value, expected) in draws.estimates.iter().zip(&refits) {
      check(*value, expected[j]);
    }
  }
}

#[test]
fn intercept_only_is_the_observed_difference_in_mean_changes() {
  let mut data = panel();
  data.controls.clear();
  for r in &mut data.rows {
    r.controls.clear();
  }
  let mut change = [vec![], vec![]];
  for (r, s) in data.rows[..144].iter().zip(&data.rows[144..]) {
    change[usize::from(r.treated.unwrap())].push(r.outcome.unwrap() - s.outcome.unwrap());
  }
  let avg = |g: &[f64]| g.iter().sum::<f64>() / g.len() as f64;
  let att = avg(&change[1]) - avg(&change[0]);
  let variance = change
    .iter()
    .map(|g| g.iter().map(|v| (v - avg(g)).powi(2)).sum::<f64>() / (g.len() as f64).powi(2))
    .sum::<f64>();
  for method in [Or, Ipw, Aipw] {
    let fit = fit_drdid(&data, method, true, None).unwrap();
    check(fit.analytic.value, att);
    check(fit.analytic.standard_error, variance.sqrt());
  }
}

#[test]
fn incomplete_pairs_drop_together_and_baseline_is_taken_by_time() {
  let mut data = panel();
  data.rows[144].controls[0] = None;
  data.rows[1].outcome = None;
  data.rows[146].post = None;
  data.rows[3].treated = None;
  data.rows.pop();
  let result = fit_drdid(&data, Aipw, false, None).unwrap();
  assert_eq!(
    (
      result.candidate_group_count,
      result.group_count,
      result.dropped_covariate_units
    ),
    (144, 139, 1)
  );
  assert_eq!(
    result.sample.retained_indices,
    (4..143).chain(148..287).collect::<Vec<_>>()
  );
  assert_eq!(result.sample.dropped_observations, 9);
  let mut reduced = panel();
  reduced
    .rows
    .retain(|r| (5..=143).contains(&r.unit.parse::<usize>().unwrap()));
  assert_eq!(
    fit_drdid(&reduced, Aipw, false, None).unwrap().analytic,
    result.analytic
  );
}

#[test]
fn paired_refits_are_deterministic_bounded_and_never_silently_discarded() {
  let mut data = panel();
  let draw = |seed| {
    fit_drdid(&data, Or, false, Some((12, seed)))
      .unwrap()
      .bootstrap
      .unwrap()
      .estimates
  };
  assert_eq!(draw(45), draw(45));
  assert_ne!(draw(45), draw(46));
  for count in [1, 5001] {
    assert!(fit_drdid(&data, Ipw, false, Some((count, 0))).is_err());
  }
  data.rows.retain(|r| r.unit.parse::<usize>().unwrap() <= 8);
  data.controls.clear();
  for r in &mut data.rows {
    r.controls.clear();
    r.treated = Some(r.unit.parse::<usize>().unwrap() <= 2);
  }
  assert!(fit_drdid(&data, Or, false, None).is_ok());
  let err = fit_drdid(&data, Or, false, Some((100, 0))).unwrap_err();
  assert!(err.to_string().contains("bootstrap refit"), "{err}");
  let mut large = panel();
  for k in 0..12 {
    large.controls.push(format!("x{k}"));
  }
  for r in &mut large.rows {
    r.controls.extend([r.controls[0]; 12]);
  }
  let err = fit_drdid(&large, Aipw, false, Some((5000, 0))).unwrap_err();
  assert!(err.to_string().contains("work limit"), "{err}");
}

#[test]
fn raw_panel_and_unidentified_nuisance_designs_are_rejected() {
  let mut data = panel();
  data.rows[0].outcome = None;
  data.rows[0].treated = Some(true);
  assert!(
    fit_drdid(&data, Aipw, false, None)
      .unwrap_err()
      .to_string()
      .contains("constant within")
  );
  let mut data = panel();
  data.rows[0].period += 1;
  assert!(
    fit_drdid(&data, Aipw, false, None)
      .unwrap_err()
      .to_string()
      .contains("two declared periods")
  );
  let mut data = panel();
  for row in &mut data.rows {
    row.controls[0] = row.treated.map(f64::from);
  }
  for method in [Or, Ipw, Aipw] {
    assert!(fit_drdid(&data, method, false, None).is_err());
  }
  let mut data = panel();
  for row in &mut data.rows {
    row.treated = Some(false);
  }
  assert!(
    fit_drdid(&data, Aipw, false, None)
      .unwrap_err()
      .to_string()
      .contains("each group")
  );
}

#[test]
fn trim_controls_only_and_do_not_report_an_exact_interval_for_zero_scale() {
  let mut data = panel();
  data.rows.clear();
  data.controls.truncate(1);
  // Two covariate strata have exact ML probabilities 1/2 and 399/400.
  for id in 0..420 {
    for post in [false, true] {
      data.rows.push(TreatmentObservation {
        unit: id.to_string(),
        period: i128::from(post),
        post: Some(post),
        treated: Some((10..20).contains(&id) || id > 20),
        controls: vec![Some(f64::from(id >= 20))],
        outcome: Some(if post && id == 20 { 1. } else { 0. }),
      });
    }
  }
  let fit = fit_drdid(&data, Ipw, false, None).unwrap();
  let ps = fit.overlap.unwrap();
  check(ps.maximum, 399. / 400.);
  assert_eq!(ps.trimmed_controls, 1);
  check(ps.control_weight_sum, 10.);
  check(ps.effective_controls, 10.);
  check(ps.largest_control_share, 0.1);
  check(fit.analytic.value, 0.);
  assert_eq!(fit.treated_units, 409);
  let mut data = panel();
  for r in &mut data.rows {
    r.outcome = Some(0.);
  }
  let fit = fit_drdid(&data, Aipw, false, Some((8, 12))).unwrap();
  for row in [&fit.analytic, &fit.coefficients[0]] {
    assert_eq!(row.standard_error, 0.);
    assert!(
      row.statistic.is_none()
        && row.p_value.is_none()
        && row.confidence_lower.is_none()
        && row.confidence_upper.is_none()
    );
  }
}
