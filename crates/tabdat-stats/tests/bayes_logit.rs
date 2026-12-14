use tabdat_stats::{
  BayesMcmcOptions,
  BayesPrior::{Normal, Uniform},
  EstimationProblem, fit_bayes_logit,
};

fn inputs(multiple: bool, intercept: bool) -> EstimationProblem {
  let mut y = Vec::new();
  let mut x = Vec::new();
  let names = if multiple {
    vec!["x".into(), "z".into()]
  } else {
    vec!["x".into()]
  };
  for line in include_str!("fixtures/bayesian_ridge/inputs.csv")
    .lines()
    .skip(1)
  {
    let fields = line
      .split(',')
      .map(|v| v.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    y.push(fields[4]);
    x.push(fields[1..=names.len()].to_vec());
  }
  EstimationProblem::new("u", names, y, x)
    .unwrap()
    .with_intercept(intercept)
}

fn config() -> BayesMcmcOptions {
  BayesMcmcOptions {
    burnin: 300,
    draws: 2000,
    chains: 4,
    thin: 1,
    seed: 2026,
    priors: vec![],
  }
}

fn numbers(line: &str) -> Vec<f64> {
  line.split(',').map(|v| v.parse::<f64>().unwrap()).collect()
}

#[test]
fn logit_normal_bounded_and_separated_posteriors_match_quadrature() {
  let mut checks = 0;
  for line in include_str!("fixtures/bayes_mcmc/logit.csv").lines() {
    let (case, data) = line.split_once(',').unwrap();
    let target = numbers(data);
    let mut problem = inputs(false, case != "bounded");
    let mut options = config();
    match case {
      "default" => {}
      "custom" => {
        options.priors = vec![
          ("intercept".into(), Normal { mean: 1., sd: 0.45 }),
          (
            "x".into(),
            Uniform {
              lower: -0.15,
              upper: 0.45,
            },
          ),
        ]
      }
      "bounded" => {
        options.priors = vec![(
          "x".into(),
          Uniform {
            lower: -0.6,
            upper: 0.4,
          },
        )]
      }
      "separated" => {
        problem.response = problem
          .design_matrix
          .iter()
          .map(|x| if x[0] > 0. { 1. } else { 0. })
          .collect()
      }
      _ => panic!("unexpected fixture"),
    }
    let fit = fit_bayes_logit(&problem, &options).unwrap();
    let p = problem.parameter_count();
    assert_eq!(fit.estimates.len(), p);
    assert_eq!(fit.command_name, "logit");
    assert_eq!(fit.sigma_prior_scale, None);
    let n = (fit.chains * fit.draws) as f64;
    let mut size = n;
    for (j, (b, d)) in fit.estimates.iter().zip(&fit.diagnostics).enumerate() {
      let r = &target[4 * j..];
      assert!(d.r_hat.unwrap() < 1.02, "{case} {d:?}");
      size = size.min(d.ess_bulk.unwrap()).min(d.ess_tail.unwrap());
      assert!(size > 250., "{case} {d:?}");
      assert!(
        (b.mean - r[0]).abs() < 6. * d.mcse_mean.unwrap(),
        "{case} {b:?}"
      );
      assert!(
        (b.sd - r[1]).abs() < 7. * d.mcse_sd.unwrap(),
        "{case} {b:?}"
      );
      // Compare mass at independently integrated equal-tail limits. This
      // avoids assuming a normal density for a bounded or skew posterior.
      for (q, t) in [(0.025, r[2]), (0.975, r[3])] {
        let cdf = fit
          .samples
          .iter()
          .flatten()
          .filter(|row| row[j] <= t)
          .count() as f64
          / n;
        assert!(
          (q - cdf).abs() < 6. * (0.025 * 0.975 / d.ess_tail.unwrap()).sqrt(),
          "{case} {j} {cdf} vs {q}"
        );
      }
      checks += 4;
    }
    if p == 2 {
      let cov = fit
        .samples
        .iter()
        .flatten()
        .map(|row| (row[0] - fit.estimates[0].mean) * (row[1] - fit.estimates[1].mean))
        .sum::<f64>()
        / (n - 1.);
      assert!((cov - target[8]).abs() < 9. * target[1] * target[5] / size.sqrt());
      checks += 1;
    }
    let expected = &target[p * 4 + 1..];
    assert_eq!(expected.len(), problem.observation_count());
    for (i, (x, &probability)) in problem.design_matrix.iter().zip(expected).enumerate() {
      let b = fit.probability_summary(x, Some(95.)).unwrap();
      let (l, h) = b.interval.unwrap();
      assert!(l >= 0. && h <= 1. && l <= h);
      assert!(
        (b.mean - probability).abs() <= 6. * b.std / size.sqrt() + 1e-6,
        "{case} {x:?} {b:?} vs {probability}"
      );
      let y = fit.predictive_summary(i, x, None).unwrap();
      assert!((y.mean - probability).abs() < 7. * (probability * (1. - probability) / size).sqrt());
      assert!((y.std.powi(2) - y.mean * (1. - y.mean)).abs() < 1e-14);
      checks += 3;
    }
  }
  assert_eq!(checks, 223);
}

#[test]
fn multivariate_logit_slice_recovers_joint_moments_in_input_units() {
  let expected = include_str!("fixtures/bayes_mcmc/logit_joint.csv")
    .lines()
    .map(numbers)
    .collect::<Vec<_>>();
  let fit = fit_bayes_logit(&inputs(true, true), &config()).unwrap();
  assert_eq!(fit.estimates.len(), 3);
  let size = fit
    .diagnostics
    .iter()
    .map(|d| d.ess_bulk.unwrap())
    .fold(8000., f64::min);
  assert!(size > 200.);
  for (j, b) in fit.estimates.iter().enumerate() {
    assert!((b.mean - expected[j][0]).abs() < 6. * b.mcse.unwrap());
    for (k, c) in fit.estimates.iter().enumerate() {
      let cov = fit
        .samples
        .iter()
        .flatten()
        .map(|v| (v[j] - b.mean) * (v[k] - c.mean))
        .sum::<f64>()
        / 7999.;
      let scale = (expected[j][1 + j] * expected[k][1 + k]).sqrt();
      assert!(
        (cov - expected[j][1 + k]).abs() < 9. * scale / size.sqrt(),
        "{j} {k}"
      );
    }
  }
}

#[test]
fn logit_replay_binary_response_single_outcome_and_invalid_inputs() {
  let mut problem = inputs(false, true);
  let mut opts = BayesMcmcOptions {
    burnin: 50,
    draws: 60,
    chains: 2,
    ..config()
  };
  let fit = fit_bayes_logit(&problem, &opts).unwrap();
  let ys = fit.predictive_draws(0, &[2.]).unwrap();
  assert!(ys.contains(&1.) && ys.contains(&0.));
  assert!(ys.iter().all(|v| *v == 0. || *v == 1.));
  assert_eq!(ys, fit.predictive_draws(0, &[2.]).unwrap());
  assert_ne!(ys, fit.predictive_draws(1, &[2.]).unwrap());
  assert_ne!(fit.samples[0], fit.samples[1]);
  opts.chains = 1;
  opts.draws = 30;
  opts.thin = 2;
  let thin = fit_bayes_logit(&problem, &opts).unwrap();
  assert_eq!(
    thin.samples[0],
    fit.samples[0]
      .iter()
      .skip(1)
      .step_by(2)
      .cloned()
      .collect::<Vec<_>>()
  );
  assert!(thin.diagnostics.iter().all(|d| d.r_hat.is_none()));
  assert!(thin.probability_summary(&[], None).is_err());
  assert!(thin.probability_summary(&[1.], Some(100.)).is_err());
  for y in [0., 1.] {
    problem.response.fill(y);
    let one = fit_bayes_logit(&problem, &opts).unwrap();
    assert_eq!(one.estimates[0].mean > 0., y == 1.);
  }
  for bad in [-1., 0.5, 1. + f64::EPSILON] {
    problem.response[0] = bad;
    assert!(fit_bayes_logit(&problem, &opts).is_err());
  }
  let large = EstimationProblem::new(
    "y",
    vec!["x".into()],
    (0..3000).map(|i| (i % 2) as f64).collect(),
    (0..3000).map(|i| vec![i as f64]).collect(),
  )
  .unwrap();
  assert!(
    fit_bayes_logit(&large, &config())
      .unwrap_err()
      .to_string()
      .contains("work")
  );
}
