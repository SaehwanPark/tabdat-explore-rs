use tabdat_stats::{
  EstimationProblem, EstimationSample, ExponentialPredictionKind::*,
  exponential_predict_row as predict, fit_exponential,
};
fn sample() -> (EstimationProblem, Vec<f64>, Vec<String>) {
  let mut time = Vec::new();
  let mut events = Vec::new();
  let mut design = Vec::new();
  let mut groups = Vec::new();
  for l in include_str!("fixtures/exponential/input.csv")
    .lines()
    .skip(1)
  {
    let x = l.split(',').collect::<Vec<_>>();
    time.push(x[0].parse().unwrap());
    events.push(x[1].parse().unwrap());
    design.push(vec![x[2].parse().unwrap(), x[3].parse().unwrap()]);
    groups.push(x[4].to_string());
  }
  (
    EstimationProblem::new("t", vec!["x".into(), "z".into()], time, design).unwrap(),
    events,
    groups,
  )
}
fn close(x: f64, y: f64) {
  assert!((x - y).abs() <= 2e-9 * (1. + y.abs()), "{x} vs {y}");
}
#[test]
fn all_inference_modes_and_both_designs_match_survreg_and_direct_scores() {
  let (p, d, groups) = sample();
  for (constant, csv) in [
    (true, include_str!("fixtures/exponential/intercept.csv")),
    (false, include_str!("fixtures/exponential/noconstant.csv")),
  ] {
    let v = csv
      .lines()
      .skip(1)
      .map(|l| l.split_once(',').unwrap().1.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    let k = 2 + usize::from(constant);
    let start = k + 3 * k * k;
    assert_eq!(v.len(), start + 10);
    for (i, (robust, cluster, correction)) in [
      (false, None, 1.),
      (true, None, 72. / 71.),
      (false, Some("site"), 12. / 11.),
    ]
    .into_iter()
    .enumerate()
    {
      let mut problem = p.clone().with_intercept(constant);
      let mut sample = EstimationSample::all_retained(72);
      if cluster.is_some() {
        sample.cluster_groups = Some(groups.clone());
      }
      problem = problem.with_sample(sample);
      let r = fit_exponential(&problem, "event", &d, robust, cluster).unwrap();
      assert_eq!(r.failure_count, d.iter().filter(|&&v| v == 1.).count());
      assert_eq!(r.observation_count, 72);
      assert_eq!(r.robust, i > 0);
      assert_eq!(
        r.cluster.as_ref().map(|g| g.group_count),
        cluster.map(|_| 12)
      );
      assert_eq!(r.sample, problem.sample);
      close(r.covariance_correction, correction);
      let cov = &v[k + i * k * k..][..k * k];
      for (a, c) in r.coefficients.iter().enumerate() {
        close(c.value, v[a]);
        close(c.standard_error, cov[a * k + a].sqrt());
        close(c.statistic.unwrap(), v[a] / cov[a * k + a].sqrt());
        for b in 0..k {
          close(r.covariance_matrix[a][b], cov[a * k + b]);
        }
      }
      close(r.log_likelihood, v[start]);
      close(r.normalized_log_likelihood, v[start + 1]);
      close(r.null_log_likelihood, v[start + 2]);
      close(r.null_normalized_log_likelihood, v[start + 3]);
      close(r.likelihood_ratio, v[start + 4]);
      assert_eq!(r.likelihood_ratio_df, 2);
      assert_eq!(r.omnibus_wald.degrees_of_freedom, 2);
      assert!(r.omnibus_wald.statistic.unwrap() > 0.);
      if i == 0 {
        close(r.likelihood_ratio_p_value.unwrap() / v[start + 5], 1.);
      } else {
        assert!(r.likelihood_ratio_p_value.is_none());
      }
      for (j, (kind, fit)) in [
        (Xb, r.fitted_xb[0]),
        (Hazard, r.fitted_hazard[0]),
        (CumulativeHazard, r.fitted_cumulative_hazard[0]),
        (Survival, r.fitted_survival[0]),
      ]
      .into_iter()
      .enumerate()
      {
        close(fit, v[start + 6 + j]);
        close(
          predict(&r, &p.design_matrix[0], Some(p.response[0]), kind).unwrap(),
          fit,
        );
      }
    }
  }
}
#[test]
fn hand_rate_time_units_and_intercept_only_null() {
  let p = EstimationProblem::new("t", vec![], vec![1., 2., 3., 4.], vec![vec![]; 4]).unwrap();
  let d = [0., 1., 0., 1.];
  let r = fit_exponential(&p, "d", &d, false, None).unwrap();
  close(r.coefficients[0].value, 0.2f64.ln());
  close(r.covariance_matrix[0][0], 0.5);
  close(r.log_likelihood, 2. * 0.2f64.ln() - 2.);
  close(r.normalized_log_likelihood, r.log_likelihood + 8f64.ln());
  assert_eq!(r.likelihood_ratio_df, 0);
  assert_eq!(r.likelihood_ratio_p_value, None);
  assert_eq!(r.omnibus_wald.statistic, None);
  let mut days = p;
  for t in &mut days.response {
    *t *= 14.;
  }
  let b = fit_exponential(&days, "d", &d, false, None).unwrap();
  close(
    b.coefficients[0].value,
    r.coefficients[0].value - 14f64.ln(),
  );
  close(b.log_likelihood, r.log_likelihood - 2. * 14f64.ln());
  close(b.normalized_log_likelihood, r.normalized_log_likelihood);
  close(b.fitted_survival[1], r.fitted_survival[1]);
}
#[test]
fn zero_time_and_extreme_hazards_respect_the_requested_scale() {
  let (p, d, _) = sample();
  let mut r = fit_exponential(&p, "event", &d, false, None).unwrap();
  let x = &[0., 0.];
  assert!(predict(&r, x, None, Hazard).unwrap() > 0.);
  assert_eq!(predict(&r, x, Some(0.), Survival).unwrap(), 1.);
  assert_eq!(predict(&r, x, Some(0.), CumulativeHazard).unwrap(), 0.);
  for t in [None, Some(-1.), Some(f64::INFINITY), Some(f64::NAN)] {
    assert!(predict(&r, x, t, Survival).is_err());
  }
  assert!(predict(&r, &[1.], None, Xb).is_err());
  assert!(predict(&r, &[1., f64::NAN], None, Xb).is_err());
  r.coefficients[0].value = 740.;
  assert!(predict(&r, x, None, Hazard).is_err());
  close(
    predict(&r, x, Some(1e-80), CumulativeHazard).unwrap(),
    (740. + 1e-80f64.ln()).exp(),
  );
  assert_eq!(predict(&r, x, Some(1.), Survival).unwrap(), 0.);
  r.coefficients[0].value = -1000.;
  assert!(predict(&r, x, None, Hazard).is_err());
  assert_eq!(predict(&r, x, Some(1.), Survival).unwrap(), 1.);
}
#[test]
fn bad_support_unidentified_design_and_invalid_samples_fail() {
  let (p, d, g) = sample();
  for events in [
    vec![0.; 72],
    vec![1.; 71],
    vec![1.01; 72],
    vec![f64::NAN; 72],
  ] {
    assert!(fit_exponential(&p, "event", &events, false, None).is_err());
  }
  let mut bad = p.clone();
  bad.response[1] = 0.;
  assert!(fit_exponential(&bad, "event", &d, false, None).is_err());
  let mut rank = p.clone();
  for r in &mut rank.design_matrix {
    r[1] = r[0];
  }
  assert!(fit_exponential(&rank, "event", &d, false, None).is_err());
  assert!(fit_exponential(&p, "event", &d, false, Some("site")).is_err());
  let mut sample = EstimationSample::all_retained(72);
  sample.cluster_groups = Some(g);
  assert!(
    fit_exponential(
      &p.clone().with_sample(sample.clone()),
      "event",
      &d,
      true,
      Some("site")
    )
    .is_err()
  );
  sample.cluster_groups = None;
  sample.retained_indices[0] = 1;
  assert!(fit_exponential(&p.clone().with_sample(sample), "event", &d, false, None).is_err());
  assert!(
    fit_exponential(
      &p.clone().with_weights(vec![1.; 72]),
      "event",
      &d,
      false,
      None
    )
    .is_err()
  );
  let boundary = EstimationProblem::new(
    "t",
    vec!["x".into()],
    vec![1.; 6],
    vec![vec![0.], vec![0.], vec![0.], vec![1.], vec![1.], vec![1.]],
  )
  .unwrap();
  assert!(fit_exponential(&boundary, "d", &[1., 0., 1., 0., 0., 0.], true, None).is_err());
}
