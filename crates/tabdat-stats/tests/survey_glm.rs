use tabdat_stats::{LinearIndexPrediction, SurveyDesign, SurveyGlm, SurveyRegression};

fn numbers(line: &str) -> Vec<f64> {
  line
    .split(',')
    .map(|item| {
      if item.is_empty() {
        f64::NAN
      } else {
        item.parse().unwrap()
      }
    })
    .collect()
}

fn close(actual: f64, expected: f64) {
  // Fisher stopping tolerance, final R working weights, t/F tails and
  // different Householder/PSU orders, including the two-restriction solve.
  assert!(
    (actual - expected).abs() <= 3e-10 * (1. + expected.abs()),
    "{actual} vs {expected}"
  );
}

fn compare(actual: &[f64], expected: &[f64]) {
  assert_eq!(actual.len(), expected.len());
  for (&v, &e) in actual.iter().zip(expected) {
    close(v, e);
  }
}

fn data(sub: bool, link: SurveyGlm) -> Vec<Vec<f64>> {
  let bytes = if link == SurveyGlm::Poisson {
    include_str!("fixtures/survey/count_sample.csv")
  } else {
    include_str!("fixtures/survey/binary_sample.csv")
  };
  bytes
    .lines()
    .skip(1)
    .map(numbers)
    .filter(|r| (sub && r[4] == 0.) || r.iter().all(|v| v.is_finite()))
    .collect()
}

fn fit(d: &[Vec<f64>], sub: bool, link: SurveyGlm) -> SurveyRegression {
  let labels = |col: usize| d.iter().map(|r| r[col].to_string()).collect::<Vec<_>>();
  let column = |j: usize| d.iter().map(|r| r[j]).collect();
  let design = SurveyDesign::new(column(3), &labels(2), Some(&labels(1))).unwrap();
  let domain = d.iter().map(|r| !sub || r[4] == 1.).collect::<Vec<_>>();
  design
    .fit_glm(
      link,
      &["a".into(), "b".into()],
      &[column(7), column(5), column(6)],
      &domain,
    )
    .unwrap()
}

fn check(sub: bool, link: SurveyGlm, terms: &str, tests: &str) {
  let d = data(sub, link);
  let fit = fit(&d, sub, link);
  assert_eq!(fit.parameter_names(), ["intercept", "a", "b"]);
  assert_eq!(fit.domain_psus, if sub { 8 } else { 12 });
  assert!(fit.r_squared.is_none());
  let glm = fit.glm.as_ref().unwrap();
  assert_eq!(glm.model, link);
  assert!(glm.iterations > 0 && glm.iterations < 60 && glm.max_score <= 1e-12);
  assert_eq!(glm.odds_ratios.is_some(), link == SurveyGlm::Logistic);
  assert_eq!(terms.lines().count(), 4);
  for (j, row) in terms.lines().skip(1).enumerate() {
    let (name, rest) = row.split_once(',').unwrap();
    let b = &fit.coefficients[j];
    assert_eq!(b.name, name);
    let mut actual = vec![
      b.value,
      b.standard_error.unwrap(),
      b.statistic.unwrap(),
      b.p_value.unwrap(),
      fit.lower[j],
      fit.upper[j],
    ];
    actual.extend_from_slice(&fit.covariance_matrix[j]);
    if let Some(odds) = &glm.odds_ratios {
      let o = &odds[j];
      assert_eq!(o.name, name);
      actual.extend([o.value, o.standard_error, o.lower, o.upper]);
    }
    compare(&actual, &numbers(rest));
  }
  let c = fit.lincom(&[0., 1., -2.], 0., 95.).unwrap();
  let joint = glm.slope_test.as_ref().unwrap();
  let a = &joint.test;
  let single = fit.test(&[vec![0., 1., 0.]], &[0.]).unwrap();
  let mut actual = vec![
    fit.summary.observation_count as f64,
    fit.summary.population_size,
    fit.domain_count as f64,
    fit.domain_size,
    fit.summary.design_df as f64,
    c.estimate,
    c.standard_error,
    c.statistic.unwrap(),
    c.p_value,
    c.ci_lower,
    c.ci_upper,
    glm.mean_log_score,
    a.chi2_statistic,
    a.f_statistic,
    joint.p_value,
    a.df_num as f64,
    a.df_denom as f64,
    single.chi2_statistic,
    single.f_statistic,
    fit.coefficients[1].p_value.unwrap(),
    single.df_num as f64,
    single.df_denom as f64,
  ];
  assert_eq!(glm.count.is_some(), link == SurveyGlm::Poisson);
  if let Some(count) = &glm.count {
    actual.extend([count.mean_deviance, count.mean_squared_pearson]);
  }
  compare(&actual, &numbers(tests.lines().nth(1).unwrap()));
}

