use tabdat_stats::{MAX_SURVEY_COLUMNS, MAX_SURVEY_ROWS, SurveyDesign, SurveyStatistic};

fn rows() -> Vec<Vec<f64>> {
  include_str!("fixtures/survey/sample.csv")
    .lines()
    .skip(1)
    .map(|line| line.split(',').map(|s| s.parse().unwrap()).collect())
    .collect()
}
fn design(d: &[Vec<f64>], scale: f64) -> SurveyDesign {
  let labels = |col: usize| d.iter().map(|r| r[col].to_string()).collect::<Vec<_>>();
  SurveyDesign::new(
    d.iter().map(|r| r[3] * scale).collect(),
    &labels(2),
    Some(&labels(1)),
  )
  .unwrap()
}
fn values(d: &[Vec<f64>]) -> Vec<Vec<f64>> {
  (4..7).map(|i| d.iter().map(|r| r[i]).collect()).collect()
}
fn close(a: f64, b: f64) {
  // Different PSU/observation accumulation orders and Student-t quantiles.
  assert!((a - b).abs() <= 3e-12 * (1. + b.abs()), "{a} vs {b}");
}

#[test]
fn independent_survey_package_checks_nested_psus_domains_and_full_covariance() {
  let d = rows();
  let sampling = design(&d, 1.);
  let summary = sampling.summary();
  assert_eq!(
    (
      summary.observation_count,
      summary.psus,
      summary.strata,
      summary.design_df
    ),
    (27, 9, 3, 6)
  );
  assert_eq!(
    (summary.min_psus_per_stratum, summary.max_psus_per_stratum),
    (2, 4)
  );
  assert_eq!(summary.population_size, 41.75);
  let mut reference = include_str!("fixtures/survey/reference.csv")
    .lines()
    .skip(1);
  let mut checked = 0;
  for sub in [false, true] {
    let members = d.iter().map(|r| !sub || r[7] == 1.).collect::<Vec<_>>();
    for mode in [SurveyStatistic::Mean, SurveyStatistic::Total] {
      let fit = sampling.estimate(mode, &values(&d), &members).unwrap();
      assert_eq!(
        (fit.domain_count, fit.domain_psus),
        if sub { (16, 8) } else { (27, 9) }
      );
      for (i, name) in ["a", "b", "x"].into_iter().enumerate() {
        let line = reference.next().unwrap().split(',').collect::<Vec<_>>();
        assert_eq!(line[0], if sub { "1" } else { "0" });
        assert_eq!(
          line[1],
          if mode == SurveyStatistic::Mean {
            "mean"
          } else {
            "total"
          }
        );
        assert_eq!(line[2], name);
        let fields = [
          fit.estimates[i],
          fit.standard_errors[i],
          fit.lower[i],
          fit.upper[i],
          fit.covariance_matrix[i][0],
          fit.covariance_matrix[i][1],
          fit.covariance_matrix[i][2],
          fit.domain_size,
        ];
        for (a, b) in fields.iter().zip(&line[3..]) {
          close(*a, b.parse().unwrap());
          checked += 1;
        }
      }
    }
  }
  assert_eq!(checked, 96);
  assert!(reference.next().is_none());
}

#[test]
fn order_and_weight_scaling_leave_ratio_inference_unchanged_and_rescale_totals() {
  let mut d = rows();
  let domain = vec![true; d.len()];
  for mode in [SurveyStatistic::Mean, SurveyStatistic::Total] {
    let a = design(&d, 1.).estimate(mode, &values(&d), &domain).unwrap();
    d.reverse();
    let b = design(&d, 1024.)
      .estimate(mode, &values(&d), &domain)
      .unwrap();
    let k = if mode == SurveyStatistic::Total {
      1024.
    } else {
      1.
    };
    for i in 0..3 {
      close(a.estimates[i] * k, b.estimates[i]);
      close(a.standard_errors[i] * k, b.standard_errors[i]);
      for j in 0..3 {
        close(a.covariance_matrix[i][j] * k * k, b.covariance_matrix[i][j]);
      }
    }
  }
}

