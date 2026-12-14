use tabdat_stats::{
  BayesMcmcOptions,
  BayesPrior::{Normal, Uniform},
  EstimationProblem, EstimationSample, fit_bayes_gaussian,
};

fn problem(multiple: bool, intercept: bool) -> EstimationProblem {
  let mut y = vec![];
  let mut x = vec![];
  let names = if multiple {
    vec!["x".into(), "z".into(), "w".into()]
  } else {
    vec!["x".into()]
  };
  for line in include_str!("fixtures/bayesian_ridge/inputs.csv")
    .lines()
    .skip(1)
  {
    let row = line
      .split(',')
      .map(|v| v.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    y.push(row[0]);
    x.push(row[1..=names.len()].to_vec());
  }
  EstimationProblem::new("y", names, y, x)
    .unwrap()
    .with_intercept(intercept)
    .with_sample(EstimationSample::all_retained(16))
}

fn options() -> BayesMcmcOptions {
  BayesMcmcOptions {
    draws: 2000,
    chains: 4,
    burnin: 500,
    thin: 1,
    seed: 2025,
    priors: vec![],
  }
}

#[test]
fn gaussian_default_normal_and_truncated_slopes_match_integrated_posteriors() {
  let reference = include_str!("fixtures/bayes_mcmc/gaussian.csv");
  let mut checks = 0;
  for case in ["default", "custom", "bounded"] {
    let mut config = options();
    let intercept = case != "bounded";
    config.priors = match case {
      "custom" => vec![
        ("Intercept".into(), Normal { mean: 2., sd: 1. }),
        (
          "x".into(),
          Normal {
            mean: -1.,
            sd: 0.35,
          },
        ),
      ],
      "bounded" => vec![(
        "x".into(),
        Uniform {
          lower: 0.5,
          upper: 1.7,
        },
      )],
      _ => vec![],
    };
    let p = problem(false, intercept);
    let r = fit_bayes_gaussian(&p, &config).unwrap();
    assert_eq!(r.sample, p.sample);
    assert_eq!(r.samples.len(), 4);
    assert_eq!(r.estimates.len(), if intercept { 3 } else { 2 });
    let draws = r.predictive_draws(0, &[2.]).unwrap();
    assert_eq!(draws, r.predictive_draws(0, &[2.]).unwrap());
    assert_ne!(draws, r.predictive_draws(1, &[2.]).unwrap());
    assert_eq!(draws.len(), config.draws * config.chains);
    if intercept {
      let expected = reference
        .lines()
        .find(|l| l.starts_with(&format!("{case}_predictive,")))
        .unwrap()
        .split(',')
        .skip(1)
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
      let pred = r.predictive_summary(0, &[2.], Some(95.)).unwrap();
      let (lower, upper) = pred.interval.unwrap();
      assert!(lower < pred.mean && pred.mean < upper);
      // Use the smallest parameter ESS for the response simulation, which
      // adds independent observation noise. SD tolerance allows heavier tails.
      let ess = r
        .diagnostics
        .iter()
        .flat_map(|d| [d.ess_bulk.unwrap(), d.ess_tail.unwrap()])
        .fold(draws.len() as f64, f64::min);
      assert!((pred.mean - expected[0]).abs() < 6. * expected[1] / ess.sqrt());
      assert!((pred.std - expected[1]).abs() < 8. * expected[1] / ess.sqrt());
      for (q, t) in [(0.025, expected[2]), (0.975, expected[3])] {
        let cdf = draws.iter().filter(|v| **v <= t).count() as f64 / draws.len() as f64;
        assert!((cdf - q).abs() <= 6. * (0.025 * 0.975 / ess).sqrt());
      }
      checks += 4;
    }
    for chain in &r.samples {
      assert_eq!(chain.len(), config.draws);
      for draw in chain {
        assert_eq!(draw.len(), r.estimates.len());
        assert!(draw.last().unwrap() > &0.);
        if !intercept {
          assert!((0.5..=1.7).contains(&draw[0]));
        }
      }
    }
    for (j, (b, d)) in r.estimates.iter().zip(&r.diagnostics).enumerate() {
      let name = if b.name == "x" { "slope" } else { &b.name };
      let line = reference
        .lines()
        .find(|l| l.starts_with(&format!("{case}_{name},")))
        .unwrap();
      let expected = line
        .split(',')
        .skip(1)
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
      assert!(d.r_hat.unwrap() < 1.05, "{case} {name} {d:?}");
      assert!(d.ess_bulk.unwrap() > 250.);
      assert!(d.ess_tail.unwrap() > 250.);
      // Monte Carlo gates on the mean and SD. At each independent equal-tail
      // endpoint, compare the simulated CDF using the tail indicator ESS.
      assert!(
        (b.mean - expected[0]).abs() <= 6. * d.mcse_mean.unwrap(),
        "{case} {name}: {b:?}"
      );
      assert!(
        (b.sd - expected[1]).abs() <= 7. * d.mcse_sd.unwrap(),
        "{case} {name}: {b:?}"
      );
      for (q, t) in [(0.025, expected[2]), (0.975, expected[3])] {
        let cdf = r.samples.iter().flatten().filter(|row| row[j] <= t).count() as f64
          / (r.chains * r.draws) as f64;
        assert!(
          (cdf - q).abs() <= 6. * (0.025 * 0.975 / d.ess_tail.unwrap()).sqrt(),
          "{case} {name} CDF {cdf} at {t}"
        );
      }
      checks += 4;
    }
  }
  assert_eq!(checks, 40);
}

#[test]
fn gaussian_joint_samples_recover_original_scale_means_and_covariance() {
  let p = problem(true, true);
  let r = fit_bayes_gaussian(&p, &options()).unwrap();
  let expected = include_str!("fixtures/bayes_mcmc/joint.csv")
    .lines()
    .skip(1)
    .map(|l| {
      l.split(',')
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  assert_eq!(r.estimates.len(), 5);
  for (i, b) in r.estimates.iter().enumerate() {
    assert!((b.mean - expected[i][0]).abs() < 6. * b.mcse.unwrap());
    for (j, c) in r.estimates.iter().enumerate() {
      let covariance = r
        .samples
        .iter()
        .flatten()
        .map(|row| (row[i] - b.mean) * (row[j] - c.mean))
        .sum::<f64>()
        / ((r.chains * r.draws - 1) as f64);
      // Bound the discrepancy in units of the two marginal SDs. Sample
      // variation is larger for the heavy-tailed residual SD and variances.
      let scale = (expected[i][i + 1] * expected[j][j + 1]).sqrt();
      let bound = if i == j { 0.12 } else { 0.08 };
      assert!(
        (covariance - expected[i][j + 1]).abs() <= scale * bound,
        "{i} {j} {covariance}"
      );
    }
  }
}

#[test]
fn chain_streams_burnin_and_thinning_have_reproducible_draw_positions() {
  let p = problem(false, true);
  let mut opt = BayesMcmcOptions {
    draws: 60,
    burnin: 15,
    chains: 2,
    seed: 123,
    ..options()
  };
  let a = fit_bayes_gaussian(&p, &opt).unwrap();
  assert_ne!(a.samples[0], a.samples[1]);
  opt.chains = 1;
  opt.draws = 30;
  opt.thin = 2;
  let b = fit_bayes_gaussian(&p, &opt).unwrap();
  assert_eq!(
    b.samples[0],
    a.samples[0]
      .iter()
      .skip(1)
      .step_by(2)
      .cloned()
      .collect::<Vec<_>>()
  );
  assert!(b.diagnostics.iter().all(|v| v.r_hat.is_none()));
  for x in [vec![], vec![f64::INFINITY], vec![1., 2.]] {
    assert!(b.predictive_draws(3, &x).is_err());
  }
  for level in [0., 100., f64::NAN, 130.] {
    assert!(b.predictive_summary(3, &[1.], Some(level)).is_err());
  }
  assert!(b.predictive_draws(usize::MAX, &[1.]).is_err());
  let mut forged = b.clone();
  forged.samples[0][0].pop();
  assert!(forged.predictive_draws(0, &[1.]).is_err());
  forged.samples.clear();
  assert!(forged.predictive_draws(0, &[1.]).is_err());
  opt.seed += 1;
  let c = fit_bayes_gaussian(&p, &opt).unwrap();
  assert_ne!(b.samples, c.samples);
}

#[test]
fn gaussian_sampler_rejects_improper_perfect_fits_bad_priors_and_unbounded_work() {
  let p = problem(false, true);
  for i in 0..13 {
    let mut p = p.clone();
    let mut opt = options();
    match i {
      0 => p.response.fill(1.),
      1 => p.design_matrix.iter_mut().for_each(|r| r[0] = 1.),
      2 => p.response = p.design_matrix.iter().map(|r| 3. + r[0] * 2.).collect(),
      3 => opt.burnin = usize::MAX,
      4 => opt.thin = 0,
      5 => opt.chains = 0,
      6 => opt.draws = 11,
      7 => opt.draws = usize::MAX,
      8 => opt.priors = vec![("unknown".into(), Normal { mean: 0., sd: 1. })],
      9 => {
        opt.priors = vec![(
          "x".into(),
          Uniform {
            lower: 1.,
            upper: 1.,
          },
        )]
      }
      10 => opt.priors = vec![("x".into(), Normal { mean: 1., sd: 0. })],
      11 => opt.priors = vec![("x".into(), Normal { mean: 0., sd: 1. }); 2],
      _ => p.weights = Some(vec![1.; 16]),
    }
    assert!(fit_bayes_gaussian(&p, &opt).is_err(), "{i}");
  }
}
