//! Summaries from retained within, between and Gaussian random-effects fits.
//! No active data are needed to store or render them.
use super::{close, failure};
use crate::{LinearPanelStatistics, PanelStandardDeviation, RuntimeError};

pub(super) fn within(
  result: &tabdat_stats::FixedEffectsResult,
) -> Result<LinearPanelStatistics, RuntimeError> {
  let invalid = || failure("inconsistent within fit statistics; refit before storing");
  let stats = &result.within.fit_statistics;
  let total = stats.total_sum_of_squares.ok_or_else(invalid)?;
  let rss = stats.residual_sum_of_squares.ok_or_else(invalid)?;
  let root_mse = stats.root_mse.ok_or_else(invalid)?;
  let df = stats.degrees_of_freedom;
  if !total.is_finite()
    || total < 0.0
    || !rss.is_finite()
    || rss < 0.0
    || df == 0
    || stats
      .observation_count
      .checked_sub(result.effects.len())
      .and_then(|n| n.checked_sub(result.within.coefficients.len()))
      != Some(df)
    || !close(root_mse, (rss / df as f64).sqrt())
    || stats.r_squared != (total > 0.0).then(|| (1.0 - rss / total).clamp(0.0, 1.0))
  {
    return Err(invalid());
  }
  Ok(LinearPanelStatistics::Within {
    r_squared: stats.r_squared,
    total_sum_of_squares: total,
    residual_sum_of_squares: rss,
    root_mse,
  })
}

fn deviation(
  variance: tabdat_stats::RandomEffectsMlVarianceComponentEstimate,
) -> Result<PanelStandardDeviation, RuntimeError> {
  let estimate = variance.estimate.sqrt();
  // d exp(log variance / 2) / d log variance = SD / 2. The fitted
  // component already incorporates the balanced two-coordinate gradient.
  let standard_error = 0.5 * estimate * variance.log_scale_standard_error;
  if !standard_error.is_finite()
    || (standard_error == 0.0 && variance.log_scale_standard_error > 0.0)
  {
    return Err(failure("RE-ML SD standard error is unrepresentable"));
  }
  let ratio = estimate / standard_error;
  Ok(PanelStandardDeviation {
    estimate,
    standard_error: Some(standard_error),
    estimate_se_ratio: (ratio.is_finite() && ratio > 0.0).then_some(ratio),
  })
}

pub(super) fn random_effects(
  result: &tabdat_stats::RandomEffectsResult,
) -> Result<Option<LinearPanelStatistics>, RuntimeError> {
  let Some(ml) = &result.ml else {
    return Ok(None);
  };
  let invalid = || failure("inconsistent RE-ML joint information; refit before storing");
  let fit = &result.gls;
  let p = fit.parameter_names.len();
  let k = p + if ml.unit_variance_boundary() { 1 } else { 2 };
  let joint = &ml.joint_covariance;
  if ml.joint_parameter_names.len() != k
    || ml.joint_parameter_names[..p] != fit.parameter_names
    || joint.len() != k
    || joint.iter().any(|row| row.len() != k)
    || joint.iter().enumerate().any(|(i, row)| {
      // A covariance may be essentially zero, especially across the beta
      // and log-variance blocks on the boundary. Measure roundoff on the
      // correlation scale, as for the retained GEE covariance check.
      row[i] <= 0.0
        || row.iter().enumerate().any(|(j, &v)| {
          let scale = row[i].sqrt() * joint[j][j].sqrt();
          !v.is_finite()
            || !scale.is_finite()
            || (v - joint[j][i]).abs() > 1e-10 * scale
            || v.abs() > (1.0 + 1e-10) * scale
        })
    })
    || fit.covariance.matrix.len() != p
    || fit
      .covariance
      .matrix
      .iter()
      .enumerate()
      .any(|(i, row)| row != &joint[i][..p])
    || result.raw_sigma_u_squared != result.sigma_u_squared
    || !ml.eta.is_finite()
    || ml.eta < 0.0
    || !close(result.theta, 1.0 - (-0.5 * ml.eta).exp())
    || !close(
      result.rho,
      result.sigma_u_squared / (result.sigma_e_squared + result.sigma_u_squared),
    )
  {
    return Err(invalid());
  }
  let components = result
    .variance_component_inference()
    .map_err(|e| failure(format!("RE-ML component inference unavailable: {e}")))?
    .ok_or_else(invalid)?;
  let sigma_u = match components.sigma_u_squared {
    Some(unit) => deviation(unit)?,
    None => PanelStandardDeviation {
      estimate: 0.0,
      standard_error: None,
      estimate_se_ratio: None,
    },
  };
  Ok(Some(LinearPanelStatistics::GaussianMarginalMl {
    sigma_u,
    sigma_e: deviation(components.sigma_e_squared)?,
  }))
}