#[test]
fn nonmembers_keep_zero_score_psus_and_singular_covariance_is_meaningful() {
  let units = ["x", "y", "z"].map(String::from);
  let sampling = SurveyDesign::new(vec![1.; 3], &units, None).unwrap();
  let cols = [vec![2., 4., f64::NAN], vec![1., 1., f64::INFINITY]];
  let domain = [true, true, false];
  let total = sampling
    .estimate(SurveyStatistic::Total, &cols, &domain)
    .unwrap();
  assert_eq!(total.estimates, [6., 2.]);
  // First PSU totals (2,4,0) center at 2 with multiplier 3/2.
  close(total.covariance_matrix[0][0], 12.);
  close(total.covariance_matrix[0][1], 3.);
  let means = sampling
    .estimate(SurveyStatistic::Mean, &cols, &domain)
    .unwrap();
  close(means.covariance_matrix[0][0], 0.75);
  assert_eq!(means.lower[1], 1.);
  assert_eq!(means.upper[1], 1.);
  assert_eq!(means.standard_errors[1], 0.);
}

#[test]
fn refuse_singletons_invalid_weights_malformed_design_empty_domain_and_bad_arithmetic() {
  let units = ["a", "b", "a"].map(String::from);
  let strata = ["1", "1", "2"].map(String::from);
  assert!(SurveyDesign::new(vec![1.; 3], &units, Some(&strata)).is_err());
  assert!(SurveyDesign::new(vec![1.; 3], &units, Some(&strata[..2])).is_err());
  assert!(SurveyDesign::new(vec![1.; 2], &units, None).is_err());
  assert!(SurveyDesign::new(vec![1.; 3], &strata, Some(&units)).is_err());
  assert!(SurveyDesign::new(vec![1.; 3], &["".into(), "b".into(), "c".into()], None).is_err());
  assert!(SurveyDesign::new(vec![1.; MAX_SURVEY_ROWS + 1], &units, None).is_err());
  for w in [0., -0.5, f64::NAN, f64::INFINITY, f64::MAX] {
    assert!(SurveyDesign::new(vec![w, w, 1.], &units, None).is_err());
  }
  let sampling = SurveyDesign::new(vec![1.; 3], &units, None).unwrap();
  let estimate =
    |cols: &[Vec<f64>], member: &[bool]| sampling.estimate(SurveyStatistic::Total, cols, member);
  let domain = [true; 3];
  assert!(estimate(&[], &domain).is_err());
  assert!(estimate(&[vec![1.; 2]], &domain).is_err());
  assert!(estimate(&[vec![1.; 3]], &[false; 3]).is_err());
  assert!(estimate(&[vec![1.; 3]], &[true; 2]).is_err());
  assert!(estimate(&vec![vec![1.; 3]; MAX_SURVEY_COLUMNS + 1], &domain).is_err());
  assert!(estimate(&[vec![1., f64::NAN, 2.]], &domain).is_err());
  assert!(estimate(&[vec![f64::MAX; 3]], &domain).is_err());
  assert!(estimate(&[vec![1e200, 0., 1e200]], &domain).is_err());
}

fn reg_names() -> Vec<String> {
  vec!["b".into(), "x".into()]
}

