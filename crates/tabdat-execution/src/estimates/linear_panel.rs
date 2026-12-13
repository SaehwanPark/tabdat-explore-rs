//! Summaries from the retained within fit or Gaussian joint information.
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
