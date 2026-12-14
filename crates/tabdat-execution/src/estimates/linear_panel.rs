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
