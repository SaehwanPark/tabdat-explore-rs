#![forbid(unsafe_code)]

use crate::panel_means::{PanelGroups, average};
use crate::{
  CoefficientEstimate, CovarianceMatrix, CovarianceType, EstimationProblem, LeastSquaresOptions,
  LeastSquaresResult, PostEstimationModel, StatsError, f_distribution_survival_probability,
  fit_least_squares_with_options, student_t_pvalue,
};
use serde::{Deserialize, Serialize};

/// Retained estimation-sample unit center; predictions must not recompute it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedEffect {
  pub key: String,
  pub observation_count: usize,
  pub response_mean: f64,
  pub predictor_means: Vec<f64>,
  /// Total unit intercept in y = alpha_g + X beta.
  pub intercept: f64,
  /// Unit deviation from the observation-weighted normalized common intercept.
  pub effect: f64,
}

/// Classical nested-model test that all individual intercepts are equal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitEffectsFTest {
  pub f_statistic: f64,
  pub df_num: usize,
  pub df_denom: usize,
  pub p_value: f64,
}

/// Cluster-robust Mundlak (1978) correlated random effects Wald F test
/// of H0: unit-mean coefficients = 0 in the augmented pooled OLS model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MundlakTest {
  pub f_statistic: f64,
  pub df_num: usize,
  pub df_denom: usize,
  pub p_value: f64,
  pub tested_variables: Vec<String>,
}

/// One-way within fit, with optional classical inference under the retained normalization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedEffectsResult {
  pub entity_variable: String,
  pub outcome: String,
  /// Within-projected slope fit: fitted_values are demeaned X beta, not levels.
  /// parameter_count counts slopes; residual DF additionally absorbs G intercepts.
  pub within: LeastSquaresResult,
  pub effects: Vec<FixedEffect>,
  pub fitted_values: Vec<f64>,
  /// Observation-weighted zero-effect normalization; inference depends on covariance mode.
  pub common_intercept: f64,
  /// Classical joint common-intercept/slopes covariance; `within` remains slope-only.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub normalized_level: Option<PostEstimationModel>,
  /// Why common-intercept inference is withheld without discarding the fitted model.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub normalized_level_unavailable_reason: Option<String>,
  /// R² of conditional level fits including unit intercepts, not Stata overall R².
  pub conditional_r_squared: Option<f64>,
  pub minimum_group_size: usize,
  pub maximum_group_size: usize,
  pub singleton_groups: usize,
  /// Homoskedastic pooled-versus-within F test; withheld for clustered fits.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unit_effects_f_test: Option<UnitEffectsFTest>,
  /// Why the conventional pooled-versus-within F test was not reported.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unit_effects_f_test_unavailable_reason: Option<String>,
  /// Cluster-robust Mundlak (1978) correlated random effects Wald F test.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub mundlak_test: Option<MundlakTest>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub mundlak_test_unavailable_reason: Option<String>,
}