#[test]
fn survey_glm_matches_r_coefficients_covariance_design_tests_and_odds() {
  macro_rules! reference {
    ($sub:literal, $link:ident, $name:literal) => {
      check(
        $sub,
        SurveyGlm::$link,
        include_str!(concat!("fixtures/survey/binary_", $name, "_terms.csv")),
        include_str!(concat!("fixtures/survey/binary_", $name, "_tests.csv")),
      );
    };
  }
  reference!(false, Logistic, "logit_full");
  reference!(true, Logistic, "logit_sub");
  reference!(false, Probit, "probit_full");
  reference!(true, Probit, "probit_sub");
}

#[test]
fn logit_and_logistic_agree_under_changes_in_order_predictor_units_and_weights() {
  let mut sample = data(true, SurveyGlm::Logistic);
  let report = fit(&sample, true, SurveyGlm::Logistic);
  sample.reverse();
  for row in &mut sample {
    row[3] *= 1e120;
    row[5] *= 1e-8;
    row[6] *= 1e6;
    if row[4] == 0. {
      row[7] = 10.;
      row[5] = f64::NAN;
    }
  }
  let scaled = fit(&sample, true, SurveyGlm::Logit);
  assert!(scaled.glm.as_ref().unwrap().odds_ratios.is_none());
  let units = [1., 1e-8, 1e6];
  for i in 0..3 {
    close(
      scaled.coefficients[i].value * units[i],
      report.coefficients[i].value,
    );
    for j in 0..3 {
      close(
        scaled.covariance_matrix[i][j] * units[i] * units[j],
        report.covariance_matrix[i][j],
      );
    }
  }
  let a = scaled.glm.unwrap().slope_test.unwrap().test;
  let b = report.glm.unwrap().slope_test.unwrap().test;
  close(a.f_statistic, b.f_statistic);
}

#[test]
fn refuse_degenerate_binary_data_separation_rank_defects_and_overflowing_odds() {
  let psus = (0..8).map(|i| i.to_string()).collect::<Vec<_>>();
  let design = SurveyDesign::new(vec![1.; 8], &psus, None).unwrap();
  let x = vec![-2., -2., -1., -1., 1., 1., 2., 2.];
  let y = vec![0., 1., 0., 0., 0., 1., 1., 1.];
  for link in [SurveyGlm::Logistic, SurveyGlm::Probit, SurveyGlm::Logit] {
    let fit = |o: Vec<f64>, v: Vec<f64>| design.fit_glm(link, &["x".into()], &[o, v], &[true; 8]);
    for invalid in [
      vec![0.; 8],
      vec![1.; 8],
      vec![0., 1., 1., 0., 0., 0.1, 0., 1.],
      vec![0., 1., 1., f64::NAN, 0., 0., 1., 1.],
      vec![0., 0., 0., 0., 1., 1., 1., 1.],
      vec![0., 0., 0., 0., 1., 0., 1., 1.],
    ] {
      assert!(fit(invalid, x.clone()).is_err());
    }
    assert!(fit(y.clone(), vec![2.; 8]).is_err());
    assert!(
      design
        .fit_glm(
          link,
          &["x".into(), "z".into()],
          &[y.clone(), x.clone(), x.clone()],
          &[true; 8]
        )
        .is_err()
    );
    let scaled = fit(y.clone(), x.iter().map(|v| v / 10000.).collect());
    assert_eq!(scaled.is_err(), link == SurveyGlm::Logistic);
  }
}

#[test]
fn too_few_design_df_for_joint_test_retains_fit_and_tail_probability_se() {
  let psus = (0..8).map(|i| (i % 2).to_string()).collect::<Vec<_>>();
  let design = SurveyDesign::new(vec![1.; 8], &psus, None).unwrap();
  let y = vec![0., 1., 0., 1., 0., 1., 0., 1.];
  let a = vec![0., 0., 0., 0., 1., 1., 1., 1.];
  let b = vec![0., 0., 1., 1., 0., 0., 1., 1.];
  let f = design
    .fit_glm(
      SurveyGlm::Probit,
      &["a".into(), "b".into()],
      &[y, a, b],
      &[true; 8],
    )
    .unwrap();
  assert_eq!(f.summary.design_df, 1);
  assert!(f.glm.unwrap().slope_test.is_none());
  for (link, eta) in [(SurveyGlm::Probit, 10.), (SurveyGlm::Logit, 42.)] {
    let prediction = link
      .probability(LinearIndexPrediction {
        estimate: eta,
        standard_error: 0.5,
        interval: Some((-eta, eta)),
      })
      .unwrap();
    assert_eq!(prediction.estimate, 1.);
    assert!(prediction.standard_error > 0. && prediction.interval.unwrap().0 > 0.);
  }
}