#[test]
fn survey_regression_matches_svyglm_contrasts_and_adjusted_wald() {
  let d = rows();
  let z = design(&d, 1.);
  let mut count = 0;
  for (i, line) in include_str!("fixtures/survey/regression.csv")
    .lines()
    .enumerate()
  {
    let members = d.iter().map(|r| i == 0 || r[7] == 1.).collect::<Vec<_>>();
    let fit = z.regress(&reg_names(), &values(&d), &members).unwrap();
    assert_eq!(fit.parameter_names(), ["intercept", "b", "x"]);
    assert_eq!(
      (fit.domain_count, fit.domain_psus),
      if i == 0 { (27, 9) } else { (16, 8) }
    );
    assert_eq!(fit.summary.design_df, 6);
    let mut actual = Vec::new();
    for field in 0..4 {
      actual.extend(fit.coefficients.iter().map(|b| match field {
        0 => b.value,
        1 => b.standard_error.unwrap(),
        2 => b.statistic.unwrap(),
        _ => b.p_value.unwrap(),
      }));
    }
    actual.extend_from_slice(&fit.lower);
    actual.extend_from_slice(&fit.upper);
    actual.extend(fit.covariance_matrix.iter().flatten().copied());
    let lc = fit.lincom(&[1., 2., -0.25], 0.75, 95.).unwrap();
    assert_eq!(lc.degrees_of_freedom, 6);
    let pred = fit
      .index_inference(Some(95.))
      .unwrap()
      .predict(&[1., 2., -0.25])
      .unwrap();
    close(pred.estimate + 0.75, lc.estimate);
    close(pred.standard_error, lc.standard_error);
    let test = fit
      .test(&[vec![0., 1., 0.], vec![0., 0., 1.]], &[0.; 2])
      .unwrap();
    assert_eq!((test.df_num, test.df_denom), (2, 5));
    actual.extend([
      fit.r_squared.unwrap(),
      lc.estimate,
      lc.standard_error,
      lc.p_value,
      lc.ci_lower,
      lc.ci_upper,
      test.chi2_statistic,
      test.f_statistic,
    ]);
    assert_eq!(actual.len(), line.split(',').count());
    for (v, s) in actual.iter().zip(line.split(',')) {
      close(*v, s.parse().unwrap());
      count += 1;
    }
  }
  assert_eq!(count, 70);
}

#[test]
fn regression_is_invariant_to_weight_units_and_ignores_nonmembers() {
  let d = rows();
  let members = d.iter().map(|r| r[7] == 1.).collect::<Vec<_>>();
  let mut cols = values(&d);
  let expected = design(&d, 1.)
    .regress(&reg_names(), &cols, &members)
    .unwrap();
  for (i, m) in members.iter().enumerate() {
    for col in &mut cols {
      if !m {
        col[i] = f64::NAN;
      }
    }
    cols[1][i] *= 1e-30;
  }
  for factor in [1e-100, 1e100] {
    let fit = design(&d, factor)
      .regress(&reg_names(), &cols, &members)
      .unwrap();
    let units = [1., 1e-30, 1.];
    close(fit.domain_size / factor, expected.domain_size);
    for (j, b) in fit.coefficients.iter().enumerate() {
      close(b.value * units[j], expected.coefficients[j].value);
      for (k, c) in fit.covariance_matrix[j].iter().enumerate() {
        close(c * units[j] * units[k], expected.covariance_matrix[j][k]);
      }
    }
  }
}

#[test]
fn regression_rejects_invalid_width_names_data_rank_and_restrictions() {
  let d = rows();
  let z = design(&d, 1.);
  let mut cols = values(&d);
  let mut members = vec![true; d.len()];
  for bad in [
    vec!["x".into()],
    vec!["a".into(), "A".into()],
    vec!["_cons".into(), "b".into()],
  ] {
    assert!(z.regress(&bad, &cols, &members).is_err());
  }
  assert!(z.regress(&reg_names(), &cols, &members[1..]).is_err());
  members[3..].fill(false);
  assert!(z.regress(&reg_names(), &cols, &members).is_err());
  members.fill(true);
  let mut fit = z.regress(&reg_names(), &cols, &members).unwrap();
  assert!(fit.lincom(&[1.], 0., 95.).is_err());
  assert!(fit.lincom(&[1.; 3], 0., 100.).is_err());
  assert!(fit.lincom(&[1.; 3], f64::NAN, 95.).is_err());
  assert!(
    fit
      .test(&[vec![0., 1., 0.], vec![0., 1., 0.]], &[0.; 2])
      .is_err()
  );
  fit.summary.design_df = 1;
  assert!(
    fit
      .test(&[vec![0., 1., 0.], vec![0., 0., 1.]], &[0.; 2])
      .is_err()
  );
  cols[2] = cols[1].clone();
  assert!(z.regress(&reg_names(), &cols, &members).is_err());
  cols[2][0] = f64::INFINITY;
  assert!(z.regress(&reg_names(), &cols, &members).is_err());
}

