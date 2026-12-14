use crate::{
  EstimationProblem, EstimationSample, LeastSquaresResult, QuantileBootstrapResult, StatsError,
  bootstrap_quantiles, bootstrap_quantiles_clustered, bootstrap_quantiles_with_draws,
  fit_least_squares,
};
use serde::{Deserialize, Serialize};

const BAND_CRITICAL_VALUE: f64 = 1.96;
pub const GRID_SUP_T_METHOD: &str = "simultaneous_grid_sup_t_type1";
pub const POINTWISE_NORMAL_METHOD: &str = "pointwise_normal_fixed_1.96";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantileSlopeBandPoint {
  /// Requested conditional quantile.
  pub quantile: f64,
  /// Original-sample coefficient for the selected predictor.
  pub estimate: f64,
  /// Square root of that coefficient's diagonal in the joint bootstrap covariance.
  pub standard_error: f64,
  /// Lower endpoint using the reported critical value.
  pub lower: f64,
  /// Upper endpoint using the reported critical value.
  pub upper: f64,
}

/// Coefficient bands and provenance from one common pairs bootstrap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantileSlopeBandResult {
  /// Outcome used to prepare the shared estimation sample.
  pub outcome: String,
  /// Predictor whose slope is reported at each quantile.
  pub coefficient: String,
  /// Quantiles in the requested, strictly increasing order.
  pub quantiles: Vec<f64>,
  /// Rows retained after joint finite-case selection.
  pub observation_count: usize,
  /// Number of common row or whole-cluster bootstrap draws.
  pub replications: usize,
  /// Explicit unsigned seed passed to the common-draw bootstrap.
  pub seed: u64,
  /// Versioned identifier for the bootstrap random-number stream.
  pub rng: String,
  /// Nominal coverage level for the selected interval family.
  pub confidence_level: f64,
  /// Machine-readable reference distribution label.
  pub reference_distribution: String,
  /// Common critical value used for both endpoints.
  pub critical_value: f64,
  /// Machine-readable interval method label.
  pub band_method: String,
  /// Machine-readable common-draw covariance and denominator convention.
  pub covariance_convention: String,
  /// True when targeting simultaneous coverage on the requested finite grid.
  pub simultaneous_coverage: bool,
  /// Whole-cluster pairs use the first complete-case occurrence of each key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_count: Option<usize>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_sizes: Option<Vec<usize>>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub replicate_observation_counts: Option<Vec<usize>>,
  /// OLS slope for the same retained sample and design.
  pub ols_coefficient: f64,
  /// One estimate, standard error and pair of endpoints per quantile.
  pub points: Vec<QuantileSlopeBandPoint>,
  /// Optional fit-time row positions and candidate/dropped counts.
  pub sample: Option<EstimationSample>,
}

fn invalid(message: impl Into<String>) -> StatsError {
  StatsError::InvalidEstimation(format!("quantile slope bands: {}", message.into()))
}

/// Joint IID row-bootstrap coefficient bands for one selected quantile slope.
/// The displayed endpoints use the original author's fixed `estimate ± 1.96 SE`
/// convention. They are pointwise normal-approximation intervals, not bands
/// with a simultaneous-coverage guarantee.
///
/// `coefficient` must name one predictor, and `quantiles` must contain at least
/// two strictly increasing values in `[0.05, 0.95]`. The input must be an
/// unweighted design; the underlying fit and bootstrap enforce rank, replication
/// and work limits. The problem is not mutated. Errors cover invalid requests,
/// failed OLS or quantile fits, bootstrap failures and nonrepresentable results.
pub fn quantile_slope_bands(
  problem: &EstimationProblem,
  quantiles: &[f64],
  coefficient: &str,
  replications: usize,
  seed: u64,
) -> Result<QuantileSlopeBandResult, StatsError> {
  quantile_slope_bands_with_options(
    problem,
    quantiles,
    coefficient,
    replications,
    seed,
    None,
    false,
  )
}

/// Select the empirical 95% quantile of the maximum absolute standardized
/// deviation. The center is the original sample estimate, not a bootstrap mean.
/// Each column is in replication order and the scale is fixed across draws.
/// See Montiel Olea & Plagborg-Møller, supplement A.2, Algorithm 3.
fn sup_t_critical_value(
  fit: &QuantileBootstrapResult,
  columns: &[Vec<f64>],
  width: usize,
  position: usize,
) -> Result<f64, StatsError> {
  let mut maxima = vec![0.0_f64; fit.replications];
  for j in (position..columns.len()).step_by(width) {
    let b = &fit.coefficients[j];
    let scale = columns[j]
      .iter()
      .fold(b.estimate.abs(), |a, x| a.max(x.abs()));
    if b.standard_error <= 8. * f64::EPSILON * scale {
      return Err(invalid(format!(
        "simultaneous bands require resolvable bootstrap variation for {}",
        b.name
      )));
    }
    for (m, value) in maxima.iter_mut().zip(&columns[j]) {
      let score = (value - b.estimate).abs() / b.standard_error;
      if !score.is_finite() {
        return Err(invalid("nonfinite standardized slope deviation"));
      }
      *m = m.max(score);
    }
  }
  // Inverse empirical CDF (R type 1). The index is ceil(0.95 B) - 1.
  let index = maxima.len() - maxima.len() / 20 - 1;
  let critical = *maxima.select_nth_unstable_by(index, f64::total_cmp).1;
  if critical <= 0. {
    return Err(invalid("the 95% bootstrap maximum is zero"));
  }
  Ok(critical)
}

