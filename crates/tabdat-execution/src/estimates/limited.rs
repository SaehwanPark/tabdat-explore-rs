//! Owned, reporting-only snapshots for the two Gaussian limited-outcome fits.
use super::*;
use tabdat_stats::{CoefficientEstimate, EstimationSample, HeckmanTwoStepResult, TobitResult};

fn invalid() -> RuntimeError {
  failure("inconsistent limited-outcome result or sample, refit before storing")
}

fn sample(input: &Option<EstimationSample>, n: usize) -> Result<&EstimationSample, RuntimeError> {
  let s = input.as_ref().ok_or_else(invalid)?;
  if n == 0
    || s.retained_indices.len() != n
    || n.checked_add(s.dropped_observations) != Some(s.total_observations)
    || s
      .retained_indices
      .last()
      .is_none_or(|&i| i >= s.total_observations)
    || s.retained_indices.windows(2).any(|w| w[0] >= w[1])
    || s.weights.is_some()
    || s.cluster_groups.is_some()
  {
    return Err(invalid());
  }
  Ok(s)
}

fn parameters(predictors: &[String], intercept: bool) -> Vec<String> {
  std::iter::repeat_n("intercept".to_owned(), usize::from(intercept))
    .chain(predictors.iter().cloned())
    .collect()
}

struct Fit<'a> {
  estimator: &'static str,
  outcome: &'a str,
  predictors: &'a [String],
  intercept: bool,
  coefficients: Vec<CoefficientEstimate>,
  covariance: &'static str,
  names: Vec<String>,
  matrix: &'a [Vec<f64>],
  sample: &'a EstimationSample,
  log_likelihood: Option<f64>,
  details: LimitedOutcomeDetails,
}

