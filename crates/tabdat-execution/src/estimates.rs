use crate::*;

mod gmm;
mod limited;
mod linear_panel;
mod panel_poisson;

fn failure(message: impl Into<String>) -> RuntimeError {
  RuntimeError::EstimatesFailed {
    message: message.into(),
  }
}

fn close(x: f64, y: f64) -> bool {
  x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-10 * x.abs().max(y.abs())
}

fn validate_group_inference(
  coefficients: &[&tabdat_stats::LogitEstimate],
  matrix: &[Vec<f64>],
  invalid: fn() -> RuntimeError,
) -> Result<(), RuntimeError> {
  let k = coefficients.len();
  if matrix.len() != k || matrix.iter().any(|row| row.len() != k) {
    return Err(invalid());
  }
  for (i, c) in coefficients.iter().enumerate() {
    if c.standard_error <= 0.0
      || !close(c.standard_error, matrix[i][i].sqrt())
      || !close(c.statistic, c.value / c.standard_error)
      || !(0.0..=1.0).contains(&c.p_value)
    {
      return Err(invalid());
    }
    for j in 0..i {
      let x = matrix[i][j];
      let y = matrix[j][i];
      let scale = c.standard_error * coefficients[j].standard_error;
      if !x.is_finite()
        || !y.is_finite()
        || (x - y).abs() > 1e-10 * scale
        || x.abs() > (1.0 + 1e-10) * scale
      {
        return Err(invalid());
      }
    }
  }
  Ok(())
}

fn validate_gaussian_log_gee(
  result: &tabdat_stats::GaussianLogGeeResult,
) -> Result<(), RuntimeError> {
  fn invalid() -> RuntimeError {
    failure("Gaussian log-link GEE provenance or inference is inconsistent; refit before storing")
  }
  let r = &result.fit;
  let k = r.predictor_names.len() + 1;
  let g = r.group_count;
  let mut counts = std::collections::BTreeMap::new();
  for key in r.sample.cluster_groups.as_ref().ok_or_else(invalid)? {
    *counts.entry(key).or_insert(0usize) += 1;
  }
  if !(2..=32).contains(&k)
    || g <= k
    || g != counts.len()
    || r.sample.total_observations > 10000
    || r.sample.retained_indices.windows(2).any(|p| p[0] >= p[1])
    || r.predictor_names.iter().collect::<BTreeSet<_>>().len() != k - 1
    || r
      .predictor_names
      .iter()
      .any(|s| s.is_empty() || s == "_cons" || s == "intercept")
    || r.outcome.is_empty()
    || r.minimum_group_size != *counts.values().min().ok_or_else(invalid)?
    || r.maximum_group_size != *counts.values().max().ok_or_else(invalid)?
    || r.singleton_group_count != counts.values().filter(|&&v| v == 1).count()
    || r.correlation != tabdat_stats::GaussianGeeCorrelation::Independent
    || r.rho != 0.0
    || r.ordered_pair_count != 0
    || !r.phi.is_finite()
    || r.phi <= 0.0
    || result.sandwich_correction != g as f64 / (g - 1) as f64
    || r.fitted_means.len() != r.observation_count
    || r.fitted_means.iter().any(|v| !v.is_finite() || *v <= 0.0)
    || !(0.0..=1e-13).contains(&r.max_abs_scaled_score)
    || !(0.0..=1e-13).contains(&result.relative_full_gauss_newton_step)
  {
    return Err(invalid());
  }
  for block in [&r.working, &r.sandwich] {
    let terms = block.coefficients.iter().collect::<Vec<_>>();
    if terms.len() != k
      || terms
        .iter()
        .map(|c| c.name.as_str())
        .ne(std::iter::once("_cons").chain(r.predictor_names.iter().map(String::as_str)))
      || terms.iter().zip(&r.working.coefficients).any(|(c, b)| {
        c.value != b.value
          || !close(
            c.p_value,
            2.0 * tabdat_stats::normal_cdf(-c.statistic.abs()),
          )
      })
    {
      return Err(invalid());
    }
    validate_group_inference(&terms, &block.covariance, invalid)?;
  }
  Ok(())
}

