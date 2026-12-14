#[path = "fixtures/cluster-quantile-bootstrap/problem.rs"]
mod input;
use input::problem;
use tabdat_stats::{
  QuantileCovariance::{Cluster, Robust},
  fit_quantile, fit_quantile_iid,
};

#[test]
fn unequal_cluster_and_independent_score_sandwiches_match_r() {
  let mut comparisons = 0;
  for (case, tau) in [
    ("q25", 0.25),
    ("q50", 0.5),
    ("q75", 0.75),
    ("noconstant", 0.5),
  ] {
    let mut p = problem().with_intercept(case != "noconstant");
    let cluster = fit_quantile(&p, tau, Cluster("group")).unwrap();
    assert_eq!(cluster.sample, p.sample);
    assert_eq!(
      cluster
        .sandwich
        .as_ref()
        .unwrap()
        .cluster_variable
        .as_deref(),
      Some("group")
    );
    p.sample.as_mut().unwrap().cluster_groups = None;
    let robust = fit_quantile(&p, tau, Robust).unwrap();
    assert_eq!(robust.sandwich.as_ref().unwrap().cluster_count, None);
    assert_eq!(robust.check_loss, cluster.check_loss);
    assert_eq!(robust.covariance_parameter_names, p.parameter_names());
    assert_eq!(cluster.covariance_parameter_names, p.parameter_names());
    for (suffix, result) in [("robust", robust), ("cluster", cluster)] {
      let key = format!("{case}_{suffix}");
      let value = serde_json::to_value(result).unwrap();
      for line in include_str!("fixtures/quantile-sandwich/reference.csv")
        .lines()
        .skip(1)
      {
        let fields: Vec<_> = line.split(',').collect();
        if fields[0] != key {
          continue;
        }
        let expected = fields[2].parse::<f64>().unwrap();
        let actual = value.pointer(fields[1]).unwrap().as_f64().unwrap();
        // QR-polished primal versus simplex, compensated outer products
        // versus R's direct inversion. Check tiny tails and scale relatively.
        let tol = if fields[1].ends_with("p_value") || fields[1].ends_with("tolerance") {
          1e-8 * expected.abs() + 1e-300
        } else {
          1e-10 * expected.abs().max(1.0)
        };
        assert!((actual - expected).abs() <= tol, "{line}: got {actual}");
        comparisons += 1;
      }
    }
  }
  assert_eq!(comparisons, 278);
}

#[test]
fn singleton_scores_and_unit_changes_preserve_the_correct_inference() {
  let mut p = problem();
  p.sample.as_mut().unwrap().cluster_groups = Some((0..100).map(|i| i.to_string()).collect());
  let singleton = fit_quantile(&p, 0.5, Cluster("id")).unwrap();
  assert_eq!(
    singleton.sandwich.as_ref().unwrap().cluster_count,
    Some(100)
  );
  p.sample.as_mut().unwrap().cluster_groups = None;
  let base = fit_quantile(&p, 0.5, Robust).unwrap();
  assert_eq!(singleton.covariance_matrix, base.covariance_matrix);
  let iid = fit_quantile_iid(&p, 0.5).unwrap();
  assert_eq!(iid.coefficients[1].value, base.coefficients[1].value);
  assert!(serde_json::to_value(iid).unwrap().get("sandwich").is_none());
  for (y, row) in p.response.iter_mut().zip(&mut p.design_matrix) {
    *y = 3.0 * *y + 100.0;
    row[0] *= 1e6;
    row[1] -= 200.0;
  }
  let shifted = fit_quantile(&p, 0.5, Robust).unwrap();
  assert_eq!(
    shifted.sparsity_observation_count,
    base.sparsity_observation_count
  );
  let factors = [3e-6, 3.0];
  for (i, scale) in factors.iter().enumerate() {
    let a = &shifted.coefficients[i + 1];
    let b = &base.coefficients[i + 1];
    assert!((a.value / scale - b.value).abs() < 1e-9);
    assert!((a.standard_error / scale - b.standard_error).abs() < 1e-9);
    assert!((a.statistic - b.statistic).abs() < 1e-9);
  }
}

#[test]
fn malformed_cluster_samples_and_weight_requests_fail_closed() {
  let mut p = problem();
  assert!(fit_quantile(&p, 0.5, Robust).is_err());
  assert!(fit_quantile(&p, 0.5, Cluster(" ")).is_err());
  let failed = |p: &_| {
    fit_quantile(p, 0.5, Cluster("unit"))
      .unwrap_err()
      .to_string()
  };
  p.sample.as_mut().unwrap().cluster_groups = Some(vec!["one".into(); 100]);
  assert!(failed(&p).contains("two retained clusters"));
  p.sample.as_mut().unwrap().cluster_groups = Some(vec!["a".into(), "b".into()]);
  assert!(failed(&p).contains("one identifier"));
  p.sample.as_mut().unwrap().cluster_groups = None;
  assert!(failed(&p).contains("one identifier"));
  p.sample.as_mut().unwrap().weights = Some(vec![1.0; 100]);
  assert!(fit_quantile(&p, 0.5, Robust).is_err());
  assert!(failed(&p).contains("unweighted"));
  p.sample = None;
  p.weights = Some(vec![1.0; 100]);
  assert!(fit_quantile(&p, 0.5, Robust).is_err());
}
