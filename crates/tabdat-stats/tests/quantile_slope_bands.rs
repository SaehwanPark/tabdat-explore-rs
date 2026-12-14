#[path = "fixtures/cluster-quantile-bootstrap/problem.rs"]
mod input;
use tabdat_stats::{
  EstimationProblem, GRID_SUP_T_METHOD, bootstrap_quantiles_with_draws, quantile_slope_bands,
  quantile_slope_bands_with_options as bands,
};

#[test]
fn uneven_cluster_sup_t_matches_quantreg_on_the_requested_slope_only() {
  let p = input::problem();
  let grid = &[0.25, 0.5, 0.75];
  let result = bands(&p, grid, "z", 80, 918273, Some("group"), true).unwrap();
  assert_eq!(result.sample, p.sample);
  assert_eq!(result.cluster_count, Some(20));
  assert_eq!(result.cluster_sizes.unwrap(), [4, 5, 6, 5].repeat(5));
  assert_eq!(result.replicate_observation_counts.unwrap().len(), 80);
  assert_eq!(
    result.covariance_convention,
    "common_whole_cluster_pairs_b_minus_1"
  );
  assert_eq!(result.band_method, GRID_SUP_T_METHOD);
  assert!(result.simultaneous_coverage);
  // Independent quantreg simplex refits on 80 common group draws.
  assert!((result.critical_value - 2.345_340_811_186_589).abs() < 1e-11);
  assert!((result.ols_coefficient + 0.500964600155790).abs() < 1e-11);
  assert!((result.points[1].lower + 1.099837403695016).abs() < 1e-11);
  assert!((result.points[1].upper - 0.178437000319033).abs() < 1e-11);
  let pointwise = bands(&p, grid, "z", 80, 918273, Some("group"), false).unwrap();
  assert_eq!(pointwise.critical_value, 1.96);
  for (a, b) in pointwise.points.iter().zip(&result.points) {
    assert_eq!(
      (a.estimate, a.standard_error),
      (b.estimate, b.standard_error)
    );
  }
}

#[test]
fn noninteger_empirical_rank_and_no_constant_preserve_replication_pairing() {
  let mut p = input::problem().with_intercept(false);
  p.sample.as_mut().unwrap().cluster_groups = None;
  let grid = &[0.25, 0.5, 0.75];
  let result = bands(&p, grid, "z", 23, 7, None, true).unwrap();
  let (b, draws) = bootstrap_quantiles_with_draws(&p, grid, 23, 7, None, false).unwrap();
  let mut maxima = (0..23)
    .map(|i| {
      [1, 3, 5]
        .iter()
        .map(|&j| {
          let beta = &b.coefficients[j];
          (draws.columns[j][i] - beta.estimate).abs() / beta.standard_error
        })
        .fold(0., f64::max)
    })
    .collect::<Vec<_>>();
  maxima.sort_by(f64::total_cmp);
  assert_eq!(result.critical_value, maxima[21]);
  assert!(result.critical_value < maxima[22]);
  assert_eq!(result.points[2].estimate, b.coefficients[5].estimate);
  assert!(result.cluster_count.is_none());
  assert!(bands(&p, grid, "z", 23, 7, Some("group"), true).is_err());
  assert!(bands(&p, grid, "z", 23, 7, Some(" "), false).is_err());
}

#[test]
fn an_exact_line_has_no_standardized_bootstrap_deviations() {
  let p = EstimationProblem::new(
    "y",
    vec!["x".into()],
    (0..120).map(|i| 1. + 2. * f64::from(i)).collect(),
    (0..120).map(|i| vec![f64::from(i)]).collect(),
  )
  .unwrap();
  let grid = &[0.25, 0.75];
  let err = bands(&p, grid, "x", 40, 7, None, true).unwrap_err();
  assert!(err.to_string().contains("variation"), "{err}");
  let old = quantile_slope_bands(&p, grid, "x", 40, 7).unwrap();
  // Exact straight-line data can still yield adjacent slopes after the LP
  // solve. The legacy pointwise formula keeps those last-bit differences.
  for p in &old.points {
    assert!((p.estimate - 2.).abs() <= 4. * f64::EPSILON);
    assert!(p.standard_error <= 4. * f64::EPSILON);
    assert_eq!(p.lower, p.estimate - 1.96 * p.standard_error);
    assert_eq!(p.upper, p.estimate + 1.96 * p.standard_error);
  }
  let json = serde_json::to_value(&old).unwrap();
  assert!(json.get("cluster_count").is_none());
  assert_eq!(
    serde_json::from_value::<tabdat_stats::QuantileSlopeBandResult>(json).unwrap(),
    old
  );
}