#[test]
fn constant_response_has_no_spurious_survey_t_ratios() {
  let d = rows();
  let mut cols = values(&d);
  cols[0].fill(-5.);
  let fit = design(&d, 1.)
    .regress(&reg_names(), &cols, &vec![true; d.len()])
    .unwrap();
  assert_eq!(fit.r_squared, None);
  assert_eq!(fit.coefficients[0].value, -5.);
  for b in &fit.coefficients {
    assert_eq!(
      (b.standard_error, b.statistic, b.p_value),
      (Some(0.), None, None)
    );
  }
  assert!(fit.test(&[vec![0., 1., 0.]], &[0.]).is_err());
}

#[test]
fn finite_population_correction_matches_r_and_rejects_invalid_fpc() {
  let strata = ["A", "A", "A", "A", "A", "A", "B", "B", "B", "B"].map(String::from);
  let psus = ["1", "1", "2", "2", "3", "3", "4", "4", "5", "5"].map(String::from);
  let weights = vec![2., 2., 3., 3., 4., 4., 5., 5., 6., 6.];
  let fpc_pop = vec![10., 10., 10., 10., 10., 10., 5., 5., 5., 5.];
  let fpc_frac = vec![0.3, 0.3, 0.3, 0.3, 0.3, 0.3, 0.4, 0.4, 0.4, 0.4];
  let y = vec![10., 12., 14., 16., 18., 20., 22., 24., 26., 28.];
  let x = vec![1., 2., 2., 3., 3., 4., 4., 5., 5., 6.];
  let members = vec![true; 10];

  for fpc in [&fpc_pop, &fpc_frac] {
    let d = SurveyDesign::new_with_fpc(weights.clone(), &psus, Some(&strata), Some(fpc)).unwrap();
    let tot = d
      .estimate(SurveyStatistic::Total, &[y.clone()], &members)
      .unwrap();
    assert!((tot.estimates[0] - 840.0).abs() < 1e-10);
    assert!((tot.standard_errors[0] - 107.098085883922).abs() < 1e-9);

    let mean = d
      .estimate(SurveyStatistic::Mean, &[y.clone()], &members)
      .unwrap();
    assert!((mean.estimates[0] - 21.0).abs() < 1e-10);
    assert!((mean.standard_errors[0] - 1.109504393862).abs() < 1e-9);

    let reg = d
      .regress(&["x".into()], &[y.clone(), x.clone()], &members)
      .unwrap();
    assert!((reg.coefficients[0].value - 6.0).abs() < 1e-10);
    assert!((reg.coefficients[1].value - 3.75).abs() < 1e-10);
    assert!((reg.coefficients[0].standard_error.unwrap() - 0.330382117782).abs() < 1e-9);
    assert!((reg.coefficients[1].standard_error.unwrap() - 0.084842455101).abs() < 1e-9);
  }

  // 100% sampled strata yield zero variance.
  let fpc_full = vec![1.0; 10];
  let d_full =
    SurveyDesign::new_with_fpc(weights.clone(), &psus, Some(&strata), Some(&fpc_full)).unwrap();
  let mean_full = d_full
    .estimate(SurveyStatistic::Mean, &[y.clone()], &members)
    .unwrap();
  assert_eq!(mean_full.standard_errors[0], 0.0);

  // Invalid FPC: non-constant within stratum, between 1 and m_h, or <= 0.
  let mut non_const = fpc_pop.clone();
  non_const[0] = 9.0;
  assert!(
    SurveyDesign::new_with_fpc(weights.clone(), &psus, Some(&strata), Some(&non_const)).is_err()
  );

  let between = vec![1.5, 1.5, 1.5, 1.5, 1.5, 1.5, 5., 5., 5., 5.];
  assert!(
    SurveyDesign::new_with_fpc(weights.clone(), &psus, Some(&strata), Some(&between)).is_err()
  );

  let non_pos = vec![0.0; 10];
  assert!(SurveyDesign::new_with_fpc(weights, &psus, Some(&strata), Some(&non_pos)).is_err());
}