fn validate_gaussian_nls(
  result: &tabdat_stats::NlsResult,
  joint: &tabdat_stats::GaussianNlsInference,
) -> Result<(), RuntimeError> {
  let names = &result.model.parameter_names;
  let p = names.len();
  let sample = &result.sample;
  let n = result.observation_count;
  if p == 0
    || n <= p
    || result.residual_degrees_of_freedom != n - p
    || sample.weights.is_some()
    || sample.cluster_groups.is_some()
    || sample.retained_indices.len() != n
    || n.checked_add(sample.dropped_observations) != Some(sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .any(|i| *i >= sample.total_observations)
    || sample.retained_indices.windows(2).any(|w| w[0] >= w[1])
  {
    return Err(failure(
      "Gaussian nonlinear fit has inconsistent sample provenance",
    ));
  }
  let correction = if result.robust {
    n as f64 / (n - 1) as f64
  } else {
    1.0
  };
  let cov = &joint.joint_covariance_matrix;
  if result.covariance_correction != correction
    || names.iter().any(|name| name == "sigma")
    || joint.sigma.name != "sigma"
    || joint.sigma.value <= 0.0
    || joint.sigma.statistic.is_some()
    || joint.sigma.p_value.is_some()
    || !joint.log_likelihood.is_finite()
    || !joint
      .joint_parameter_names
      .iter()
      .map(String::as_str)
      .eq(names.iter().map(String::as_str).chain(["sigma"]))
    || !result.coefficients.iter().map(|c| &c.name).eq(names)
    || cov.len() != p + 1
    || cov.iter().any(|row| row.len() != p + 1)
    || result.covariance_matrix.len() != p
    || result
      .covariance_matrix
      .iter()
      .enumerate()
      .any(|(i, row)| row != &cov[i][..p])
    || result
      .coefficients
      .iter()
      .chain([&joint.sigma])
      .enumerate()
      .any(|(i, c)| {
        !c.value.is_finite()
          || c.standard_error != cov[i][i].sqrt()
          || cov[i]
            .iter()
            .enumerate()
            .any(|(j, v)| !v.is_finite() || *v != cov[j][i])
      })
  {
    return Err(failure(
      "Gaussian nonlinear fit has inconsistent joint inference",
    ));
  }
  Ok(())
}

fn validate_panel_report(report: &EstimateSnapshot) -> Result<(), RuntimeError> {
  let Some(panel) = &report.panel else {
    return Ok(());
  };
  let sample = &report.sample;
  let groups = sample
    .cluster_groups
    .as_ref()
    .ok_or_else(|| failure("panel group provenance is unavailable; refit before storing"))?;
  let k = report.coefficients.len();
  let slope_only_fe = report.estimator == "within_fixed_effects" && panel.linear_cluster.is_some();
  let intercept = !slope_only_fe
    && !matches!(
      report.panel_poisson,
      Some(PanelPoissonDetails::ConditionalFe { .. })
    );
  let ancillary = match report.panel_poisson {
    Some(PanelPoissonDetails::SharedGammaRe { .. }) => Some("lnalpha"),
    Some(PanelPoissonDetails::NormalInterceptRe { .. }) => Some("lnsigma2"),
    _ => None,
  };
  if sample.weights.is_some()
    || sample.retained_indices.len() != report.observation_count
    || sample
      .retained_indices
      .len()
      .checked_add(sample.dropped_observations)
      != Some(sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .any(|i| *i >= sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .collect::<BTreeSet<_>>()
      .len()
      != report.observation_count
    || groups.len() != report.observation_count
    || groups.iter().collect::<BTreeSet<_>>().len() != panel.group_count
    || panel.group_count < 2
    || panel.entity_variable.is_empty()
    || panel.time_variable.as_ref().is_some_and(String::is_empty)
    || report.coefficients.iter().any(|c| !c.value.is_finite())
    || report.covariance_matrix.len() != k
    || report
      .covariance_matrix
      .iter()
      .enumerate()
      .any(|(i, row)| row.len() != k || row.iter().any(|v| !v.is_finite()) || row[i] < 0.0)
    || report.covariance_parameter_names
      != report
        .coefficients
        .iter()
        .map(|c| c.name.clone())
        .collect::<Vec<_>>()
    || report.include_intercept != intercept
    || report
      .covariance_parameter_names
      .iter()
      .map(String::as_str)
      .ne(
        intercept
          .then_some("intercept")
          .into_iter()
          .chain(report.predictors.iter().map(String::as_str))
          .chain(ancillary),
      )
  {
    return Err(failure(
      "panel report provenance/dimensions are inconsistent or weighted; refit an unweighted supported model before storing",
    ));
  }
  Ok(())
}

fn linear_snapshot(
  name: &str,
  state: &LinearRegressionState,
  iv: Option<&tabdat_stats::InstrumentalVariablesProblem>,
) -> Result<EstimateSnapshot, RuntimeError> {
  let result = &state.result;
  let sample = result
    .sample
    .as_ref()
    .ok_or_else(|| failure("fit sample is unavailable; refit before storing"))?;
  let estimator = state.estimator.as_deref().unwrap_or_default();
  let weights = sample.weights.as_deref();
  let variable = state
    .weight_variable
    .as_deref()
    .filter(|v| !v.trim().is_empty());
  let linear_specification = match (estimator, variable, weights, iv) {
    ("ols", None, None, None) => None,
    ("wls" | "gls", Some(variable), Some(w), None)
      if w.len() == result.observation_count() && w.iter().all(|v| v.is_finite() && *v > 0.0) =>
    {
      let variable = variable.to_owned();
      Some(if estimator == "wls" {
        LinearReportSpecification::Wls { variable }
      } else {
        LinearReportSpecification::Gls { variable }
      })
    }
    ("2sls", None, None, Some(problem)) => {
      problem
        .validate()
        .map_err(|error| failure(error.to_string()))?;
      if problem.sample != result.sample
        || problem.outcome != state.outcome
        || problem.include_intercept != state.include_intercept
        || problem.response.len() != result.observation_count()
        || !problem
          .exogenous_names
          .iter()
          .chain(&problem.endogenous_names)
          .eq(&state.predictors)
      {
        return Err(failure(
          "2SLS specification does not match the retained fit",
        ));
      }
      Some(LinearReportSpecification::TwoStageLeastSquares {
        exogenous: problem.exogenous_names.clone(),
        endogenous: problem.endogenous_names.clone(),
        instruments: problem.instrument_names.clone(),
      })
    }
    _ => {
      return Err(failure(
        "linear estimator or weight provenance is unavailable or inconsistent; refit before storing",
      ));
    }
  };
  let n = result.observation_count();
  let k = state.predictors.len() + usize::from(state.include_intercept);
  if n != sample.retained_indices.len()
    || n.checked_add(sample.dropped_observations) != Some(sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .any(|&i| i >= sample.total_observations)
    || sample
      .retained_indices
      .windows(2)
      .any(|pair| pair[0] >= pair[1])
    || sample
      .cluster_groups
      .as_ref()
      .is_some_and(|groups| groups.len() != n)
    || n <= k
    || result.degrees_of_freedom() != n - k
    || result.coefficients.len() != k
    || result.coefficients.iter().any(|c| !c.value.is_finite())
    || result.covariance.matrix.len() != k
    || result
      .covariance
      .matrix
      .iter()
      .enumerate()
      .any(|(i, r)| r.len() != k || r.iter().any(|v| !v.is_finite()) || r[i] < 0.0)
    || result.covariance.parameter_names != result.parameter_names
    || !result
      .coefficients
      .iter()
      .map(|c| &c.name)
      .eq(&result.parameter_names)
    || !state
      .include_intercept
      .then_some("intercept")
      .into_iter()
      .chain(state.predictors.iter().map(String::as_str))
      .eq(result.parameter_names.iter().map(String::as_str))
  {
    return Err(failure(
      "linear sample or inference dimensions do not match the retained fit",
    ));
  }
  let (covariance, df) = match &result.covariance.covariance_type {
    tabdat_stats::CovarianceType::NonRobust => ("nonrobust".into(), result.degrees_of_freedom()),
    tabdat_stats::CovarianceType::RobustHc1 => ("robust".into(), result.degrees_of_freedom()),
    tabdat_stats::CovarianceType::Cluster(variable) => {
      let groups = sample
        .cluster_groups
        .as_ref()
        .ok_or_else(|| failure("cluster provenance is unavailable"))?;
      let count = groups.iter().collect::<BTreeSet<_>>().len();
      let df = count
        .checked_sub(1)
        .filter(|df| *df > 0)
        .ok_or_else(|| failure("cluster inference requires at least two groups"))?;
      (format!("cluster({variable})"), df)
    }
  };
  // Use the original objective and structural IV residuals. Model SS
  // can be negative when the IV residual sum exceeds the outcome TSS.
  let linear_sums_of_squares = match (
    result.fit_statistics.total_sum_of_squares,
    result.fit_statistics.residual_sum_of_squares,
  ) {
    (Some(total), Some(residual))
      if total.is_finite() && total >= 0. && residual.is_finite() && residual >= 0. =>
    {
      Some(LinearSumsOfSquares {
        total,
        residual,
        model: total - residual,
      })
    }
    (None, None) => None,
    _ => {
      return Err(failure(
        "linear total and residual sums of squares must be finite and nonnegative",
      ));
    }
  };
  let likelihood = result
    .fit_statistics
    .log_likelihood
    .filter(|value| estimator == "ols" && value.is_finite());
  Ok(EstimateSnapshot {
    limited_outcome: None,
    linear_specification,
    linear_sums_of_squares,
    panel_poisson: None,
    linear_panel_statistics: None,
    gaussian_log_gee: None,
    panel: None,
    name: name.into(),
    estimator: estimator.into(),
    outcome: state.outcome.clone(),
    linear_design_terms: state.design_terms.clone(),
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
    predictors: state.predictors.clone(),
    include_intercept: state.include_intercept,
    cluster_variable: match &result.covariance.covariance_type {
      tabdat_stats::CovarianceType::Cluster(variable) => Some(variable.clone()),
      _ => None,
    },
    cluster_count: matches!(
      result.covariance.covariance_type,
      tabdat_stats::CovarianceType::Cluster(_)
    )
    .then_some(df + 1),
    covariance,
    covariance_parameter_names: result.covariance.parameter_names.clone(),
    covariance_matrix: result.covariance.matrix.clone(),
    coefficients: result.coefficients.clone(),
    observation_count: result.observation_count(),
    event_count: None,
    sample: sample.clone(),
    reference_distribution: "student_t".into(),
    inference_degrees_of_freedom: Some(df),
    log_likelihood: likelihood,
    log_likelihood_convention: likelihood
      .map(|_| "gaussian_working_model_ml_variance_rss_over_n".into()),
    r_squared: result.r_squared().filter(|v| v.is_finite()),
    mcfadden_r_squared: None,
    root_mse: result.root_mse().filter(|v| v.is_finite()),
    df_residual: Some(result.degrees_of_freedom()),
  })
}

fn snapshot(
  name: &str,
  state: &EstimationState,
  selection: Option<GaussianGeeReportCovariance>,
) -> Result<EstimateSnapshot, RuntimeError> {
  if selection.is_some()
    && !matches!(
      state,
      EstimationState::GaussianGee(_)
        | EstimationState::GaussianLogGee(_)
        | EstimationState::GaussianGeeUnstructured(_)
        | EstimationState::GaussianGeeAr1(_)
        | EstimationState::PoissonGee(_)
    )
  {
    return Err(failure(
      "covariance(working|sandwich) is only available for Gaussian GEE or Poisson GEE reports",
    ));
  }
  let mut report = match state {
    EstimationState::TobitFit(state) => limited::tobit(name, state)?,
    EstimationState::HeckmanMlFit(state) => limited::heckman_ml(name, state)?,
    EstimationState::HeckmanTwoStepFit(state) => limited::heckman_two_step(name, state)?,
    EstimationState::Linear(state) => linear_snapshot(name, state, None)?,
    EstimationState::LinearGmm(fit) | EstimationState::ClusterGmm(fit) => gmm::snapshot(name, fit)?,
    EstimationState::BetweenEffects(state) => linear_panel::between(name, state)?,
    EstimationState::InstrumentalVariables(state) => {
      linear_snapshot(name, &state.linear, Some(&state.problem))?
    }
    EstimationState::Logit(state) | EstimationState::Probit(state) => {
      let result = &state.result;
      let estimator = if matches!(state.result.model, tabdat_stats::BinaryModel::Logit) {
        "logit"
      } else {
        "probit"
      };
      let covariance = if result.cluster.is_some() {
        "cluster_sandwich_g_over_g_minus_1"
      } else if result.robust {
        "robust_sandwich_n_over_n_minus_1"
      } else if estimator == "logit" {
        "model_based_fisher_information"
      } else {
        "model_based_observed_information"
      };
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: None,
        gaussian_log_gee: None,
        panel: None,
        name: name.into(),
        estimator: estimator.into(),
        outcome: result.outcome.clone(),
        linear_design_terms: state.design_terms.clone(),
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
        predictors: result.predictor_names.clone(),
        include_intercept: result.include_intercept,
        covariance: covariance.into(),
        cluster_variable: result.cluster.as_ref().map(|c| c.variable.clone()),
        cluster_count: result.cluster.as_ref().map(|c| c.group_count),
        covariance_parameter_names: result.coefficients.iter().map(|c| c.name.clone()).collect(),
        covariance_matrix: result.covariance.clone(),
        coefficients: result
          .coefficients
          .iter()
          .map(|c| tabdat_stats::CoefficientEstimate {
            name: c.name.clone(),
            value: c.value,
            standard_error: Some(c.standard_error),
            statistic: Some(c.statistic),
            p_value: Some(c.p_value),
          })
          .collect(),
        observation_count: result.observation_count,
        event_count: Some(result.event_count),
        sample: result
          .sample
          .clone()
          .ok_or_else(|| failure("fit sample is unavailable; refit before storing"))?,
        reference_distribution: "asymptotic_standard_normal".into(),
        inference_degrees_of_freedom: None,
        log_likelihood: Some(result.log_likelihood),
        log_likelihood_convention: Some("bernoulli".into()),
        r_squared: None,
        mcfadden_r_squared: Some(result.mcfadden_r_squared),
        root_mse: None,
        df_residual: None,
      }
    }
    EstimationState::ConditionalPoisson(_)
    | EstimationState::GammaPoisson(_)
    | EstimationState::NormalPoisson(_)
    | EstimationState::PoissonGee(_) => panel_poisson::snapshot(name, state, selection)?,
    EstimationState::PoissonFit(state) => {
      let result = &state.result;
      let sample = result
        .sample
        .as_ref()
        .ok_or_else(|| failure("fit sample is unavailable; refit before storing"))?;
      if sample.weights.is_some() {
        return Err(failure("weighted Poisson reports are not installed"));
      }
      let (covariance, correction) = if let Some(cluster) = &result.cluster {
        let groups = sample
          .cluster_groups
          .as_ref()
          .ok_or_else(|| failure("cluster provenance is unavailable"))?;
        let count = groups.iter().collect::<BTreeSet<_>>().len();
        if count != cluster.group_count || count < 2 {
          return Err(failure(
            "cluster provenance is inconsistent; refit before storing",
          ));
        }
        (
          "cluster_sandwich_g_over_g_minus_1",
          count as f64 / (count - 1) as f64,
        )
      } else if result.robust {
        let n = result.observation_count;
        if n < 2 {
          return Err(failure(
            "robust covariance requires at least two observations",
          ));
        }
        (
          "robust_sandwich_n_over_n_minus_1",
          n as f64 / (n - 1) as f64,
        )
      } else {
        ("model_based_poisson_information", 1.0)
      };
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: None,
        gaussian_log_gee: None,
        panel: None,
        name: name.into(),
        estimator: "poisson".into(),
        outcome: result.outcome.clone(),
        linear_design_terms: Vec::new(),
        nls_model: None,
        nls_centered_r_squared: None,
        nls_covariance_correction: None,
        poisson_offset_variable: result.offset_variable.clone(),
        poisson_offset_coefficient: result.offset_variable.as_ref().map(|_| 1.0),
        poisson_exposure_variable: result.exposure_variable.clone(),
        poisson_exposure_coefficient: result.exposure_variable.as_ref().map(|_| 1.0),
        poisson_null_log_likelihood: Some(result.null_log_likelihood),
        poisson_null_model: Some(
          if result.exposure_variable.is_some() {
            if result.include_intercept {
              "intercept_only_with_same_fixed_log_exposure"
            } else {
              "all_coefficients_zero_with_same_fixed_log_exposure"
            }
          } else {
            match (result.offset_variable.is_some(), result.include_intercept) {
              (true, true) => "intercept_only_with_same_fixed_offset",
              (true, false) => "all_coefficients_zero_with_same_fixed_offset",
              (false, true) => "intercept_only_estimated_mean",
              (false, false) => "unit_mean_all_coefficients_zero",
            }
          }
          .into(),
        ),
        poisson_covariance_correction: Some(correction),
        poisson_mcfadden_r_squared: result
          .mcfadden_r_squared
          .is_finite()
          .then_some(result.mcfadden_r_squared),
        poisson_zero_count: Some(result.zero_count),
        poisson_count_sum: Some(result.count_sum),
        nb2: None,
        predictors: result.predictor_names.clone(),
        include_intercept: result.include_intercept,
        covariance: covariance.into(),
        cluster_variable: result.cluster.as_ref().map(|c| c.variable.clone()),
        cluster_count: result.cluster.as_ref().map(|c| c.group_count),
        covariance_parameter_names: result.coefficients.iter().map(|c| c.name.clone()).collect(),
        covariance_matrix: result.covariance.clone(),
        coefficients: result
          .coefficients
          .iter()
          .map(|c| tabdat_stats::CoefficientEstimate {
            name: c.name.clone(),
            value: c.value,
            standard_error: Some(c.standard_error),
            statistic: c.statistic,
            p_value: c.p_value,
          })
          .collect(),
        observation_count: result.observation_count,
        event_count: None,
        sample: sample.clone(),
        reference_distribution: "asymptotic_standard_normal".into(),
        inference_degrees_of_freedom: None,
        log_likelihood: Some(result.log_likelihood),
        log_likelihood_convention: Some("poisson_count_pmf".into()),
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: None,
        df_residual: Some(result.df_residual),
      }
    }
    EstimationState::NegativeBinomialFit(state) => {
      let result = &state.result;
      let sample = result
        .sample
        .as_ref()
        .ok_or_else(|| failure("fit sample is unavailable; refit before storing"))?;
      if sample.weights.is_some() {
        return Err(failure("weighted NB2 reports are not installed"));
      }
      let mean_parameters = result.coefficients.len();
      let joint_parameters = mean_parameters + 1;
      if result.covariance.len() != joint_parameters
        || result.covariance.iter().enumerate().any(|(i, row)| {
          row.len() != joint_parameters || row.iter().any(|v| !v.is_finite()) || row[i] < 0.0
        })
        || result.observation_count != sample.retained_indices.len()
        || result
          .coefficients
          .iter()
          .any(|c| !c.value.is_finite() || !c.standard_error.is_finite())
        || !result.log_likelihood.is_finite()
        || !result.null_log_likelihood.is_finite()
        || !result.dispersion.alpha.is_finite()
        || result.dispersion.alpha <= 0.0
        || !result.dispersion.log_alpha.is_finite()
        || !result.dispersion.log_alpha_standard_error.is_finite()
        || result.dispersion.log_alpha_standard_error < 0.0
        || !result.dispersion.alpha_standard_error.is_finite()
        || !result.mcfadden_r_squared.is_finite()
      {
        return Err(failure(
          "NB2 joint fit provenance/dimensions are inconsistent; refit before storing",
        ));
      }
      let (covariance, correction) = if let Some(cluster) = &result.cluster {
        let groups = sample
          .cluster_groups
          .as_ref()
          .ok_or_else(|| failure("cluster provenance is unavailable"))?;
        let count = groups.iter().collect::<BTreeSet<_>>().len();
        if count != cluster.group_count || count < 2 {
          return Err(failure(
            "cluster provenance is inconsistent; refit before storing",
          ));
        }
        (
          "cluster_joint_score_sandwich_g_over_g_minus_1",
          count as f64 / (count - 1) as f64,
        )
      } else if result.robust {
        let n = result.observation_count;
        if n < 2 {
          return Err(failure(
            "robust covariance requires at least two observations",
          ));
        }
        (
          "robust_joint_score_sandwich_n_over_n_minus_1",
          n as f64 / (n - 1) as f64,
        )
      } else {
        ("model_based_joint_observed_information", 1.0)
      };
      let mut coefficients: Vec<_> = result
        .coefficients
        .iter()
        .map(|c| tabdat_stats::CoefficientEstimate {
          name: c.name.clone(),
          value: c.value,
          standard_error: Some(c.standard_error),
          statistic: c.statistic,
          p_value: c.p_value,
        })
        .collect();
      coefficients.push(tabdat_stats::CoefficientEstimate {
        name: "lnalpha".into(),
        value: result.dispersion.log_alpha,
        standard_error: Some(result.dispersion.log_alpha_standard_error),
        // The retained dispersion test is a one-sided boundary LR, not a
        // two-sided normal-Wald statistic, so no z/p is invented here.
        statistic: None,
        p_value: None,
      });
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: None,
        gaussian_log_gee: None,
        panel: None,
        name: name.into(),
        estimator: "nb2".into(),
        outcome: result.outcome.clone(),
        linear_design_terms: Vec::new(),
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
        nb2: Some(Nb2EstimateDetails {
          offset_variable: result.offset_variable.clone(),
          exposure_variable: result.exposure_variable.clone(),
          covariance_correction: correction,
          zero_count: result.zero_count,
          count_sum: result.count_sum,
          null_model: if result.exposure_variable.is_some() {
            if result.include_intercept {
              "intercept_only_with_same_fixed_log_exposure_refit_alpha"
            } else {
              "unit_mean_with_same_fixed_log_exposure_refit_alpha"
            }
          } else {
            match (result.offset_variable.is_some(), result.include_intercept) {
              (true, true) => "intercept_only_with_same_fixed_offset_refit_alpha",
              (true, false) => "unit_mean_with_same_fixed_offset_refit_alpha",
              (false, true) => "intercept_only_estimated_mean_refit_alpha",
              (false, false) => "unit_mean_all_coefficients_zero_refit_alpha",
            }
          }
          .into(),
          null_log_likelihood: result.null_log_likelihood,
          null_alpha: result.null_alpha,
          mcfadden_r_squared: result.mcfadden_r_squared,
          alpha: result.dispersion.alpha,
          alpha_standard_error: result.dispersion.alpha_standard_error,
          alpha_confidence_lower: result.dispersion.alpha_confidence_lower,
          alpha_confidence_upper: result.dispersion.alpha_confidence_upper,
          dispersion_test: result.dispersion_test.clone(),
        }),
        predictors: result.predictor_names.clone(),
        include_intercept: result.include_intercept,
        covariance: covariance.into(),
        cluster_variable: result.cluster.as_ref().map(|c| c.variable.clone()),
        cluster_count: result.cluster.as_ref().map(|c| c.group_count),
        covariance_parameter_names: coefficients.iter().map(|c| c.name.clone()).collect(),
        covariance_matrix: result.covariance.clone(),
        coefficients,
        observation_count: result.observation_count,
        event_count: None,
        sample: sample.clone(),
        reference_distribution: "asymptotic_standard_normal".into(),
        inference_degrees_of_freedom: None,
        log_likelihood: Some(result.log_likelihood),
        log_likelihood_convention: Some("nb2_count_pmf".into()),
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: None,
        df_residual: Some(result.df_residual),
      }
    }
    EstimationState::FixedEffects(state) => {
      let result = &state.result;
      let fit = &result.within;
      let inference = linear_panel::within_inference(result)?;
      let clustered = inference.cluster.is_some();
      let coefficients = inference.coefficients;
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: Some(linear_panel::within(result)?),
        gaussian_log_gee: None,
        panel: Some(PanelEstimateProvenance {
          linear_cluster: inference.cluster,
          pooled_pivot: None,
          sandwich_adjustment: None,
          entity_variable: result.entity_variable.clone(),
          time_variable: Some(state.time_variable.clone()),
          group_count: result.effects.len(),
          intercept_convention: "observation_weighted_zero_effects".into(),
        }),
        name: name.into(),
        estimator: "within_fixed_effects".into(),
        outcome: result.outcome.clone(),
        linear_design_terms: Vec::new(),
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
        predictors: fit.parameter_names.clone(),
        include_intercept: !clustered,
        covariance: if clustered {
          "unit_cluster_within_slopes_cr1"
        } else {
          "model_based_within_fe_normalized_levels"
        }
        .into(),
        cluster_variable: clustered.then(|| result.entity_variable.clone()),
        cluster_count: clustered.then_some(result.effects.len()),
        covariance_parameter_names: coefficients.iter().map(|c| c.name.clone()).collect(),
        covariance_matrix: inference.matrix,
        coefficients,
        observation_count: fit.observation_count(),
        event_count: None,
        sample: fit
          .sample
          .clone()
          .ok_or_else(|| failure("FE fit sample is unavailable; refit before storing"))?,
        reference_distribution: "student_t".into(),
        inference_degrees_of_freedom: Some(inference.df),
        log_likelihood: None,
        log_likelihood_convention: None,
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: None,
        df_residual: Some(fit.degrees_of_freedom()),
      }
    }
    EstimationState::RandomEffects(state) => {
      use tabdat_stats::RandomEffectsComponentMethod as Method;
      let result = &state.result;
      let fit = &result.gls;
      let cluster = linear_panel::re_cluster(result)?;
      if fit.parameter_names.first().map(String::as_str) != Some("intercept")
        || (result.ml.is_some() != (result.component_method == Method::GaussianMarginalMl))
        || result
          .ml
          .as_ref()
          .is_some_and(|ml| !ml.log_likelihood.is_finite())
      {
        return Err(failure(
          "RE method/intercept provenance is unavailable or inconsistent; refit before storing",
        ));
      }
      let estimator = match result.component_method {
        Method::SwamyArora => "swamy_arora_random_effects_gls",
        Method::EqualGroupBetween => "equal_group_between_random_effects_gls",
        Method::GaussianMarginalMl => "gaussian_random_intercept_marginal_ml",
      };
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: linear_panel::random_effects(result)?,
        gaussian_log_gee: None,
        panel: Some(PanelEstimateProvenance {
          linear_cluster: cluster,
          pooled_pivot: None,
          sandwich_adjustment: None,
          entity_variable: result.entity_variable.clone(),
          time_variable: Some(state.time_variable.clone()),
          group_count: result.group_count,
          intercept_convention: "population_mean_intercept".into(),
        }),
        name: name.into(),
        estimator: estimator.into(),
        outcome: result.outcome.clone(),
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
        linear_design_terms: Vec::new(),
        predictors: result.predictor_names.clone(),
        include_intercept: true,
        covariance: match (result.ml.is_some(), cluster.is_some()) {
          (true, true) => "unit_cluster_joint_ml_scores_observed_bread",
          (false, true) => "unit_cluster_quasi_gls_cr1",
          (true, false) => "model_based_observed_marginal_information",
          (false, false) => "model_based_quasi_gls_rss_over_n_minus_k",
        }
        .into(),
        cluster_variable: cluster.map(|_| result.entity_variable.clone()),
        cluster_count: cluster.map(|_| result.group_count),
        covariance_parameter_names: fit.covariance.parameter_names.clone(),
        covariance_matrix: fit.covariance.matrix.clone(),
        coefficients: fit.coefficients.clone(),
        observation_count: fit.observation_count(),
        event_count: None,
        sample: fit
          .sample
          .clone()
          .ok_or_else(|| failure("RE fit sample is unavailable; refit before storing"))?,
        reference_distribution: "asymptotic_standard_normal".into(),
        inference_degrees_of_freedom: None,
        log_likelihood: result.ml.as_ref().map(|ml| ml.log_likelihood),
        log_likelihood_convention: result
          .ml
          .as_ref()
          .map(|_| "gaussian_random_intercept_marginal_ml_full_constants".into()),
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: None,
        df_residual: Some(fit.degrees_of_freedom()),
      }
    }
    EstimationState::GaussianGee(_) | EstimationState::GaussianLogGee(_) => {
      let (result, log) = match state {
        EstimationState::GaussianGee(fit) => (fit.as_ref(), None),
        EstimationState::GaussianLogGee(fit) => {
          validate_gaussian_log_gee(fit)?;
          (&fit.fit, Some(fit))
        }
        _ => unreachable!(),
      };
      let selected = selection.ok_or_else(|| failure("Gaussian GEE has two covariance inferences; use estimates store NAME, covariance(working) or covariance(sandwich)"))?;
      let independent = result.correlation == tabdat_stats::GaussianGeeCorrelation::Independent;
      let estimator = if log.is_some() {
        "gaussian_log_independent_gee"
      } else if independent {
        "gaussian_independent_gee"
      } else {
        "gaussian_exchangeable_gee"
      };
      let (inference, covariance, clustered) = match selected {
        GaussianGeeReportCovariance::Working => (
          &result.working,
          if log.is_some() {
            "rss_over_n_times_inverse_j_prime_j"
          } else if independent {
            "working_gaussian_independent"
          } else {
            "working_gaussian_exchangeable"
          },
          false,
        ),
        GaussianGeeReportCovariance::Sandwich if log.is_some() => {
          (&result.sandwich, "group_scores_G_over_G_minus_1", true)
        }
        GaussianGeeReportCovariance::Sandwich => (
          &result.sandwich,
          if result.sandwich.group_adjustment.is_some() {
            "unit_sandwich_G_over_G_minus_1"
          } else {
            "unit_sandwich_uncorrected"
          },
          true,
        ),
      };
      if inference.coefficients.first().map(|c| c.name.as_str()) != Some("_cons") {
        return Err(failure(
          "Gaussian GEE intercept provenance is unavailable; refit before storing",
        ));
      }
      let coefficients: Vec<_> = inference
        .coefficients
        .iter()
        .enumerate()
        .map(|(i, c)| tabdat_stats::CoefficientEstimate {
          name: if i == 0 {
            "intercept".into()
          } else {
            c.name.clone()
          },
          value: c.value,
          standard_error: Some(c.standard_error),
          statistic: Some(c.statistic),
          p_value: Some(c.p_value),
        })
        .collect();
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: None,
        gaussian_log_gee: log.map(|fit| GaussianLogGeeDetails {
          working_scale: result.phi,
          covariance_correction: if clustered {
            fit.sandwich_correction
          } else {
            1.0
          },
        }),
        panel: Some(PanelEstimateProvenance {
          linear_cluster: None,
          pooled_pivot: None,
          sandwich_adjustment: inference.group_adjustment,
          entity_variable: result.entity_variable.clone(),
          time_variable: None,
          group_count: result.group_count,
          intercept_convention: if log.is_some() {
            "population_log_mean"
          } else {
            "population_mean_intercept"
          }
          .into(),
        }),
        name: name.into(),
        estimator: estimator.into(),
        outcome: result.outcome.clone(),
        linear_design_terms: Vec::new(),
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
        predictors: result.predictor_names.clone(),
        include_intercept: true,
        covariance: covariance.into(),
        cluster_variable: clustered.then(|| result.entity_variable.clone()),
        cluster_count: clustered.then_some(result.group_count),
        covariance_parameter_names: coefficients.iter().map(|c| c.name.clone()).collect(),
        covariance_matrix: inference.covariance.clone(),
        coefficients,
        observation_count: result.observation_count,
        event_count: None,
        sample: result.sample.clone(),
        reference_distribution: "asymptotic_standard_normal".into(),
        inference_degrees_of_freedom: None,
        log_likelihood: None,
        log_likelihood_convention: None,
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: None,
        df_residual: None,
      }
    }
    EstimationState::GaussianGeeUnstructured(_) | EstimationState::GaussianGeeAr1(_) => {
      let (result, estimator, working_label) = match state {
        EstimationState::GaussianGeeUnstructured(result) if result.pooled_pivot.is_some() => (
          result.as_ref(),
          "gaussian_pooled_pivot_unstructured_gee",
          "working_gaussian_pooled_pivot",
        ),
        EstimationState::GaussianGeeUnstructured(result) => (
          result.as_ref(),
          "gaussian_period_standardized_unstructured_gee",
          "working_gaussian_unstructured",
        ),
        EstimationState::GaussianGeeAr1(result) => {
          (&result.fit, "gaussian_ar1_gee", "working_gaussian_ar1")
        }
        _ => unreachable!(),
      };
      let selected = selection.ok_or_else(|| failure("Gaussian GEE has two covariance inferences; use estimates store NAME, covariance(working) or covariance(sandwich)"))?;
      let (inference, covariance, clustered) = match selected {
        GaussianGeeReportCovariance::Working => (&result.working, working_label, false),
        GaussianGeeReportCovariance::Sandwich => (
          &result.sandwich,
          if result.sandwich.group_adjustment.is_some() {
            "unit_sandwich_G_over_G_minus_1"
          } else {
            "unit_sandwich_uncorrected"
          },
          true,
        ),
      };
      if inference.coefficients.first().map(|c| c.name.as_str()) != Some("_cons") {
        return Err(failure(
          "Gaussian GEE intercept provenance is unavailable; refit before storing",
        ));
      }
      let coefficients: Vec<_> = inference
        .coefficients
        .iter()
        .enumerate()
        .map(|(i, c)| tabdat_stats::CoefficientEstimate {
          name: if i == 0 {
            "intercept".into()
          } else {
            c.name.clone()
          },
          value: c.value,
          standard_error: Some(c.standard_error),
          statistic: Some(c.statistic),
          p_value: Some(c.p_value),
        })
        .collect();
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: None,
        gaussian_log_gee: None,
        panel: Some(PanelEstimateProvenance {
          linear_cluster: None,
          pooled_pivot: result.pooled_pivot.clone(),
          sandwich_adjustment: inference.group_adjustment,
          entity_variable: result.entity_variable.clone(),
          time_variable: Some(result.time_variable.clone()),
          group_count: result.group_count,
          intercept_convention: "population_mean_intercept".into(),
        }),
        name: name.into(),
        estimator: estimator.into(),
        outcome: result.outcome.clone(),
        linear_design_terms: Vec::new(),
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
        predictors: result.predictor_names.clone(),
        include_intercept: true,
        covariance: covariance.into(),
        cluster_variable: clustered.then(|| result.entity_variable.clone()),
        cluster_count: clustered.then_some(result.group_count),
        covariance_parameter_names: coefficients.iter().map(|c| c.name.clone()).collect(),
        covariance_matrix: inference.covariance.clone(),
        coefficients,
        observation_count: result.observation_count,
        event_count: None,
        sample: result.sample.clone(),
        reference_distribution: "asymptotic_standard_normal".into(),
        inference_degrees_of_freedom: None,
        log_likelihood: None,
        log_likelihood_convention: None,
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: None,
        df_residual: None,
      }
    }
    EstimationState::NonlinearFit(result) => {
      let gaussian = result.gaussian.as_ref();
      if let Some(g) = gaussian {
        validate_gaussian_nls(result, g)?;
      }
      EstimateSnapshot {
        limited_outcome: None,
        linear_specification: None,
        linear_sums_of_squares: None,
        panel_poisson: None,
        linear_panel_statistics: None,
        gaussian_log_gee: None,
        panel: None,
        name: name.into(),
        estimator: if gaussian.is_some() {
          "gaussian_nls"
        } else {
          "nls"
        }
        .into(),
        outcome: result.model.outcome.clone(),
        linear_design_terms: Vec::new(),
        nls_model: Some(result.model.clone()),
        nls_centered_r_squared: result.centered_r_squared.filter(|v| v.is_finite()),
        nls_covariance_correction: Some(result.covariance_correction),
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
        predictors: result.model.predictor_names.clone(),
        // NLS has no implicit intercept; the formula alone defines its parameters.
        include_intercept: false,
        covariance: result.covariance_name().into(),
        cluster_variable: None,
        cluster_count: None,
        covariance_parameter_names: gaussian
          .map_or(&result.model.parameter_names, |g| &g.joint_parameter_names)
          .clone(),
        covariance_matrix: gaussian
          .map_or(&result.covariance_matrix, |g| &g.joint_covariance_matrix)
          .clone(),
        coefficients: result
          .coefficients
          .iter()
          .chain(gaussian.map(|g| &g.sigma))
          .map(|c| tabdat_stats::CoefficientEstimate {
            name: c.name.clone(),
            value: c.value,
            standard_error: Some(c.standard_error),
            statistic: c.statistic,
            p_value: c.p_value,
          })
          .collect(),
        observation_count: result.observation_count,
        event_count: None,
        sample: result.sample.clone(),
        reference_distribution: if gaussian.is_some() {
          "asymptotic_standard_normal"
        } else {
          "approximate_student_t"
        }
        .into(),
        inference_degrees_of_freedom: gaussian
          .is_none()
          .then_some(result.residual_degrees_of_freedom),
        log_likelihood: gaussian.map(|g| g.log_likelihood),
        log_likelihood_convention: gaussian
          .map(|_| "gaussian_working_model_ml_variance_rss_over_n".into()),
        // The existing table labels this field as OLS R-squared.
        r_squared: None,
        mcfadden_r_squared: None,
        root_mse: Some(result.root_mean_squared_error),
        df_residual: Some(result.residual_degrees_of_freedom),
      }
    }
    _ => {
      return Err(failure(
        "store supports OLS, WLS, diagonal GLS, 2SLS, linear IV GMM, logit, probit, Tobit, Heckman ML or two-step, Poisson, NB2, NLS, FE/RE, between, panel Poisson and explicitly selected Gaussian or Poisson GEE reports",
      ));
    }
  };
  validate_panel_report(&report)?;
  for coefficient in &mut report.coefficients {
    coefficient.standard_error = coefficient.standard_error.filter(|v| v.is_finite());
    coefficient.statistic = coefficient.statistic.filter(|v| v.is_finite());
    coefficient.p_value = coefficient.p_value.filter(|v| v.is_finite());
  }
  if report.coefficients.len() > MAX_COMPARISON_TERMS {
    return Err(failure("store supports at most 64 coefficients per report"));
  }
  if report
    .coefficients
    .iter()
    .map(|c| &c.name)
    .collect::<BTreeSet<_>>()
    .len()
    != report.coefficients.len()
  {
    return Err(failure(
      "coefficient names are ambiguous; rename the conflicting predictor and refit before storing",
    ));
  }
  Ok(report)
}

