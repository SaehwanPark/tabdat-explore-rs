#[path = "fixtures/cluster-quantile-bootstrap/problem.rs"]
mod input;
use tabdat_stats::{bootstrap_quantiles_clustered_with_contrast, fit_joint_quantiles};

#[test]
fn paired_restrictions_use_the_selected_grid_and_shared_unit_draws() {
  let problem = input::problem();
  let fit = fit_joint_quantiles(&problem, &[0.25, 0.5, 0.75], 80, 918273, Some("group")).unwrap();
  assert_eq!(fit.report.equations, ["q25", "q50", "q75"]);
  assert_eq!(fit.report.inference_df, 19);
  assert_eq!(fit.report.bootstrap.sample, problem.sample);
  assert_eq!(fit.report.bootstrap.covariance_parameter_names[5], "q50__z");
  let old = bootstrap_quantiles_clustered_with_contrast(&problem, &[0.25, 0.75], 80, 918273, "x")
    .unwrap()
    .contrast
    .unwrap();
  let w = vec![0., -1., 0., 0., 0., 0., 0., 1., 0.];
  let c = fit.lincom(&w, 0., 95.).unwrap();
  assert_eq!(c.degrees_of_freedom, 19);
  assert!((c.estimate - old.estimate).abs() < 1e-13);
  assert!((c.standard_error - old.standard_error.unwrap()).abs() < 1e-13);
  let test = fit.test(std::slice::from_ref(&w), &[0.]).unwrap();
  assert_eq!((test.df_num, test.df_denom), (1, 19));
  assert!((test.f_statistic - c.statistic.unwrap().powi(2)).abs() < 1e-12);
  assert!(fit.test(&[w.clone(), w.clone()], &[0., 0.]).is_err());
  assert!(fit.lincom(&[0.; 9], 0., 95.).is_err());
  assert!(fit.lincom(&w[..8], 0., 95.).is_err());
  assert!(fit.index_inference("q10", None).is_err());
  let profile = fit
    .index_inference("q50", Some(90.))
    .unwrap()
    .predict(&[1., -0.5, 1.25])
    .unwrap();
  let m = fit
    .lincom(&[0., 0., 0., 1., -0.5, 1.25, 0., 0., 0.], 0., 90.)
    .unwrap();
  assert!((profile.standard_error - m.standard_error).abs() < 1e-12);
  assert!((profile.interval.unwrap().0 - m.ci_lower).abs() < 1e-12);
  let state = serde_json::to_value(&fit).unwrap();
  let again: tabdat_stats::JointQuantileFit = serde_json::from_value(state).unwrap();
  assert_eq!(again.lincom(&w, 0., 95.).unwrap(), c);
}

#[test]
fn reject_invalid_grids_names_and_insufficient_draw_rank() {
  let mut problem = input::problem();
  problem.sample.as_mut().unwrap().cluster_groups = None;
  assert!(fit_joint_quantiles(&problem, &[0.25], 2, 7, None).is_err());
  assert!(fit_joint_quantiles(&problem, &[0.5, 0.25], 2, 7, None).is_err());
  let fit = fit_joint_quantiles(&problem, &[0.125, 0.29, 0.5], 2, 7, None).unwrap();
  assert_eq!(fit.report.equations, ["q12_5", "q29", "q50"]);
  assert_eq!(fit.report.inference_df, 97);
  assert!(
    fit
      .test(&[vec![1.; 9], vec![0.; 9]], &[0., 0.])
      .unwrap_err()
      .to_string()
      .contains("replicates")
  );
  problem.predictor_names[0] = "intercept".into();
  assert!(fit_joint_quantiles(&problem, &[0.25, 0.75], 2, 7, None).is_err());
}