/// Validate the collapsed regression as OLS before attaching source-row
/// provenance. Positions from the mean frame are never source positions.
pub(super) fn between(
  name: &str,
  state: &crate::BetweenEffectsState,
) -> Result<crate::EstimateSnapshot, RuntimeError> {
  let invalid = || failure("inconsistent between fit or person-mean sample; refit before storing");
  let result = &state.result;
  let fit = &result.regression;
  let g = result.units.len();
  let sample = &result.source_sample;
  let mut counts = std::collections::HashMap::new();
  for key in sample.cluster_groups.as_ref().ok_or_else(invalid)? {
    let next = counts.len();
    let (_, count) = counts.entry(key).or_insert((next, 0));
    *count += 1;
  }
  let stats = &fit.fit_statistics;
  let total = stats.total_sum_of_squares.ok_or_else(invalid)?;
  let rss = stats.residual_sum_of_squares.ok_or_else(invalid)?;
  let root_mse = stats.root_mse.ok_or_else(invalid)?;
  if g != fit.observation_count()
    || counts.len() != g
    || state.time_variable == result.entity_variable
    || sample.retained_indices.windows(2).any(|w| w[0] >= w[1])
    || fit.sample.as_ref() != Some(&tabdat_stats::EstimationSample::all_retained(g))
    || result.units.iter().enumerate().any(|(i, unit)| {
      counts.get(&unit.key) != Some(&(i, unit.observation_count))
        || unit.predictor_means.len() != result.predictor_names.len()
        || !unit.response_mean.is_finite()
        || unit.predictor_means.iter().any(|x| !x.is_finite())
    })
    || !total.is_finite()
    || total < 0.0
    || !rss.is_finite()
    || rss < 0.0
    || !close(root_mse, (rss / fit.degrees_of_freedom() as f64).sqrt())
    || stats.r_squared != (total > 0.0).then(|| (1.0 - rss / total).clamp(0.0, 1.0))
  {
    return Err(invalid());
  }
  let covariance = match fit.covariance.covariance_type {
    tabdat_stats::CovarianceType::NonRobust => "model_based_between",
    tabdat_stats::CovarianceType::RobustHc1 => "hc1_between_unit_means",
    tabdat_stats::CovarianceType::Cluster(_) => return Err(invalid()),
  };
  let mut report = super::linear_snapshot(
    name,
    &crate::LinearRegressionState {
      estimator: Some("ols".into()),
      weight_variable: None,
      outcome: result.outcome.clone(),
      predictors: result.predictor_names.clone(),
      predictor_design: Vec::new(),
      include_intercept: true,
      design_terms: Vec::new(),
      result: fit.clone(),
    },
    None,
  )?;
  report.estimator = "between_effects".into();
  report.covariance = covariance.into();
  report.panel = Some(crate::PanelEstimateProvenance {
    linear_cluster: None,
    pooled_pivot: None,
    sandwich_adjustment: None,
    entity_variable: result.entity_variable.clone(),
    time_variable: Some(state.time_variable.clone()),
    group_count: g,
    intercept_convention: "equal_unit_mean_intercept".into(),
  });
  report.sample = sample.clone();
  report.observation_count = sample.retained_indices.len();
  report.log_likelihood_convention = report
    .log_likelihood
    .map(|_| "gaussian_unit_means_ml_variance_rss_over_g".into());
  report.linear_panel_statistics = Some(LinearPanelStatistics::Between {
    fit_count: g,
    r_squared: report.r_squared.take(),
    total_sum_of_squares: total,
    residual_sum_of_squares: rss,
    root_mse,
  });
  report.root_mse = None;
  Ok(report)
}