/// The historical comparison counts OLS coefficients without a profiled
/// residual-variance parameter. Keep this opt-in convention explicit.
fn criteria(report: &EstimateSnapshot) -> Result<EstimateCriteria, RuntimeError> {
  let k = report.covariance_parameter_names.len();
  let (parameter_count, convention) = match report.estimator.as_str() {
    "ols" if report.covariance == "nonrobust" => {
      (k, "ols_coefficients_excluding_profiled_variance")
    }
    "logit" | "probit" if report.covariance.starts_with("model_based_") => {
      (k, "bernoulli_coefficients")
    }
    "tobit" => (k, "tobit_beta_and_lnsigma"),
    "heckman_ml" => (k, "joint_outcome_selection_lnsigma_athrho"),
    "heckman_two_step" => {
      let stage = report
        .selection_stage()
        .ok_or_else(|| failure("two-step selection report is incomplete"))?;
      (
        k + stage.selection_coefficients.len(),
        "two_step_augmented_outcome_and_probit",
      )
    }
    _ => {
      return Err(failure(
        "criteria supports classical OLS, model-based logit or probit, Tobit and Heckman reports",
      ));
    }
  };
  let (aic, bic) = if let Some(ll) = report.log_likelihood {
    let k = parameter_count as f64;
    let aic = 2.0 * k - 2.0 * ll;
    let bic = (report.observation_count as f64).ln() * k - 2.0 * ll;
    if !aic.is_finite() || !bic.is_finite() {
      return Err(failure("nonfinite information criterion"));
    }
    (Some(aic), Some(bic))
  } else {
    (None, None)
  };
  Ok(EstimateCriteria {
    name: report.name.clone(),
    parameter_count,
    parameter_count_convention: convention.into(),
    aic,
    bic,
  })
}

