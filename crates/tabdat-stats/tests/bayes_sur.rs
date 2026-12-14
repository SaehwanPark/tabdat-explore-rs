use tabdat_stats::{
  BayesMcmcOptions, BayesMcmcResult, BayesPrior, BayesianSurOptions, BayesianSurRow,
  EstimationSample, SurEquation, fit_bayes_sur, sample_bayesian_sur,
};

fn equations() -> [SurEquation; 2] {
  [("y1", "a"), ("y2", "b")].map(|(y, x)| SurEquation {
    outcome: y.into(),
    predictors: vec![x.into()],
  })
}

fn data() -> (Vec<Vec<f64>>, EstimationSample) {
  let mut retained = Vec::new();
  let mut rows = Vec::new();
  for (i, line) in include_str!("fixtures/sureg/sample.csv")
    .lines()
    .skip(1)
    .enumerate()
  {
    let fields = line.split(',').collect::<Vec<_>>();
    if let Ok(row) = [4, 1, 5, 2]
      .map(|j| fields[j].parse::<f64>())
      .into_iter()
      .collect::<Result<Vec<_>, _>>()
    {
      rows.push(row);
      retained.push(i);
    }
  }
  (
    rows,
    EstimationSample::new(retained, 48, 2, None, None).unwrap(),
  )
}

fn options() -> BayesMcmcOptions {
  BayesMcmcOptions {
    seed: 10101,
    burnin: 17,
    draws: 60,
    chains: 2,
    thin: 2,
    priors: vec![],
  }
}

fn fit() -> BayesMcmcResult {
  let (rows, sample) = data();
  fit_bayes_sur(&equations(), &rows, sample, &options()).unwrap()
}

#[test]
fn first_chain_matches_the_chapter_sampler_and_thins_after_burnin() {
  let result = fit();
  let (rows, sample) = data();
  assert_eq!(result.sample, Some(sample));
  let raw = rows
    .iter()
    .map(|r| BayesianSurRow {
      y1: r[0],
      x1: r[1],
      y2: r[2],
      x2: r[3],
    })
    .collect::<Vec<_>>();
  let native = sample_bayesian_sur(
    &raw,
    BayesianSurOptions {
      prior_variance: 10.,
      burn: 17,
      retained: 120,
      seed: 10101,
    },
  )
  .unwrap();
  assert_eq!(result.samples.len(), 2);
  assert_eq!(result.samples[0].len(), 60);
  assert_ne!(result.samples[0], result.samples[1]);
  for (draw, reference) in result.samples[0]
    .iter()
    .zip(native.iter().skip(1).step_by(2))
  {
    assert_eq!(draw, reference);
  }
  assert_eq!(
    result
      .estimates
      .iter()
      .map(|e| e.name.as_str())
      .collect::<Vec<_>>(),
    [
      "y1__intercept",
      "y1__a",
      "y2__intercept",
      "y2__b",
      "sigma11",
      "sigma12",
      "sigma22"
    ]
  );
  assert!(result.diagnostics.iter().all(|d| d.r_hat.is_some()));
  assert_eq!(result, fit());
}

#[test]
fn paired_innovations_survive_separate_requests_and_missing_other_predictors() {
  let mut fit = fit();
  let first = fit.sur_predictive_draws(3, 0, 1.).unwrap();
  let second = fit.sur_predictive_draws(3, 1, 2.).unwrap();
  assert_ne!(first, fit.sur_predictive_draws(4, 0, 1.).unwrap());
  assert_eq!(first, fit.sur_predictive_draws(3, 0, 1.).unwrap());
  assert_eq!(
    fit.sur_summary(4, 0, 1., false, Some(90.)).unwrap(),
    fit.sur_summary(3, 0, 1., false, Some(90.)).unwrap()
  );
  assert_eq!(first.len(), 120);
  assert_eq!(second.len(), 120);
  // Keep both marginal variances fixed at 1 but change cross-covariance.
  for d in fit.samples.iter_mut().flatten() {
    d[4..].copy_from_slice(&[1., 0., 1.]);
  }
  let u = fit.sur_predictive_draws(3, 0, 1.).unwrap();
  let v = fit.sur_predictive_draws(3, 1, 2.).unwrap();
  for d in fit.samples.iter_mut().flatten() {
    d[5] = -0.8;
  }
  let z = fit.sur_predictive_draws(3, 1, 2.).unwrap();
  for (i, d) in fit.samples.iter().flatten().enumerate() {
    let a = d[0] + d[1];
    let b = d[2] + 2. * d[3];
    assert!((z[i] - b - (-0.8 * (u[i] - a) + 0.6 * (v[i] - b))).abs() < 1e-12);
  }
  assert!(fit.sur_predictive_draws(1, 2, 1.).is_err());
  assert!(fit.sur_predictive_draws(1, 0, f64::NAN).is_err());
  assert!(fit.sur_summary(1, 1, 0., true, Some(100.)).is_err());
  fit.samples[0][0][5] = 1.;
  assert!(fit.sur_predictive_draws(1, 1, 1.).is_err());
}