fn normalized_level_model(
  within: &LeastSquaresResult,
  common_intercept: f64,
  grand_x: &[f64],
) -> Result<PostEstimationModel, String> {
  if within.covariance.covariance_type != CovarianceType::NonRobust {
    return Err("common-intercept inference is unavailable for unit-cluster covariance; classical homoskedastic inference is not substituted".into());
  }
  if within.parameter_names.iter().any(|name| name == "_cons") {
    return Err("a slope named _cons conflicts with the normalized common-intercept name".into());
  }
  let p = grand_x.len();
  let cross: Vec<f64> = within
    .covariance
    .matrix
    .iter()
    .map(|row| -row.iter().zip(grand_x).map(|(v, x)| v * x).sum::<f64>())
    .collect();
  // The grand-mean error is orthogonal to demeaned slope scores, including
  // unbalanced panels: Cov(a,b)=-xbar'Vb and Var(a)=sigma²/N+xbar'Vb*xbar.
  let rss = within.fit_statistics.residual_sum_of_squares.unwrap();
  let mean_variance = rss
    / within.fit_statistics.degrees_of_freedom as f64
    / within.fit_statistics.observation_count as f64;
  let variance = mean_variance - grand_x.iter().zip(&cross).map(|(x, v)| x * v).sum::<f64>();
  let mut matrix = vec![vec![0.0; p + 1]; p + 1];
  matrix[0][0] = variance;
  for i in 0..p {
    matrix[0][i + 1] = cross[i];
    matrix[i + 1][0] = cross[i];
    matrix[i + 1][1..].copy_from_slice(&within.covariance.matrix[i]);
  }
  if matrix.iter().flatten().any(|v| !v.is_finite()) || (0..=p).any(|i| matrix[i][i] < 0.0) {
    return Err(
      "normalized common-intercept covariance is nonfinite or has negative variance".into(),
    );
  }
  // An enormous predictor offset can leave every entry finite yet erase the
  // grand-mean error component. Require its contrast to retain half of f64's
  // relative precision; never turn cancellation into a zero-SE inference.
  if rss > 0.0 {
    let mut weights = vec![1.0];
    weights.extend_from_slice(grand_x);
    let product =
      crate::matrix::multiply_vector(&matrix, &weights).map_err(|error| error.to_string())?;
    let recovered: f64 = weights.iter().zip(product).map(|(w, v)| w * v).sum();
    let relative_error = (recovered / mean_variance - 1.0).abs();
    if !relative_error.is_finite() || relative_error > f64::EPSILON.sqrt() {
      return Err("normalized common-intercept covariance is ill-conditioned: the grand-mean error variance cannot be recovered reliably".into());
    }
  }
  let mut names = vec!["_cons".to_owned()];
  names.extend(within.parameter_names.clone());
  let mut parameters = vec![common_intercept];
  parameters.extend(within.coefficients.iter().map(|c| c.value));
  Ok(PostEstimationModel {
    parameter_names: names.clone(),
    parameters,
    covariance: CovarianceMatrix::new(names, CovarianceType::NonRobust, matrix)
      .map_err(|error| error.to_string())?,
    degrees_of_freedom: within.fit_statistics.degrees_of_freedom,
  })
}

fn unit_effects_f_test(
  problem: &EstimationProblem,
  within: &LeastSquaresResult,
  group_count: usize,
) -> (Option<UnitEffectsFTest>, Option<String>) {
  if matches!(
    &within.covariance.covariance_type,
    CovarianceType::Cluster(_)
  ) {
    return (
      None,
      Some(
        "the classical homoskedastic reference is withheld for unit-clustered covariance".into(),
      ),
    );
  }
  let unavailable = |reason: &str| (None, Some(reason.to_owned()));
  let Some(df_num) = group_count.checked_sub(1).filter(|&df| df > 0) else {
    return unavailable("the retained panel has no testable unit-effect restrictions");
  };
  let df_denom = within.fit_statistics.degrees_of_freedom;
  if df_denom == 0 {
    return unavailable("the within fit has no residual degrees of freedom");
  }
  let Ok(pooled) = fit_least_squares_with_options(
    problem,
    &LeastSquaresOptions {
      covariance_type: CovarianceType::NonRobust,
    },
  ) else {
    return unavailable("the same-sample pooled comparison could not be estimated");
  };
  let (Some(rss_pooled), Some(rss_within)) = (
    pooled.fit_statistics.residual_sum_of_squares,
    within.fit_statistics.residual_sum_of_squares,
  ) else {
    return unavailable("the pooled or within residual sum of squares is unavailable");
  };
  if !rss_pooled.is_finite() || !rss_within.is_finite() || rss_within <= 0.0 {
    return unavailable("the nested-model residual variance is degenerate or nonfinite");
  }
  let reduction = rss_pooled - rss_within;
  if !reduction.is_finite() || reduction < 0.0 {
    return unavailable("the pooled-versus-within residual comparison is numerically invalid");
  }
  let f_statistic = (reduction / df_num as f64) / (rss_within / df_denom as f64);
  let p_value = f_distribution_survival_probability(f_statistic, df_num as f64, df_denom as f64);
  if !f_statistic.is_finite() || !p_value.is_finite() || !(0.0..=1.0).contains(&p_value) {
    return unavailable("the nested-model F reference is nonfinite");
  }
  (
    Some(UnitEffectsFTest {
      f_statistic,
      df_num,
      df_denom,
      p_value,
    }),
    None,
  )
}

