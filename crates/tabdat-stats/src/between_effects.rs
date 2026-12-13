//! Equal-unit between regression. The OLS sample counts means. Source rows
//! and group keys remain separate for reporting and post-estimation.
use crate::panel_means::{PanelGroups, average};
use crate::{
  CovarianceType, EstimationProblem, EstimationSample, LeastSquaresOptions, LeastSquaresResult,
  PanelUnitMean, PostEstimationModel, StatsError, f_distribution_survival_probability,
  fit_least_squares_with_options, student_t_quantile,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BetweenEffectsResult {
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub entity_variable: String,
  pub source_sample: EstimationSample,
  /// First retained occurrence of each distinct unit, aligned to the fit.
  pub units: Vec<PanelUnitMean>,
  pub regression: LeastSquaresResult,
  /// Descriptive squared correlations on rows, using the between slopes.
  pub within_correlation_squared: Option<f64>,
  pub overall_correlation_squared: Option<f64>,
  pub slope_test_p_value: Option<f64>,
  pub confidence_intervals_95: Vec<Option<[f64; 2]>>,
}

fn aligned_keys(sample: &EstimationSample) -> Result<&[String], StatsError> {
  let n = sample.retained_indices.len();
  let keys = sample.cluster_groups.as_deref().ok_or_else(|| {
    StatsError::InvalidEstimation(
      "between regression requires sample-aligned unit identifiers".into(),
    )
  })?;
  if sample.weights.is_some()
    || keys.len() != n
    || n.checked_add(sample.dropped_observations) != Some(sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .any(|&i| i >= sample.total_observations)
    || sample.retained_indices.windows(2).any(|w| w[0] >= w[1])
  {
    return Err(StatsError::InvalidEstimation(
      "invalid source positions, unit labels or weights in between regression".into(),
    ));
  }
  Ok(keys)
}

// Center and scale each vector separately so the product of the two sums
// of squares cannot overflow or underflow. Constant vectors have no r.
fn correlation_squared(mut y: Vec<f64>, mut xb: Vec<f64>) -> Result<Option<f64>, StatsError> {
  for values in [&mut y, &mut xb] {
    let center = average(values.iter().copied())?;
    let mut scale = 0.0_f64;
    for v in values.iter_mut() {
      *v -= center;
      scale = scale.max(v.abs());
    }
    if scale == 0.0 {
      return Ok(None);
    }
    for v in values.iter_mut() {
      *v /= scale;
    }
  }
  let cross = y.iter().zip(&xb).map(|(a, b)| a * b).sum::<f64>();
  let norm = |a: &[f64]| a.iter().map(|v| v * v).sum::<f64>();
  let squared = cross * cross / (norm(&y) * norm(&xb));
  if !squared.is_finite() {
    return Err(StatsError::NonFiniteValue(
      "between correlation overflowed".into(),
    ));
  }
  Ok(Some(squared.min(1.0)))
}

fn slope_test(fit: &LeastSquaresResult) -> Option<(f64, f64)> {
  let p = fit.coefficients.len() - 1;
  let mut rows = vec![vec![0.0; p + 1]; p];
  for (i, row) in rows.iter_mut().enumerate() {
    row[i + 1] = 1.0;
  }
  let wald = PostEstimationModel::from_least_squares(fit)
    .test_linear_hypothesis(&rows, &vec![0.0; p])
    .ok()?;
  let f = wald.f_statistic;
  let prob = f_distribution_survival_probability(f, p as f64, wald.df_denom as f64);
  (f.is_finite() && f >= 0.0 && prob.is_finite()).then_some((f, prob))
}

/// Fit one equally weighted mean per entity, including singletons. Independent
/// observations for inference are the G means, with df G-p-1 for p slopes.
pub fn fit_between_effects(
  problem: &EstimationProblem,
  entity_variable: &str,
  robust: bool,
) -> Result<BetweenEffectsResult, StatsError> {
  problem.validate()?;
  if !problem.include_intercept
    || problem.weights.is_some()
    || problem.predictor_names.is_empty()
    || entity_variable.trim().is_empty()
  {
    return Err(StatsError::InvalidEstimation(
      "between regression requires named units, an intercept, at least one slope and no weights"
        .into(),
    ));
  }
  let names = problem.parameter_names();
  if names.iter().collect::<BTreeSet<_>>().len() != names.len()
    || names
      .iter()
      .any(|name| name == "_cons" || name == &problem.outcome)
  {
    return Err(StatsError::InvalidParameterName(
      "between regression requires distinct outcome, intercept and predictor names".into(),
    ));
  }
  let sample = problem.sample.as_ref().ok_or_else(|| {
    StatsError::InvalidEstimation(
      "between regression requires a sample with unit identifiers".into(),
    )
  })?;
  let groups = PanelGroups::new(aligned_keys(sample)?);
  let units = groups.means(problem)?;
  let means = EstimationProblem::new(
    &problem.outcome,
    problem.predictor_names.clone(),
    units.iter().map(|u| u.response_mean).collect(),
    units.iter().map(|u| u.predictor_means.clone()).collect(),
  )?
  .with_intercept_name(&problem.intercept_name)
  .with_sample(EstimationSample::all_retained(units.len()));
  let covariance_type = if robust {
    CovarianceType::RobustHc1
  } else {
    CovarianceType::NonRobust
  };
  let mut fit = fit_least_squares_with_options(&means, &LeastSquaresOptions { covariance_type })?;
  let stats = &fit.fit_statistics;
  // With an exact fit a few round-off bits can masquerade as a residual
  // variance and yield spurious finite t statistics. Require a resolvable
  // residual norm relative to the response norm at this design width.
  let scale = means.response.iter().fold(0.0_f64, |s, v| s.hypot(*v));
  let resolution = 64.0 * f64::EPSILON * means.parameter_count() as f64 * scale;
  if !stats
    .residual_sum_of_squares
    .is_some_and(|v| v.sqrt() > resolution)
  {
    return Err(StatsError::InvalidEstimation(
      "between regression needs positive residual variation at the scale of the unit means".into(),
    ));
  }
  let critical = student_t_quantile(0.975, fit.degrees_of_freedom() as f64);
  let mut intervals = Vec::with_capacity(fit.coefficients.len());
  let overflow =
    || StatsError::NonFiniteValue("nonfinite between fit, covariance or inference".into());
  if !critical.is_finite()
    || fit
      .covariance
      .matrix
      .iter()
      .enumerate()
      .any(|(i, row)| row[i] < 0.0 || row.iter().any(|v| !v.is_finite()))
    || [
      stats.r_squared,
      stats.adjusted_r_squared,
      stats.root_mse,
      stats.residual_sum_of_squares,
      stats.total_sum_of_squares,
      stats.log_likelihood,
    ]
    .into_iter()
    .flatten()
    .any(|v| !v.is_finite())
    || fit
      .fitted_values
      .iter()
      .chain(&fit.residuals)
      .any(|v| !v.is_finite())
  {
    return Err(overflow());
  }
  for c in &fit.coefficients {
    let se = c.standard_error.ok_or_else(overflow)?;
    let half = critical * se;
    let endpoints = [c.value - half, c.value + half];
    if !endpoints.iter().all(|v| v.is_finite())
      || (se > 0.0
        && (!c.statistic.is_some_and(f64::is_finite) || !c.p_value.is_some_and(f64::is_finite)))
    {
      return Err(overflow());
    }
    intervals.push((se > 0.0).then_some(endpoints));
  }
  // The classical sums-of-squares F is not the HC1 joint slope test.
  let joint = slope_test(&fit);
  fit.fit_statistics.f_statistic = joint.map(|(f, _)| f);
  let mut overall_xb = Vec::with_capacity(problem.response.len());
  let mut within_xb = Vec::with_capacity(problem.response.len());
  let mut within_y = Vec::with_capacity(problem.response.len());
  for (i, &group) in groups.group_index.iter().enumerate() {
    let unit = &units[group];
    let mut xb = 0.0;
    let mut centered = 0.0;
    for (j, c) in fit.coefficients[1..].iter().enumerate() {
      let x = problem.design_matrix[i][j];
      xb += x * c.value;
      centered += (x - unit.predictor_means[j]) * c.value;
    }
    overall_xb.push(xb);
    within_xb.push(centered);
    within_y.push(problem.response[i] - unit.response_mean);
  }
  Ok(BetweenEffectsResult {
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    entity_variable: entity_variable.into(),
    source_sample: sample.clone(),
    units,
    regression: fit,
    within_correlation_squared: correlation_squared(within_y, within_xb)?,
    overall_correlation_squared: correlation_squared(problem.response.clone(), overall_xb)?,
    confidence_intervals_95: intervals,
    slope_test_p_value: joint.map(|(_, p)| p),
  })
}
