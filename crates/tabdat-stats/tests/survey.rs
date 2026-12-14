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