fn mundlak_unit_effects_test(
  problem: &EstimationProblem,
  entity_variable: &str,
  effects: &[FixedEffect],
  group_index: &[usize],
) -> (Option<MundlakTest>, Option<String>) {
  let unavailable = |reason: &str| (None, Some(reason.to_owned()));
  let g = effects.len();
  if g < 2 {
    return unavailable("the retained panel has fewer than two units for a cluster-robust test");
  }
  let n = problem.observation_count();
  let k = problem.predictor_names.len();
  let mut varying = Vec::new();
  let mut tested_variables = Vec::new();
  for j in 0..k {
    let mut min_m = f64::INFINITY;
    let mut max_m = f64::NEG_INFINITY;
    for unit in effects {
      let m = unit.predictor_means[j];
      min_m = min_m.min(m);
      max_m = max_m.max(m);
    }
    if max_m - min_m > 1e-12 * (1.0 + max_m.abs().max(min_m.abs())) {
      varying.push(j);
      tested_variables.push(problem.predictor_names[j].clone());
    }
  }
  let q = varying.len();
  if q == 0 {
    return unavailable("no predictor has between-unit variation for the Mundlak test");
  }
  if q >= g {
    return unavailable("too few panel units relative to tested unit means");
  }
  if n <= 1 + k + q {
    return unavailable("insufficient observations for the Mundlak augmented regression");
  }
  let mut aug_names = problem.predictor_names.clone();
  for &j in &varying {
    aug_names.push(format!("__mundlak_mean_{}", problem.predictor_names[j]));
  }
  let aug_design: Vec<Vec<f64>> = problem
    .design_matrix
    .iter()
    .zip(group_index)
    .map(|(row, &unit_idx)| {
      let mut r = row.clone();
      for &j in &varying {
        r.push(effects[unit_idx].predictor_means[j]);
      }
      r
    })
    .collect();
  let Ok(mut aug_problem) = EstimationProblem::new(
    problem.outcome.clone(),
    aug_names,
    problem.response.clone(),
    aug_design,
  ) else {
    return unavailable("could not construct Mundlak augmented problem");
  };
  aug_problem.include_intercept = true;
  let unit_keys: Vec<String> = group_index
    .iter()
    .map(|&idx| effects[idx].key.clone())
    .collect();
  aug_problem.sample = Some(crate::EstimationSample {
    total_observations: n,
    dropped_observations: 0,
    retained_indices: (0..n).collect(),
    weights: None,
    cluster_groups: Some(unit_keys),
  });
  let Ok(aug_fit) = fit_least_squares_with_options(
    &aug_problem,
    &LeastSquaresOptions {
      covariance_type: CovarianceType::Cluster(entity_variable.to_owned()),
    },
  ) else {
    return unavailable("Mundlak augmented regression could not be estimated");
  };
  let total_params = 1 + k + q;
  let mut r_matrix = vec![vec![0.0; total_params]; q];
  for (row_idx, r_row) in r_matrix.iter_mut().enumerate() {
    r_row[1 + k + row_idx] = 1.0;
  }
  let rhs = vec![0.0; q];
  let Ok(test) =
    PostEstimationModel::from_least_squares(&aug_fit).test_linear_hypothesis(&r_matrix, &rhs)
  else {
    return unavailable("Mundlak cluster-robust Wald test is rank-deficient");
  };
  let p_value =
    f_distribution_survival_probability(test.f_statistic, test.df_num as f64, test.df_denom as f64);
  if !test.f_statistic.is_finite() || !p_value.is_finite() {
    return unavailable("Mundlak cluster-robust Wald test is nonfinite");
  }
  (
    Some(MundlakTest {
      f_statistic: test.f_statistic,
      df_num: test.df_num,
      df_denom: test.df_denom,
      p_value,
      tested_variables,
    }),
    None,
  )
}

