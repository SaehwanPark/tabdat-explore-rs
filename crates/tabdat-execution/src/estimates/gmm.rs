//! Fixed-pilot GMM reports. Keep the Chapter 22 updated quantities out of the
//! comparison, including when both results come from the same panel design.
use super::*;

fn invalid() -> RuntimeError {
  failure(
    "GMM sample, instrument roles or fixed-weight inference are inconsistent. Refit before storing",
  )
}

pub(super) fn snapshot(name: &str, fit: &LinearGmmFit) -> Result<EstimateSnapshot, RuntimeError> {
  let r = &fit.result;
  let sample = &fit.sample;
  let n = sample.retained_count();
  let k = r.parameter_names.len();
  let offset = usize::from(fit.include_intercept);
  let included = offset + fit.exogenous.len();
  let l = included + fit.instruments.len();
  if !(1..=8).contains(&k)
    || included >= k
    || !(k..=72).contains(&l)
    || n <= l
    || n > 10_000
    || sample.weights.is_some()
    || n.checked_add(sample.dropped_observations) != Some(sample.total_observations)
    || sample.retained_indices.windows(2).any(|p| p[0] >= p[1])
    || sample.retained_indices[n - 1] >= sample.total_observations
    || fit.include_intercept && r.parameter_names[0] != "intercept"
    || r.parameter_names[offset..included] != fit.exogenous
    || r.coefficients.len() != k
    || r.fixed_covariance.len() != k
    || r.fixed_covariance.iter().any(|row| row.len() != k)
    || r.fitted_values.len() != n
    || r.residuals.len() != n
    || r
      .fitted_values
      .iter()
      .chain(&r.residuals)
      .any(|v| !v.is_finite())
  {
    return Err(invalid());
  }
  let mut names = BTreeSet::new();
  for column in std::iter::once(&fit.outcome)
    .chain(&r.parameter_names)
    .chain(&fit.instruments)
  {
    if column.trim().is_empty() || !names.insert(column) {
      return Err(invalid());
    }
  }
  let (covariance, cluster_count) = match (&fit.cluster_variable, &sample.cluster_groups) {
    (None, None) if r.cluster_count == 0 => ("fixed_weight_sandwich_hc0", None),
    (Some(key), Some(groups))
      if !key.trim().is_empty()
        && groups.len() == n
        && r.cluster_count > l
        && groups.iter().collect::<BTreeSet<_>>().len() == r.cluster_count =>
    {
      ("fixed_weight_sandwich_cr0", Some(r.cluster_count))
    }
    _ => return Err(invalid()),
  };
  match (r.fixed_j, r.fixed_j_p_value) {
    (None, None) if k == l => {}
    (Some(j), Some(p)) if l > k && j.is_finite() && j >= 0. && (0.0..=1.).contains(&p) => {}
    _ => return Err(invalid()),
  }
  let estimates = r.estimates();
  validate_group_inference(
    &estimates.iter().collect::<Vec<_>>(),
    &r.fixed_covariance,
    invalid,
  )?;
  Ok(EstimateSnapshot {
    name: name.into(),
    estimator: "two_step_linear_gmm".into(),
    outcome: fit.outcome.clone(),
    predictors: fit.predictors().to_vec(),
    include_intercept: fit.include_intercept,
    linear_specification: Some(LinearReportSpecification::TwoStepGmm {
      exogenous: fit.exogenous.clone(),
      endogenous: fit.endogenous().to_vec(),
      instruments: fit.instruments.clone(),
      hansen_j: fit.hansen_j(),
    }),
    covariance: covariance.into(),
    cluster_variable: fit.cluster_variable.clone(),
    cluster_count,
    covariance_parameter_names: r.parameter_names.clone(),
    covariance_matrix: r.fixed_covariance.clone(),
    coefficients: estimates
      .into_iter()
      .map(|c| tabdat_stats::CoefficientEstimate {
        name: c.name,
        value: c.value,
        standard_error: Some(c.standard_error),
        statistic: Some(c.statistic),
        p_value: Some(c.p_value),
      })
      .collect(),
    observation_count: n,
    event_count: None,
    sample: sample.clone(),
    reference_distribution: "asymptotic_standard_normal".into(),
    inference_degrees_of_freedom: None,
    df_residual: None,
    log_likelihood: None,
    log_likelihood_convention: None,
    r_squared: None,
    mcfadden_r_squared: None,
    root_mse: None,
    linear_sums_of_squares: None,
    linear_design_terms: Vec::new(),
    limited_outcome: None,
    panel: None,
    panel_poisson: None,
    linear_panel_statistics: None,
    gaussian_log_gee: None,
    nls_model: None,
    nls_centered_r_squared: None,
    nls_covariance_correction: None,
    poisson_offset_variable: None,
    poisson_offset_coefficient: None,
    poisson_exposure_variable: None,
    poisson_exposure_coefficient: None,
    poisson_null_log_likelihood: None,
    poisson_null_model: None,
    poisson_covariance_correction: None,
    poisson_mcfadden_r_squared: None,
    poisson_zero_count: None,
    poisson_count_sum: None,
    nb2: None,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn fixture() -> LinearGmmFit {
    let rows: Vec<Vec<f64>> =
      include_str!("../../../tabdat-stats/tests/fixtures/cluster_gmm/data.csv")
        .lines()
        .skip(1)
        .map(|line| line.split(',').map(|x| x.parse().unwrap()).collect())
        .collect();
    let sample = tabdat_stats::EstimationSample::new(
      (0..rows.len()).collect(),
      rows.len(),
      0,
      None,
      Some(rows.iter().map(|r| r[0].to_string()).collect()),
    )
    .unwrap();
    let problem = tabdat_stats::InstrumentalVariablesProblem {
      outcome: "y".into(),
      exogenous_names: vec!["w".into()],
      endogenous_names: vec!["x".into()],
      instrument_names: vec!["z1".into(), "z2".into()],
      response: rows.iter().map(|r| r[1]).collect(),
      exogenous: rows.iter().map(|r| vec![r[4].powi(2)]).collect(),
      endogenous: rows.iter().map(|r| vec![r[2]]).collect(),
      instruments: rows.iter().map(|r| r[3..].to_vec()).collect(),
      include_intercept: true,
      sample: Some(sample.clone()),
    };
    LinearGmmFit {
      result: tabdat_stats::fit_linear_two_step_gmm(&problem).unwrap(),
      outcome: problem.outcome,
      exogenous: problem.exogenous_names,
      instruments: problem.instrument_names,
      include_intercept: true,
      cluster_variable: Some("id".into()),
      sample,
    }
  }

  #[test]
  fn invalid_provenance_and_damaged_gmm_inference_fail_before_registry_changes() {
    let source = fixture();
    let mut session = Session::new();
    session.estimation = Some(EstimationState::LinearGmm(Box::new(source.clone())));
    let store = |name: &str| Command::Estimates {
      command: EstimatesCommand::Store(name.into()),
    };
    session.execute(store("original")).unwrap();
    for case in 0..15 {
      let mut fit = source.clone();
      match case {
        0 => fit.include_intercept = false,
        1 => fit.exogenous = vec!["x".into()],
        2 => fit.instruments[0] = "x".into(),
        3 => fit.sample.retained_indices[2] = 0,
        4 => fit.sample.dropped_observations = usize::MAX,
        5 => fit.sample.weights = Some(vec![1.; 48]),
        6 => fit.sample.cluster_groups = None,
        7 => fit.result.cluster_count += 1,
        8 => fit.result.fixed_covariance[0].clear(),
        9 => fit.result.fixed_covariance[0][1] += 0.3,
        10 => fit.result.fixed_covariance[0][0] = -1.,
        11 => fit.result.coefficients.clear(),
        12 => fit.result.fixed_j = None,
        13 => fit.result.fixed_j_p_value = Some(2.),
        _ => fit.result.residuals.clear(),
      }
      session.estimation = Some(EstimationState::LinearGmm(Box::new(fit)));
      let before = session.state();
      assert!(session.execute(store("bad")).is_err(), "case {case}");
      assert_eq!(session.state(), before);
      assert!(session.backend.is_none());
    }
  }
}