impl Session {
  pub(crate) fn execute_estimates(
    &mut self,
    command: &EstimatesCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    command.validate().map_err(failure)?;
    match command {
      EstimatesCommand::Store(name) | EstimatesCommand::StoreGaussianGee { name, .. } => {
        if self.stored_estimates.contains_key(name) {
          return Err(failure(
            "name already stored; use estimates drop NAME before deliberately reusing it",
          ));
        }
        if self.stored_estimates.len() == MAX_STORED_ESTIMATES {
          return Err(failure(
            "at most 32 reports can be stored; drop an unneeded name first",
          ));
        }
        let state = self.estimation.as_ref().ok_or_else(|| {
          failure("store requires a successful current supported fit; Gaussian GEE and Poisson GEE require covariance(working|sandwich)")
        })?;
        let selection = match command {
          EstimatesCommand::StoreGaussianGee { covariance, .. } => Some(*covariance),
          _ => None,
        };
        let report = snapshot(name, state, selection)?;
        let estimator = report.estimator.clone();
        self.stored_estimates.insert(name.clone(), report);
        Ok(ExecutionResult::EstimateStore(EstimateStoreResult {
          name: name.clone(),
          estimator,
          stored_count: self.stored_estimates.len(),
        }))
      }
      EstimatesCommand::Table(names)
      | EstimatesCommand::TableCriteria(names)
      | EstimatesCommand::TableInto { reports: names, .. }
      | EstimatesCommand::Drop(names) => {
        // Validate the whole request before even a multi-name drop can mutate.
        for name in names {
          if !self.stored_estimates.contains_key(name) {
            return Err(failure(format!(
              "unknown stored estimate: {name}; store it first"
            )));
          }
        }
        if matches!(command, EstimatesCommand::Drop(_)) {
          for name in names {
            self.stored_estimates.remove(name);
          }
          return Ok(ExecutionResult::EstimateDrop(EstimateDropResult {
            names: names.clone(),
            stored_count: self.stored_estimates.len(),
          }));
        }
        let models: Vec<_> = names
          .iter()
          .map(|name| self.stored_estimates[name].clone())
          .collect();
        let mut parameter_names = Vec::new();
        for model in &models {
          for coefficient in &model.coefficients {
            if !parameter_names.contains(&coefficient.name) {
              parameter_names.push(coefficient.name.clone());
            }
          }
        }
        // ML ancillary coordinates are distinct from outcome and selection
        // parameters, even if a regressor has the same spelling.
        let ancillary = if models.iter().any(|r| r.joint_selection().is_some()) {
          2
        } else {
          0
        };
        if parameter_names.len() + EstimateSnapshot::selection_names(&models).len() + ancillary
          > MAX_COMPARISON_TERMS
        {
          return Err(failure(
            "comparison union exceeds 64 coefficients; request fewer models",
          ));
        }
        let criteria = matches!(command, EstimatesCommand::TableCriteria(_))
          .then(|| models.iter().map(criteria).collect::<Result<Vec<_>, _>>())
          .transpose()?;
        let coefficient_table = if let EstimatesCommand::TableInto { table_name, .. } = command {
          if self.named_tables.contains_key(table_name) {
            return Err(failure(format!("table already exists: {table_name}")));
          }
          if self.backend.is_none() {
            self.backend = Some(DuckDbBackend::new()?);
          }
          let dataset = self
            .backend
            .as_mut()
            .ok_or(RuntimeError::BackendInitialization)?
            .create_estimate_table(table_name, &models)
            .map_err(|_| failure("could not publish stored coefficients"))?;
          self
            .named_tables
            .insert(table_name.clone(), dataset.clone());
          Some(dataset)
        } else {
          None
        };
        Ok(ExecutionResult::EstimateTable(EstimateTableResult {
          coefficient_table,
          criteria,
          models,
          parameter_names,
        }))
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn gaussian_nls_snapshot_rejects_inconsistent_samples_and_joint_blocks() {
    let fit = tabdat_stats::fit_gaussian_nls(
      &tabdat_stats::NlsModel {
        outcome: "y".into(),
        predictor_names: vec![],
        parameter_names: vec!["m".into()],
        expression: tabdat_stats::NlsExpression::Parameter(0),
      },
      &[1., 2., 4.],
      &[vec![], vec![], vec![]],
      &[1.],
      &tabdat_stats::EstimationSample::all_retained(3),
      true,
    )
    .unwrap();
    let store = |r| snapshot("model", &EstimationState::NonlinearFit(Box::new(r)), None);
    assert!(store(fit.clone()).is_ok());
    for change in 0..8 {
      let mut bad = fit.clone();
      let g = bad.gaussian.as_mut().unwrap();
      match change {
        0 => bad.sample.retained_indices.swap(0, 1),
        1 => bad.sample.dropped_observations = usize::MAX,
        2 => bad.covariance_correction = 1.,
        3 => g.joint_covariance_matrix[0].clear(),
        4 => g.joint_covariance_matrix[1][0] += 1.,
        5 => g.sigma.standard_error += 1.,
        6 => g.joint_parameter_names.swap(0, 1),
        _ => bad.coefficients[0].value = f64::NAN,
      }
      assert!(store(bad).is_err(), "accepted corruption {change}");
    }
  }

  fn problem() -> tabdat_stats::EstimationProblem {
    let rows: Vec<_> =
      include_str!("../../../tests/fixtures/mma24_household_mixed_report/balanced/input.csv")
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .collect();
    let sample = tabdat_stats::EstimationSample::new(
      (0..rows.len()).collect(),
      rows.len(),
      0,
      None,
      Some(rows.iter().map(|r| r[8].to_owned()).collect()),
    )
    .unwrap();
    tabdat_stats::EstimationProblem::new(
      "lnexp12m",
      ["lnhhexp", "age", "sex", "hhsize", "farm", "educ"]
        .map(str::to_owned)
        .to_vec(),
      rows.iter().map(|r| r[1].parse().unwrap()).collect(),
      rows
        .iter()
        .map(|r| [7, 2, 3, 4, 5, 6].map(|j| r[j].parse().unwrap()).to_vec())
        .collect(),
    )
    .unwrap()
    .with_sample(sample)
  }
  #[test]
  fn inconsistent_weight_metadata_and_damaged_inference_fail_before_storage() {
    let mut p = problem();
    let n = p.response.len();
    let sample = p.sample.as_mut().unwrap();
    sample.weights = Some(vec![2.0; n]);
    sample.cluster_groups = None;
    let original = LinearRegressionState {
      estimator: Some("wls".into()),
      weight_variable: Some("w".into()),
      outcome: p.outcome.clone(),
      predictors: p.predictor_names.clone(),
      predictor_design: p.design_matrix.clone(),
      include_intercept: true,
      design_terms: Vec::new(),
      result: tabdat_stats::fit_least_squares(&p).unwrap(),
    };
    linear_snapshot("valid", &original, None).unwrap();
    for mode in 0..15 {
      let mut state = original.clone();
      let sample = state.result.sample.as_mut().unwrap();
      match mode {
        0 => state.weight_variable = None,
        1 => state.estimator = Some("ols".into()),
        2 => state.estimator = None,
        3 => sample.weights = None,
        4 => sample.weights.as_mut().unwrap()[0] = -0.1,
        5 => {
          sample.weights.as_mut().unwrap().pop();
        }
        6 => sample.retained_indices[1] = 0,
        7 => sample.dropped_observations = usize::MAX,
        8 => state.result.covariance.matrix[0][0] = -1.0,
        9 => state.result.covariance.parameter_names.swap(0, 1),
        10 => state.result.coefficients[0].name = "wrong".into(),
        11 => state.predictors.swap(0, 1),
        12 => state.result.fit_statistics.total_sum_of_squares = Some(f64::INFINITY),
        13 => state.result.fit_statistics.residual_sum_of_squares = Some(-1.),
        _ => state.result.fit_statistics.total_sum_of_squares = None,
      }
      let mut session = Session::new();
      session.estimation = Some(EstimationState::Linear(Box::new(state)));
      let before = session.state();
      assert!(
        session
          .execute(Command::Estimates {
            command: EstimatesCommand::Store("damaged".into()),
          })
          .is_err(),
        "case {mode}"
      );
      assert_eq!(session.state(), before);
      assert!(session.backend.is_none());
    }
  }

  #[test]
  fn gaussian_log_gee_reports_reject_inconsistent_owned_results() {
    let p = problem().with_intercept_name("_cons");
    let result = tabdat_stats::fit_gaussian_log_gee(&p, "commune").unwrap();
    let mut s = Session::new();
    let command = Command::Estimates {
      command: EstimatesCommand::StoreGaussianGee {
        name: "selected".into(),
        covariance: GaussianGeeReportCovariance::Sandwich,
      },
    };
    for kind in 0..15 {
      let mut bad = result.clone();
      let r = &mut bad.fit;
      match kind {
        0 => r.working.coefficients[0].value += 1.0,
        1 => {
          r.sandwich.coefficients.pop().unwrap();
        }
        2 => r.sandwich.coefficients[0].statistic += 1.0,
        3 => r.working.covariance[0][0] += 0.1,
        4 => r.sandwich.covariance[1][0] += 0.1,
        5 => r.sandwich.coefficients[0].p_value += 0.1,
        6 => r.sample.retained_indices.swap(0, 1),
        7 => r.sample.cluster_groups.as_mut().unwrap()[0] = "extra".into(),
        8 => r.phi = 0.0,
        9 => r.rho = 0.01,
        10 => r.fitted_means[0] = -1.0,
        11 => r.maximum_group_size += 1,
        12 => r.predictor_names.swap(0, 1),
        13 => bad.sandwich_correction = 1.0,
        _ => r.max_abs_scaled_score = 0.01,
      }
      s.estimation = Some(EstimationState::GaussianLogGee(Box::new(bad)));
      let before = s.state();
      assert!(s.execute(command.clone()).is_err(), "case {kind}");
      assert_eq!(s.state(), before);
    }
    s.estimation = Some(EstimationState::GaussianLogGee(Box::new(result)));
    s.execute(command).unwrap();
    assert!(s.backend.is_none());
  }

  fn states() -> Vec<EstimationState> {
    let p = problem();
    vec![
      EstimationState::FixedEffects(Box::new(FixedEffectsState {
        time_variable: "source_row".into(),
        entity_data_type: "BIGINT".into(),
        result: tabdat_stats::fit_fixed_effects(&p, "commune", false).unwrap(),
      })),
      EstimationState::RandomEffects(Box::new(RandomEffectsState {
        time_variable: "source_row".into(),
        entity_data_type: "BIGINT".into(),
        result: tabdat_stats::fit_random_effects_equal_group_between(&p, "commune").unwrap(),
        unit_predictions: Vec::new(),
        hausman_problem: None,
      })),
      // Match the installed GEE frontend's explicit intercept label.
      EstimationState::GaussianGee(Box::new(
        tabdat_stats::fit_gaussian_gee(
          &p.clone().with_intercept_name("_cons"),
          "commune",
          &Default::default(),
        )
        .unwrap(),
      )),
    ]
  }
  fn request(state: &EstimationState) -> EstimatesCommand {
    if matches!(
      state,
      EstimationState::GaussianGee(_)
        | EstimationState::GaussianGeeUnstructured(_)
        | EstimationState::GaussianGeeAr1(_)
    ) {
      EstimatesCommand::StoreGaussianGee {
        name: "owned".into(),
        covariance: GaussianGeeReportCovariance::Working,
      }
    } else {
      EstimatesCommand::Store("owned".into())
    }
  }
  #[test]
  fn table_into_rolls_back_an_invalid_later_value_and_allows_a_retry_without_data() {
    let mut s = Session::new();
    s.estimation = Some(states().into_iter().next().unwrap());
    s.execute(Command::Estimates {
      command: request(s.estimation.as_ref().unwrap()),
    })
    .unwrap();
    let stored = s.stored_estimates.get_mut("owned").unwrap();
    let last = stored.coefficients.last_mut().unwrap();
    let value = last.value;
    last.value = f64::INFINITY;
    let before = s.state();
    let into = Command::Estimates {
      command: EstimatesCommand::TableInto {
        reports: vec!["owned".into()],
        table_name: "copy".into(),
      },
    };
    assert!(s.execute(into.clone()).is_err());
    assert_eq!(s.state(), before);
    s.stored_estimates
      .get_mut("owned")
      .unwrap()
      .coefficients
      .last_mut()
      .unwrap()
      .value = value;
    let ExecutionResult::EstimateTable(result) = s.execute(into).unwrap() else {
      panic!()
    };
    assert_eq!(
      result.coefficient_table.unwrap().row_count as usize,
      result.models[0].coefficients.len()
    );
    assert!(s.active_dataset.is_none());
  }

  #[test]
  fn owned_panel_store_and_table_need_no_active_data_or_backend() {
    for state in states() {
      let command = request(&state);
      let mut s = Session::new();
      s.estimation = Some(state);
      let before = s.state();
      s.execute(Command::Estimates { command }).unwrap();
      assert_eq!(s.state().estimation, before.estimation);
      assert_eq!(s.state().active_dataset, before.active_dataset);
      s.estimation = None;
      let before = s.state();
      let ExecutionResult::EstimateTable(table) = s
        .execute(Command::Estimates {
          command: EstimatesCommand::Table(vec!["owned".into()]),
        })
        .unwrap()
      else {
        panic!()
      };
      assert_eq!(table.models[0].observation_count, 192);
      assert_eq!(s.state(), before);
      assert!(s.backend.is_none());
    }
  }
  #[test]
  fn between_snapshot_checks_source_membership_and_fit_dimensions_before_publication() {
    let result = tabdat_stats::fit_between_effects(&problem(), "commune", true).unwrap();
    let state = BetweenEffectsState {
      result,
      time_variable: "source_row".into(),
      entity_data_type: "BIGINT".into(),
    };
    let store = |s| snapshot("be", &EstimationState::BetweenEffects(Box::new(s)), None);
    assert!(store(state.clone()).is_ok());
    for i in 0..10 {
      let mut bad = state.clone();
      let r = &mut bad.result;
      match i {
        0 => r.units.swap(0, 1),
        1 => r.units[0].observation_count += 1,
        2 => r.source_sample.retained_indices.swap(0, 1),
        3 => r.source_sample.cluster_groups = None,
        4 => r.regression.sample.as_mut().unwrap().retained_indices[0] = 1,
        5 => r.regression.fit_statistics.root_mse = Some(999.0),
        6 => {
          r.regression.covariance.covariance_type =
            tabdat_stats::CovarianceType::Cluster("commune".into())
        }
        7 => r.entity_variable = bad.time_variable.clone(),
        8 => r.regression.fit_statistics.degrees_of_freedom += 1,
        _ => r.regression.parameter_names.clear(),
      }
      assert!(store(bad).is_err(), "alteration {i}");
    }
  }

  #[test]
  fn damaged_panel_statistics_leave_stored_reports_and_live_fit_untouched() {
    let mut session = Session::new();
    let within = states().remove(0);
    let ml = EstimationState::RandomEffects(Box::new(RandomEffectsState {
      time_variable: "source_row".into(),
      entity_data_type: "BIGINT".into(),
      result: tabdat_stats::fit_random_effects_ml(&problem(), "commune").unwrap(),
      unit_predictions: Vec::new(),
      hausman_problem: None,
    }));
    let store = |name: &str| Command::Estimates {
      command: EstimatesCommand::Store(name.into()),
    };
    session.estimation = Some(ml.clone());
    session.execute(store("original")).unwrap();
    for i in 0..14 {
      let mut bad = if i < 5 { within.clone() } else { ml.clone() };
      match &mut bad {
        EstimationState::FixedEffects(s) => {
          let stats = &mut s.result.within.fit_statistics;
          match i {
            0 => stats.total_sum_of_squares = None,
            1 => stats.residual_sum_of_squares = Some(-1.0),
            2 => stats.root_mse = Some(1e8),
            3 => stats.observation_count += 1,
            _ => stats.r_squared = Some(2.0),
          }
        }
        EstimationState::RandomEffects(s) => {
          let result = &mut s.result;
          let ml = result.ml.as_mut().unwrap();
          let last = ml.joint_covariance.len() - 1;
          match i {
            5 => ml.joint_parameter_names.swap(0, 1),
            6 => ml.joint_covariance[last].clear(),
            7 => ml.joint_covariance[last][0] += 1.0,
            8 => ml.joint_covariance[last][last] = -1.0,
            9 => ml.joint_covariance[0][0] *= 2.0,
            10 => result.sigma_u_squared += 1.0,
            11 => result.sigma_e_squared = -1.0,
            12 => result.rho = -1.0,
            _ => ml.eta += 1.0,
          }
        }
        _ => unreachable!(),
      }
      session.estimation = Some(bad);
      let before = session.state();
      assert!(session.execute(store("invalid")).is_err(), "case {i}");
      assert_eq!(session.state(), before);
    }
    assert!(session.backend.is_none());
  }

  #[test]
  fn rejects_inconsistent_clustered_linear_panel_reports_before_storage() {
    let mut session = Session::new();
    let mut fe = states().remove(0);
    // The balanced fixture has zero estimated unit variance. Add
    // unit-specific shifts for the interior ML sandwich case.
    let mut interior = problem();
    assert!(tabdat_stats::fit_random_effects_ml_clustered(&interior, "commune").is_err());
    let groups = interior
      .sample
      .as_ref()
      .unwrap()
      .cluster_groups
      .as_ref()
      .unwrap();
    for (y, key) in interior.response.iter_mut().zip(groups) {
      *y += (key.parse::<usize>().unwrap() % 4) as f64;
    }
    let EstimationState::FixedEffects(state) = &mut fe else {
      unreachable!()
    };
    state.result = tabdat_stats::fit_fixed_effects(&problem(), "commune", true).unwrap();
    let ml = EstimationState::RandomEffects(Box::new(RandomEffectsState {
      time_variable: "source_row".into(),
      entity_data_type: "BIGINT".into(),
      result: tabdat_stats::fit_random_effects_ml_clustered(&interior, "commune").unwrap(),
      unit_predictions: Vec::new(),
      hausman_problem: None,
    }));
    let store = |name: &str| Command::Estimates {
      command: EstimatesCommand::Store(name.into()),
    };
    session.estimation = Some(fe.clone());
    session.execute(store("original")).unwrap();
    session.estimation = Some(ml.clone());
    session.execute(store("clustered")).unwrap();
    for i in 0..10 {
      let mut bad = if i < 6 { fe.clone() } else { ml.clone() };
      match &mut bad {
        EstimationState::FixedEffects(s) => match i {
          0 => s.result.entity_variable = "another".into(),
          1 => s.result.within.coefficients[0].standard_error = Some(0.),
          2 => s.result.within.covariance.matrix[0][1] += 1.,
          3 => s.result.within.coefficients[0].p_value = Some(-1.),
          4 => s.result.within.covariance.parameter_names.swap(0, 1),
          _ => s.result.normalized_level_unavailable_reason = None,
        },
        EstimationState::RandomEffects(s) => {
          let metadata = &mut s.result.ml.as_mut().unwrap().cluster;
          match i {
            6 => *metadata = None,
            7 => metadata.as_mut().unwrap().finite_sample_multiplier += 1.,
            8 => metadata.as_mut().unwrap().group_count += 1,
            _ => s.result.gls.covariance.covariance_type = tabdat_stats::CovarianceType::NonRobust,
          }
        }
        _ => unreachable!(),
      }
      session.estimation = Some(bad);
      let before = session.state();
      assert!(session.execute(store("invalid")).is_err(), "case {i}");
      assert_eq!(session.state(), before);
    }
  }

  #[test]
  fn missing_or_inconsistent_panel_provenance_fails_before_registry_effects() {
    for original in states() {
      for mode in 0..8 {
        let mut state = original.clone();
        match &mut state {
          EstimationState::FixedEffects(s) => match mode {
            0 => s.result.normalized_level = None,
            1 => {
              s.result
                .normalized_level
                .as_mut()
                .unwrap()
                .covariance
                .matrix
                .pop();
            }
            2 => {
              s.result
                .normalized_level
                .as_mut()
                .unwrap()
                .degrees_of_freedom += 1
            }
            3 => s.result.within.sample.as_mut().unwrap().cluster_groups = None,
            4 => s.result.within.sample.as_mut().unwrap().retained_indices[0] = usize::MAX,
            5 => s.result.within.sample.as_mut().unwrap().weights = Some(vec![1.0; 192]),
            6 => {
              s.result
                .normalized_level
                .as_mut()
                .unwrap()
                .covariance
                .parameter_names[0] = "wrong".into()
            }
            _ => {
              s.result
                .normalized_level
                .as_mut()
                .unwrap()
                .covariance
                .matrix[0][0] = -1.0
            }
          },
          EstimationState::RandomEffects(s) => match mode {
            0 => {
              s.result.component_method =
                tabdat_stats::RandomEffectsComponentMethod::GaussianMarginalMl
            }
            1 => s.result.gls.sample = None,
            2 => {
              s.result.gls.covariance.matrix.pop();
            }
            3 => s.result.gls.sample.as_mut().unwrap().cluster_groups = None,
            4 => s.result.gls.sample.as_mut().unwrap().retained_indices[0] = usize::MAX,
            5 => s.result.gls.sample.as_mut().unwrap().weights = Some(vec![1.0; 192]),
            6 => s.result.predictor_names.reverse(),
            _ => s.result.gls.covariance.matrix[0][0] = -1.0,
          },
          EstimationState::GaussianGee(s) => match mode {
            0 => s.working.coefficients[0].name = "wrong".into(),
            1 => {
              s.working.covariance.pop();
            }
            2 => s.sample.total_observations += 1,
            3 => s.sample.cluster_groups = None,
            4 => s.sample.retained_indices[0] = usize::MAX,
            5 => s.sample.weights = Some(vec![1.0; 192]),
            6 => s.group_count += 1,
            _ => s.working.covariance[0][0] = -1.0,
          },
          _ => unreachable!(),
        }
        let command = request(&state);
        let mut s = Session::new();
        s.estimation = Some(state);
        let before = s.state();
        assert!(
          s.execute(Command::Estimates { command }).is_err(),
          "mode {mode}"
        );
        assert_eq!(s.state(), before);
        assert!(s.backend.is_none());
      }
    }
  }
}