#[test]
fn survey_poisson_matches_r_coefficients_covariance_wald_and_weighted_residuals() {
  check(
    false,
    SurveyGlm::Poisson,
    include_str!("fixtures/survey/count_full_terms.csv"),
    include_str!("fixtures/survey/count_full_tests.csv"),
  );
  check(
    true,
    SurveyGlm::Poisson,
    include_str!("fixtures/survey/count_sub_terms.csv"),
    include_str!("fixtures/survey/count_sub_tests.csv"),
  );
}

#[test]
fn survey_poisson_ignores_excluded_nonmembers_and_is_invariant_to_weight_units() {
  let mut d = data(true, SurveyGlm::Poisson);
  let a = fit(&d, true, SurveyGlm::Poisson);
  for r in &mut d {
    r[3] *= 1e140;
    if r[4] == 0. {
      r[7] = -1.;
      r[6] = f64::INFINITY;
    }
  }
  d.reverse();
  let b = fit(&d, true, SurveyGlm::Poisson);
  for i in 0..3 {
    close(a.coefficients[i].value, b.coefficients[i].value);
    compare(&a.covariance_matrix[i], &b.covariance_matrix[i]);
  }
  let ca = a.glm.unwrap();
  let cb = b.glm.unwrap();
  close(ca.mean_log_score, cb.mean_log_score);
  close(
    ca.count.unwrap().mean_deviance,
    cb.count.unwrap().mean_deviance,
  );
}

#[test]
fn count_rejects_invalid_outcome_zero_only_groups_and_unrepresentable_current_means() {
  let units = (0..6).map(|i| i.to_string()).collect::<Vec<_>>();
  let survey = SurveyDesign::new(vec![1.; 6], &units, None).unwrap();
  let fit = |y| {
    survey.fit_glm(
      SurveyGlm::Poisson,
      &["x".into()],
      &[y, vec![0., 0., 0., 1., 1., 1.]],
      &[true; 6],
    )
  };
  for invalid in [
    vec![0.; 6],
    vec![0., 0., 0., 1., 2., 3.],
    vec![0., 1., 2., 0., 0., 0.],
  ] {
    assert!(fit(invalid).is_err());
  }
  for v in [-1., 0.25, 100001., f64::NAN, f64::INFINITY] {
    assert!(fit(vec![0., 1., v, 2., 3., 4.]).is_err());
  }
  // Both groups can have a positive mean without a single zero count.
  let full = fit(vec![100000.; 6]).unwrap();
  close(full.coefficients[0].value, 100000_f64.ln());
  close(full.coefficients[1].value, 0.);
  for b in &full.coefficients {
    assert_eq!(
      (b.standard_error, b.statistic, b.p_value),
      (Some(0.), None, None)
    );
  }
  let glm = full.glm.unwrap();
  assert_eq!(glm.max_score, 0.);
  assert!(glm.slope_test.is_none());
  let diagnostics = glm.count.unwrap();
  assert_eq!(
    (diagnostics.mean_deviance, diagnostics.mean_squared_pearson),
    (0., 0.)
  );
  let rank_deficient = survey.fit_glm(
    SurveyGlm::Poisson,
    &["x".into()],
    &[vec![5.; 6], vec![1.; 6]],
    &[true; 6],
  );
  assert!(rank_deficient.is_err());
  let mut index = LinearIndexPrediction {
    estimate: 0.,
    standard_error: 1.,
    interval: None,
  };
  assert_eq!(index.exp_mean().unwrap().estimate, 1.);
  assert!(SurveyGlm::Poisson.probability(index).is_err());
  for v in [900., -900., f64::INFINITY, f64::NAN] {
    index.interval = Some((0., v));
    assert!(index.exp_mean().is_err());
  }
  index.interval = None;
  index.estimate = 709.;
  index.standard_error = 1e5;
  assert!(index.exp_mean().is_err());
}