impl Fit<'_> {
  fn report(self, name: &str) -> Result<EstimateSnapshot, RuntimeError> {
    if self.names.iter().collect::<BTreeSet<_>>().len() != self.names.len() {
      return Err(failure(
        "ambiguous covariance names, rename the conflicting predictor and refit",
      ));
    }
    Ok(EstimateSnapshot {
      limited_outcome: Some(self.details),
      name: name.into(),
      estimator: self.estimator.into(),
      outcome: self.outcome.into(),
      predictors: self.predictors.to_vec(),
      include_intercept: self.intercept,
      coefficients: self.coefficients,
      covariance: self.covariance.into(),
      covariance_parameter_names: self.names,
      covariance_matrix: self.matrix.to_vec(),
      sample: self.sample.clone(),
      observation_count: self.sample.retained_indices.len(),
      reference_distribution: "asymptotic_standard_normal".into(),
      log_likelihood: self.log_likelihood,
      log_likelihood_convention: self
        .log_likelihood
        .map(|_| TOBIT_LOG_LIKELIHOOD_CONVENTION.into()),
      event_count: None,
      cluster_variable: None,
      cluster_count: None,
      inference_degrees_of_freedom: None,
      df_residual: None,
      r_squared: None,
      mcfadden_r_squared: None,
      root_mse: None,
      linear_design_terms: Vec::new(),
      linear_specification: None,
      panel: None,
      linear_panel_statistics: None,
      panel_poisson: None,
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
}

fn estimate(
  name: &str,
  value: f64,
  standard_error: f64,
  statistic: f64,
  p_value: f64,
) -> CoefficientEstimate {
  CoefficientEstimate {
    name: name.into(),
    value,
    standard_error: Some(standard_error),
    statistic: Some(statistic),
    p_value: Some(p_value),
  }
}

pub(super) fn tobit(name: &str, r: &TobitResult) -> Result<EstimateSnapshot, RuntimeError> {
  let s = sample(&r.sample, r.observation_count)?;
  let mut names = parameters(&r.predictor_names, r.include_intercept);
  let k = names.len();
  let scale = &r.scale;
  if !r.lower_limit.is_finite()
    || !r.log_likelihood.is_finite()
    || r.uncensored_count == 0
    || r.left_censored_count.checked_add(r.uncensored_count) != Some(r.observation_count)
    || k == 0
    || k > 32
    || r.observation_count <= k + 1
    || !r.coefficients.iter().map(|c| &c.name).eq(&names)
    || r.covariance.len() != k + 1
    || r.covariance.iter().any(|row| row.len() != k + 1)
    || scale.value <= 0.0
    || !close(scale.log_value.exp(), scale.value)
    || !close(scale.standard_error, scale.value * scale.log_standard_error)
    || !(0.0 < scale.confidence_lower
      && scale.confidence_lower <= scale.value
      && scale.value <= scale.confidence_upper
      && scale.confidence_upper.is_finite())
  {
    return Err(invalid());
  }
  // The joint covariance uses log sigma, even though the scale is also
  // displayed in outcome units. Never attach a zero-null test to sigma.
  let errors: Vec<_> = r
    .coefficients
    .iter()
    .map(|c| c.standard_error)
    .chain([scale.log_standard_error])
    .collect();
  for (i, &se) in errors.iter().enumerate() {
    if se <= 0.0 || !close(se, r.covariance[i][i].sqrt()) {
      return Err(invalid());
    }
    for (j, &other) in errors[..i].iter().enumerate() {
      let (a, b) = (r.covariance[i][j], r.covariance[j][i]);
      if !a.is_finite()
        || !b.is_finite()
        || (a - b).abs() > 1e-10 * se * other
        || a.abs() > (1.0 + 1e-10) * se * other
      {
        return Err(invalid());
      }
    }
  }
  if r
    .coefficients
    .iter()
    .any(|c| !close(c.statistic, c.value / c.standard_error) || !(0.0..=1.0).contains(&c.p_value))
  {
    return Err(invalid());
  }
  names.push("lnsigma".into());
  Fit {
    estimator: "tobit",
    outcome: &r.outcome,
    predictors: &r.predictor_names,
    intercept: r.include_intercept,
    coefficients: r
      .coefficients
      .iter()
      .map(|c| estimate(&c.name, c.value, c.standard_error, c.statistic, c.p_value))
      .collect(),
    covariance: "model_based_joint_observed_beta_lnsigma_information",
    names,
    matrix: &r.covariance,
    sample: s,
    log_likelihood: Some(r.log_likelihood),
    details: LimitedOutcomeDetails::Tobit {
      lower_limit: r.lower_limit,
      left_censored_count: r.left_censored_count,
      uncensored_count: r.uncensored_count,
      scale: scale.clone(),
    },
  }
  .report(name)
}

pub(super) fn heckman_two_step(
  name: &str,
  r: &HeckmanTwoStepResult,
) -> Result<EstimateSnapshot, RuntimeError> {
  let first = &r.selection;
  let selection = sample(&first.sample, first.observation_count)?;
  let selected = sample(&r.sample, r.selected_count)?;
  let mut names = parameters(&r.predictor_names, r.include_intercept);
  names.push("mills_coefficient".into());
  let selection_names = parameters(&first.predictor_names, first.include_intercept);
  if first.model != tabdat_stats::BinaryModel::Probit
    || first.robust
    || first.cluster.is_some()
    || first.include_intercept != r.include_intercept
    || !first.log_likelihood.is_finite()
    || first.event_count != r.selected_count
    || r.unselected_count == 0
    || r.selected_count.checked_add(r.unselected_count) != Some(first.observation_count)
    || selected.total_observations != selection.total_observations
    || !r
      .selected_selection_indices
      .iter()
      .map(|&i| selection.retained_indices.get(i))
      .eq(selected.retained_indices.iter().map(Some))
    || !r.coefficients.iter().map(|c| &c.name).eq(&names)
    || !first
      .coefficients
      .iter()
      .map(|c| &c.name)
      .eq(&selection_names)
    || selection_names.iter().collect::<BTreeSet<_>>().len() != selection_names.len()
    || selection_names.is_empty()
    || selection_names.len() >= first.observation_count
    || names.len() >= r.selected_count
    || !first
      .predictor_names
      .iter()
      .filter(|x| !r.predictor_names.contains(x))
      .eq(&r.excluded_selection_predictors)
    || r.sigma <= 0.0
    || !r.sigma.is_finite()
    || r.rho.abs() >= 1.0
    || !close(
      r.sigma * r.rho,
      r.coefficients.last().ok_or_else(invalid)?.value,
    )
  {
    return Err(invalid());
  }
  validate_group_inference(
    &first.coefficients.iter().collect::<Vec<_>>(),
    &first.covariance,
    invalid,
  )?;
  validate_group_inference(
    &r.coefficients.iter().collect::<Vec<_>>(),
    &r.covariance,
    invalid,
  )?;
  Fit {
    estimator: "heckman_two_step",
    outcome: &r.outcome,
    predictors: &r.predictor_names,
    intercept: r.include_intercept,
    coefficients: r
      .coefficients
      .iter()
      .map(|c| estimate(&c.name, c.value, c.standard_error, c.statistic, c.p_value))
      .collect(),
    covariance: "model_based_heckman_two_step_generated_regressor_correction",
    names,
    matrix: &r.covariance,
    sample: selection,
    log_likelihood: None,
    details: LimitedOutcomeDetails::HeckmanTwoStep(Box::new(SelectionStageReport {
      selection_outcome: first.outcome.clone(),
      selection_predictors: first.predictor_names.clone(),
      selection_coefficients: first.coefficients.clone(),
      selection_covariance: "model_based_observed_probit_information".into(),
      selection_covariance_parameter_names: selection_names,
      selection_covariance_matrix: first.covariance.clone(),
      selection_log_likelihood: first.log_likelihood,
      excluded_selection_predictors: r.excluded_selection_predictors.clone(),
      selected_count: r.selected_count,
      unselected_count: r.unselected_count,
      selected_sample: selected.clone(),
      sigma: r.sigma,
      rho: r.rho,
    })),
  }
  .report(name)
}