/// Estimate pointwise or simultaneous 95% bands for one stated coefficient
/// on the requested finite grid. Resample full groups when a key is supplied.
/// A zero or roundoff-scale SE cannot standardize a simultaneous band.
pub fn quantile_slope_bands_with_options(
  problem: &EstimationProblem,
  quantiles: &[f64],
  coefficient: &str,
  replications: usize,
  seed: u64,
  cluster: Option<&str>,
  simultaneous: bool,
) -> Result<QuantileSlopeBandResult, StatsError> {
  if cluster.is_some_and(|key| key.trim().is_empty()) {
    return Err(invalid("cluster name must be nonempty"));
  }
  if quantiles.len() < 2 {
    return Err(invalid(
      "at least two quantiles are required for a line plot",
    ));
  }
  let predictor_position = problem
    .predictor_names
    .iter()
    .position(|name| name == coefficient)
    .ok_or_else(|| invalid(format!("unknown coefficient: {coefficient}")))?;
  let parameter_position = predictor_position + usize::from(problem.include_intercept);

  let ols = fit_least_squares(problem)?;
  let ols_coefficient = coefficient_value(&ols, parameter_position, coefficient)?;
  let parameters_per_quantile = problem.parameter_count();
  let (bootstrap, critical_value) = if simultaneous {
    let (fit, draws) = bootstrap_quantiles_with_draws(
      problem,
      quantiles,
      replications,
      seed,
      None,
      cluster.is_some(),
    )?;
    let critical = sup_t_critical_value(
      &fit,
      &draws.columns,
      parameters_per_quantile,
      parameter_position,
    )?;
    (fit, critical)
  } else {
    let fit = if cluster.is_some() {
      bootstrap_quantiles_clustered(problem, quantiles, replications, seed)?
    } else {
      bootstrap_quantiles(problem, quantiles, replications, seed)?
    };
    (fit, BAND_CRITICAL_VALUE)
  };
  let points = bootstrap
    .quantiles
    .iter()
    .enumerate()
    .map(|(quantile_index, &quantile)| {
      let index = quantile_index * parameters_per_quantile + parameter_position;
      let estimate = bootstrap.coefficients[index].estimate;
      let variance = bootstrap.covariance_matrix[index][index];
      if !variance.is_finite() || variance < 0.0 {
        return Err(invalid(format!(
          "bootstrap variance for quantile {quantile} is not finite and nonnegative"
        )));
      }
      let standard_error = variance.sqrt();
      let width = critical_value * standard_error;
      let lower = estimate - width;
      let upper = estimate + width;
      if [estimate, standard_error, lower, upper]
        .iter()
        .any(|value| !value.is_finite())
      {
        return Err(invalid(format!(
          "band for quantile {quantile} is not representable"
        )));
      }
      Ok(QuantileSlopeBandPoint {
        quantile,
        estimate,
        standard_error,
        lower,
        upper,
      })
    })
    .collect::<Result<Vec<_>, _>>()?;

  Ok(QuantileSlopeBandResult {
    outcome: bootstrap.outcome,
    coefficient: coefficient.to_owned(),
    quantiles: bootstrap.quantiles,
    observation_count: bootstrap.observation_count,
    replications: bootstrap.replications,
    seed: bootstrap.seed,
    rng: bootstrap.rng,
    confidence_level: 95.0,
    reference_distribution: if simultaneous {
      "bootstrap_max_absolute_standardized_deviation"
    } else {
      "asymptotic_standard_normal"
    }
    .into(),
    critical_value,
    band_method: if simultaneous {
      GRID_SUP_T_METHOD
    } else {
      POINTWISE_NORMAL_METHOD
    }
    .into(),
    covariance_convention: if cluster.is_some() {
      "common_whole_cluster_pairs_b_minus_1"
    } else {
      "common_iid_pairs_b_minus_1"
    }
    .into(),
    simultaneous_coverage: simultaneous,
    cluster_variable: cluster.map(str::to_owned),
    cluster_count: bootstrap.cluster_count,
    cluster_sizes: bootstrap.cluster_sizes,
    replicate_observation_counts: bootstrap.replicate_observation_counts,
    ols_coefficient,
    points,
    sample: bootstrap.sample,
  })
}

fn coefficient_value(
  result: &LeastSquaresResult,
  position: usize,
  name: &str,
) -> Result<f64, StatsError> {
  result
    .coefficients
    .get(position)
    .filter(|coefficient| coefficient.name == name)
    .map(|coefficient| coefficient.value)
    .filter(|value| value.is_finite())
    .ok_or_else(|| invalid(format!("OLS coefficient is unavailable: {name}")))
}