/// Unweighted one-way FE with unit groups in problem.sample.cluster_groups. The input
/// intercept flag must be true: the mean model absorbs one intercept per unit.
/// Classical DF is N-G-p; clustered covariance uses the plm `sss` correction
/// G/(G-1)*(N-1)/(N-p), not N-G-p, because the effects are nested in the clusters.
pub fn fit_fixed_effects(
  problem: &EstimationProblem,
  entity_variable: &str,
  clustered: bool,
) -> Result<FixedEffectsResult, StatsError> {
  problem.validate()?;
  if !problem.include_intercept || problem.weights.is_some() || problem.predictor_names.is_empty() {
    return Err(StatsError::InvalidEstimation(
      "within FE requires unit intercepts, at least one predictor and no weights".into(),
    ));
  }
  if entity_variable.is_empty() {
    return Err(StatsError::InvalidParameterName(
      "entity variable must be named".into(),
    ));
  }
  let n = problem.response.len();
  let p = problem.predictor_names.len();
  let keys = problem
    .sample
    .as_ref()
    .and_then(|sample| sample.cluster_groups.as_ref())
    .ok_or_else(|| {
      StatsError::InvalidEstimation("within FE requires sample-aligned unit identifiers".into())
    })?;
  if keys.len() != n {
    return Err(StatsError::DimensionMismatch(
      "unit identifiers must align with the estimation sample".into(),
    ));
  }
  let sample = problem.sample.as_ref().unwrap();
  if n.checked_add(sample.dropped_observations) != Some(sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .any(|&index| index >= sample.total_observations)
  {
    return Err(StatsError::DimensionMismatch(
      "invalid candidate-row sample mapping".into(),
    ));
  }
  let groups = PanelGroups::new(keys);
  let g = groups.members.len();
  if n <= g + p {
    return Err(StatsError::ZeroDegreesOfFreedom {
      observations: n,
      parameters: g + p,
    });
  }
  let df = n - g - p;
  let mut effects: Vec<_> = groups
    .means(problem)?
    .into_iter()
    .map(|unit| FixedEffect {
      key: unit.key,
      observation_count: unit.observation_count,
      response_mean: unit.response_mean,
      predictor_means: unit.predictor_means,
      intercept: 0.0,
      effect: 0.0,
    })
    .collect();
  let group_index = groups.group_index;
  let members = groups.members;
  let mut projected = problem.clone();
  projected.include_intercept = false;
  for (row, &index) in group_index.iter().enumerate() {
    projected.response[row] = problem.response[row] - effects[index].response_mean;
    for j in 0..p {
      projected.design_matrix[row][j] =
        problem.design_matrix[row][j] - effects[index].predictor_means[j];
    }
  }
  if problem
    .sample
    .as_ref()
    .is_some_and(|sample| sample.weights.is_some())
  {
    return Err(StatsError::InvalidEstimation(
      "within FE does not support sample weights".into(),
    ));
  }
  let covariance_type = if clustered {
    CovarianceType::Cluster(entity_variable.into())
  } else {
    CovarianceType::NonRobust
  };
  let mut within =
    fit_least_squares_with_options(&projected, &LeastSquaresOptions { covariance_type })?;
  if !clustered {
    let correction = (n - p) as f64 / df as f64;
    for row in &mut within.covariance.matrix {
      for entry in row {
        *entry *= correction;
      }
    }
    let se = within.covariance.standard_errors();
    within.coefficients = within
      .coefficients
      .iter()
      .zip(se)
      .map(|(coefficient, se)| {
        let p_value = (se > 0.0).then(|| student_t_pvalue(coefficient.value / se, df as f64));
        CoefficientEstimate::new(&coefficient.name, coefficient.value, Some(se), p_value)
      })
      .collect();
  }
  let rss = within.fit_statistics.residual_sum_of_squares.unwrap();
  let within_tss = within.fit_statistics.total_sum_of_squares.unwrap();
  if !rss.is_finite()
    || !within_tss.is_finite()
    || within
      .covariance
      .matrix
      .iter()
      .flatten()
      .any(|value| !value.is_finite())
  {
    return Err(StatsError::NonFiniteValue(
      "within covariance or sums of squares overflowed".into(),
    ));
  }
  within.fit_statistics.degrees_of_freedom = df;
  within.fit_statistics.root_mse = Some((rss / df as f64).sqrt());
  // Different packages adjust within R² against different TSS degrees of freedom.
  // Leave that optional measure unavailable rather than silently select one.
  within.fit_statistics.adjusted_r_squared = None;
  within.fit_statistics.f_statistic =
    (!clustered && rss > 0.0).then(|| ((within_tss - rss) / p as f64) / (rss / df as f64));
  within.fit_statistics.log_likelihood = None;
  within.diagnostics.method = "within_fixed_effects".into();
  let beta: Vec<_> = within
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .collect();
  let grand_y = average(problem.response.iter().copied())?;
  let grand_x = (0..p)
    .map(|j| average(problem.design_matrix.iter().map(|row| row[j])))
    .collect::<Result<Vec<_>, _>>()?;
  let common_intercept = grand_y - grand_x.iter().zip(&beta).map(|(x, b)| x * b).sum::<f64>();
  for effect in &mut effects {
    effect.intercept = effect.response_mean
      - effect
        .predictor_means
        .iter()
        .zip(&beta)
        .map(|(x, b)| x * b)
        .sum::<f64>();
    effect.effect = effect.intercept - common_intercept;
    if !effect.intercept.is_finite() || !effect.effect.is_finite() || !common_intercept.is_finite()
    {
      return Err(StatsError::NonFiniteValue(
        "unit intercept recovery overflowed".into(),
      ));
    }
  }
  let fitted_values = within
    .fitted_values
    .iter()
    .zip(&group_index)
    .map(|(value, &index)| value + effects[index].response_mean)
    .collect::<Vec<_>>();
  if fitted_values.iter().any(|value| !value.is_finite()) {
    return Err(StatsError::NonFiniteValue(
      "conditional fitted values overflowed".into(),
    ));
  }
  let tss = problem
    .response
    .iter()
    .map(|value| (value - grand_y).powi(2))
    .sum::<f64>();
  if !tss.is_finite() {
    return Err(StatsError::NonFiniteValue(
      "level total sum of squares overflowed".into(),
    ));
  }
  let conditional_r_squared = (tss > 0.0).then(|| (1.0 - rss / tss).clamp(0.0, 1.0));
  let minimum_group_size = members.iter().map(Vec::len).min().unwrap();
  let maximum_group_size = members.iter().map(Vec::len).max().unwrap();
  let singleton_groups = members.iter().filter(|rows| rows.len() == 1).count();
  let (unit_effects_f_test, unit_effects_f_test_unavailable_reason) =
    unit_effects_f_test(problem, &within, g);
  let (mundlak_test, mundlak_test_unavailable_reason) =
    mundlak_unit_effects_test(problem, entity_variable, &effects, &group_index);
  let (normalized_level, normalized_level_unavailable_reason) =
    match normalized_level_model(&within, common_intercept, &grand_x) {
      Ok(model) => (Some(model), None),
      Err(reason) => (None, Some(reason)),
    };
  Ok(FixedEffectsResult {
    entity_variable: entity_variable.into(),
    outcome: problem.outcome.clone(),
    within,
    effects,
    fitted_values,
    common_intercept,
    normalized_level,
    normalized_level_unavailable_reason,
    conditional_r_squared,
    minimum_group_size,
    maximum_group_size,
    singleton_groups,
    unit_effects_f_test,
    unit_effects_f_test_unavailable_reason,
    mundlak_test,
    mundlak_test_unavailable_reason,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn unrepresentable_new_covariance_is_withheld_without_mutating_slope_state() {
    let mut problem = EstimationProblem::new(
      "y",
      vec!["x".into()],
      vec![1.0, 2.2, 2.8, 4.1],
      vec![vec![0.0], vec![1.0], vec![2.0], vec![3.0]],
    )
    .unwrap();
    problem.include_intercept = false;
    let mut within = fit_least_squares_with_options(
      &problem,
      &LeastSquaresOptions {
        covariance_type: CovarianceType::NonRobust,
      },
    )
    .unwrap();
    within.covariance.matrix[0][0] = f64::MAX;
    let before = within.clone();
    assert!(
      normalized_level_model(&within, 1.0, &[2.0])
        .unwrap_err()
        .contains("nonfinite")
    );
    assert_eq!(within, before);
    within.covariance.matrix[0][0] = -1.0;
    assert!(
      normalized_level_model(&within, 1.0, &[0.0])
        .unwrap_err()
        .contains("negative variance")
    );
  }

  #[test]
  fn mundlak_cluster_robust_unit_effects_test_matches_r() {
    let y = [
      3.672494, 6.724182, 5.375756, 4.662485, 3.861256, 4.723812, 3.253936, 4.028576, 7.439628,
      8.385592, 6.693405, 6.289860, -3.308720, -3.200833, -2.443320, -3.102693, 5.908222, 6.929198,
      5.168984, 3.596640, 1.711634, 5.766858, 3.708953, 3.161253, -4.285203, -3.168041, -5.001001,
      -5.778548, -3.109730, -1.972720, -3.870061, -1.400928, -2.204549, -1.133353, 2.892801,
      -0.108070, 1.503024, 5.413742, 1.255868, 1.007339, -1.779467, -5.113184, -1.485743,
      -5.025213, 5.774054, 6.127108, 6.587574, 9.237621, -3.132005, -2.138970, -2.061155,
      -2.537190, 1.133765, 0.018352, 1.524731, -0.206572, 0.994328, 0.410868, 0.537187, 3.347481,
    ];
    let x1 = [
      0.989091, 1.987729, 2.291913, 2.911251, 2.304429, 1.202866, 2.453687, 1.216474, 3.791391,
      3.819433, 2.837516, 1.736333, -2.039129, -2.155174, -0.538051, -1.863498, 2.046208, 2.858502,
      1.953473, 0.786481, 0.401298, 2.050686, 0.661333, 0.562328, -1.061014, -0.761055, -1.486433,
      -2.102843, -1.294152, -1.116233, -2.250160, -1.280023, -2.675962, -2.377925, 0.032051,
      -0.647795, -0.567972, 1.120589, -0.498144, -1.339937, -1.290109, -2.236918, -1.097531,
      -2.666966, 1.410647, 1.120664, 1.193686, 1.642222, -2.125832, -1.443406, -0.871994,
      -1.396697, -0.730124, -0.678345, -0.493615, -1.147944, -0.440609, -0.984890, -0.757965,
      0.729967,
    ];
    let x2 = [
      0.186346, -0.852189, 0.642667, 0.706515, 1.286454, -0.703653, 1.454849, -1.076983, 0.085503,
      0.050143, 0.510339, -0.906114, -0.056851, -0.353075, 0.141126, -0.232689, 0.602868, 1.188810,
      1.448173, 1.109343, 0.565631, -1.354352, -1.354640, -0.963790, 2.698141, 1.876915, 2.886574,
      1.294060, 1.085099, 0.226899, 1.427002, -1.134937, -0.020713, -1.418461, -0.982254, 0.826768,
      -2.724808, -2.947940, -1.192807, -2.688355, -2.278758, -0.139293, -1.682203, -1.084668,
      -2.345641, -2.447785, -3.566365, -4.129251, 0.047258, 0.537733, 0.508491, 0.844758,
      -1.092897, 0.044318, -1.405406, -0.154009, 0.046324, -0.112572, -1.292950, -0.352078,
    ];
    let entities: Vec<String> = (0..60).map(|i| format!("{}", i / 4 + 1)).collect();
    let design: Vec<Vec<f64>> = x1.iter().zip(x2).map(|(&a, b)| vec![a, b]).collect();
    let mut problem =
      EstimationProblem::new("y", vec!["x1".into(), "x2".into()], y.to_vec(), design).unwrap();
    problem.sample = Some(crate::EstimationSample {
      total_observations: 60,
      dropped_observations: 0,
      retained_indices: (0..60).collect(),
      weights: None,
      cluster_groups: Some(entities),
    });
    let clustered = fit_fixed_effects(&problem, "id", true).unwrap();
    assert!(clustered.unit_effects_f_test.is_none());
    let mundlak = clustered.mundlak_test.as_ref().expect("mundlak test");
    assert_eq!(mundlak.df_num, 2);
    assert_eq!(mundlak.df_denom, 14);
    assert_eq!(mundlak.tested_variables, vec!["x1", "x2"]);
    assert!(
      (mundlak.f_statistic - 12.716843532429).abs() < 1e-4,
      "got {}",
      mundlak.f_statistic
    );
    assert!((mundlak.p_value - 0.000710926250).abs() < 1e-6);
  }
}