/// Preserve the fitted covariance axis. Unit-cluster FE has only the
/// within slopes, while either RE estimator also estimates the intercept.
fn unit_cluster(
  fit: &tabdat_stats::LeastSquaresResult,
  entity: &str,
  g: usize,
  fe_intercept: Option<f64>,
  ml: Option<&tabdat_stats::RandomEffectsMlInference>,
) -> Result<Option<crate::LinearPanelCluster>, RuntimeError> {
  use tabdat_stats::CovarianceType;
  let invalid = || failure("inconsistent unit-cluster panel inference; refit before storing");
  let ml_cluster = ml.and_then(|m| m.cluster.as_ref());
  match &fit.covariance.covariance_type {
    CovarianceType::NonRobust if ml_cluster.is_none() => return Ok(None),
    CovarianceType::Cluster(key) if key == entity && g > 1 => {}
    _ => return Err(invalid()),
  }
  let n = fit.observation_count();
  let k = fit.coefficients.len();
  let matrix = &fit.covariance.matrix;
  if k == 0
    || n <= k
    || g > n
    || fe_intercept.is_some_and(|b| !b.is_finite())
    || fit.parameter_names != fit.covariance.parameter_names
    || fit
      .coefficients
      .iter()
      .map(|c| &c.name)
      .ne(&fit.parameter_names)
    || matrix.len() != k
    || matrix.iter().any(|row| row.len() != k)
    || fit
      .sample
      .as_ref()
      .is_none_or(|s| s.cluster_groups.as_ref().is_none_or(|keys| keys.len() != n))
  {
    return Err(invalid());
  }
  // A rank-limited unit sandwich can still have valid individual slopes.
  // Check the retained marginal errors and symmetry without requiring an inverse.
  for (i, c) in fit.coefficients.iter().enumerate() {
    let se = c.standard_error.ok_or_else(invalid)?;
    if !close(se, matrix[i][i].sqrt()) || !c.value.is_finite() || se < 0. {
      return Err(invalid());
    }
    if se > 0. {
      let ratio = c.value / se;
      let tail = if fe_intercept.is_some() {
        tabdat_stats::student_t_pvalue(ratio, (g - 1) as f64)
      } else {
        2. * tabdat_stats::normal_cdf(-ratio.abs())
      };
      if !c.statistic.is_some_and(|t| close(t, ratio)) || !c.p_value.is_some_and(|p| close(p, tail))
      {
        return Err(invalid());
      }
    } else if fe_intercept.is_none() || c.statistic.is_some() || c.p_value.is_some() {
      return Err(invalid());
    }
    for (j, row) in matrix.iter().enumerate().take(i) {
      let scale = se * row[j].sqrt();
      if !scale.is_finite()
        || (matrix[i][j] - row[i]).abs() > 1e-10 * scale
        || matrix[i][j].abs() > (1. + 1e-10) * scale
      {
        return Err(invalid());
      }
    }
  }
  let mut multiplier = g as f64 / (g - 1) as f64;
  if ml.is_some() {
    let metadata = ml_cluster.ok_or_else(invalid)?;
    if metadata.group_count != g || !close(metadata.finite_sample_multiplier, multiplier) {
      return Err(invalid());
    }
  } else {
    multiplier *= (n - 1) as f64 / (n - k) as f64;
  }
  Ok(Some(crate::LinearPanelCluster {
    finite_sample_multiplier: multiplier,
    normalized_fe_intercept: fe_intercept,
  }))
}

pub(super) fn re_cluster(
  result: &tabdat_stats::RandomEffectsResult,
) -> Result<Option<crate::LinearPanelCluster>, RuntimeError> {
  unit_cluster(
    &result.gls,
    &result.entity_variable,
    result.group_count,
    None,
    result.ml.as_ref(),
  )
}

pub(super) struct WithinInference {
  pub cluster: Option<crate::LinearPanelCluster>,
  pub coefficients: Vec<tabdat_stats::CoefficientEstimate>,
  pub matrix: Vec<Vec<f64>>,
  pub df: usize,
}

pub(super) fn within_inference(
  result: &tabdat_stats::FixedEffectsResult,
) -> Result<WithinInference, RuntimeError> {
  let fit = &result.within;
  let g = result.effects.len();
  let cluster = unit_cluster(
    fit,
    &result.entity_variable,
    g,
    Some(result.common_intercept),
    None,
  )?;
  if cluster.is_some() {
    if result.normalized_level.is_some() || result.normalized_level_unavailable_reason.is_none() {
      return Err(failure(
        "clustered FE cannot supply a normalized level covariance",
      ));
    }
    return Ok(WithinInference {
      cluster,
      coefficients: fit.coefficients.clone(),
      matrix: fit.covariance.matrix.clone(),
      df: g - 1,
    });
  }
  let model = result.normalized_level.as_ref().ok_or_else(|| failure("FE normalized common-intercept inference is unavailable; refit a supported model before storing"))?;
  if model.parameters.len() != fit.coefficients.len() + 1
    || model.parameter_names.first().map(String::as_str) != Some("_cons")
    || model.parameter_names[1..] != fit.parameter_names
    || model.parameters[0] != result.common_intercept
    || model.parameters[1..] != fit.coefficients.iter().map(|c| c.value).collect::<Vec<_>>()
    || model.degrees_of_freedom != fit.degrees_of_freedom()
    || model.covariance.covariance_type != tabdat_stats::CovarianceType::NonRobust
    || model.covariance.parameter_names != model.parameter_names
    || model.parameters.iter().any(|v| !v.is_finite())
    || model.covariance.matrix.len() != model.parameters.len()
    || model.covariance.matrix.iter().enumerate().any(|(i, row)| {
      row.len() != model.parameters.len() || row.iter().any(|v| !v.is_finite()) || row[i] < 0.0
    })
  {
    return Err(failure(
      "FE normalized coefficient provenance is inconsistent; refit before storing",
    ));
  }
  // This is the same retained normalization used by native FE reporting,
  // not a pooled refit or a replacement inference for the within slopes.
  let mut weights = vec![0.0; model.parameters.len()];
  weights[0] = 1.0;
  let common = model
    .linear_combination_with_inference(&weights, 0.0, 95.0)
    .map_err(|e| failure(format!("FE common-intercept inference unavailable: {e}")))?;
  let mut coefficients = vec![tabdat_stats::CoefficientEstimate {
    name: "intercept".into(),
    value: common.estimate,
    standard_error: Some(common.standard_error),
    statistic: common.statistic,
    p_value: Some(common.p_value),
  }];
  coefficients.extend(fit.coefficients.clone());
  Ok(WithinInference {
    cluster,
    coefficients,
    matrix: model.covariance.matrix.clone(),
    df: model.degrees_of_freedom,
  })
}