#[test]
fn joint_contrast_preserves_dependence_and_uses_a_strict_tail() {
  let fit = fit();
  let r = fit
    .contrast("diff", &[0., 1., 0., -1., 0., 0., 0.], -1.)
    .unwrap();
  let values = fit
    .samples
    .iter()
    .flatten()
    .map(|d| d[1] - d[3] - 1.)
    .collect::<Vec<_>>();
  let mean = values.iter().sum::<f64>() / 120.;
  let sd = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 119.).sqrt();
  assert!((r.estimate.mean - mean).abs() < 1e-13);
  assert!((r.estimate.sd - sd).abs() < 1e-13);
  assert_eq!(
    r.probability_positive,
    values.iter().filter(|v| **v > 0.).count() as f64 / 120.
  );
  assert!(r.diagnostics.ess_bulk.unwrap() > 0.);
  assert!(fit.contrast("wrong", &[1.; 6], 0.).is_err());
  assert!(fit.contrast("bad", &[1.; 7], f64::INFINITY).is_err());
  assert!(fit.contrast("constant", &[0.; 7], 3.).is_err());
}

#[test]
fn ordered_sample_shared_prior_bounded_work_and_bad_inputs() {
  let (rows, sample) = data();
  let spec = equations();
  let mut opts = options();
  opts.priors = vec![(
    "coefficients".into(),
    BayesPrior::Normal { mean: 0., sd: 1. },
  )];
  opts.chains = 1;
  let out = fit_bayes_sur(&spec, &rows, sample.clone(), &opts).unwrap();
  assert_eq!(out.sur.as_ref().unwrap().prior_variance, 1.);
  assert!(out.priors.iter().all(|p| p.supplied));
  assert!(out.diagnostics.iter().all(|m| m.r_hat.is_none()));
  let invalid = |option: &BayesMcmcOptions| {
    assert!(fit_bayes_sur(&spec, &rows, sample.clone(), option).is_err())
  };
  for (draws, chains, burnin, thin) in [
    (19, 2, 8, 1),
    (20, 0, 8, 1),
    (20, 2, 10001, 1),
    (20, 2, 8, 0),
    (20, 9, 8, 1),
    (50_001, 2, 0, 1),
    (25_000, 3, 1000, 3),
    (100_000, 1, 0, 2),
    (usize::MAX, 1, 0, 2),
  ] {
    invalid(&BayesMcmcOptions {
      draws,
      chains,
      burnin,
      thin,
      ..options()
    });
  }
  for (name, mean, sd) in [
    ("a", 0., 1.),
    ("coefficients", 1., 1.),
    ("coefficients", 0., -1.),
    ("coefficients", 0., 1e-250),
    ("coefficients", 0., 1e250),
  ] {
    invalid(&BayesMcmcOptions {
      priors: vec![(name.into(), BayesPrior::Normal { mean, sd })],
      ..options()
    });
  }
  let mut bad = spec.clone();
  bad[0].predictors[0] = "y2".into();
  assert!(fit_bayes_sur(&bad, &rows, sample.clone(), &opts).is_err());
  let mut unordered = sample.clone();
  unordered.retained_indices.swap(0, 1);
  assert!(fit_bayes_sur(&spec, &rows, unordered, &opts).is_err());
  assert!(fit_bayes_sur(&spec, &rows[1..], sample.clone(), &opts).is_err());
  let mut bad = rows;
  bad[0].pop();
  assert!(fit_bayes_sur(&spec, &bad, sample.clone(), &opts).is_err());
  bad[0].push(f64::INFINITY);
  assert!(fit_bayes_sur(&spec, &bad, sample, &opts).is_err());
}
