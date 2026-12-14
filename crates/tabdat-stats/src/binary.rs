//! Unweighted Bernoulli ML and fractional-response quasi-ML: logit and
//! probit over one scaled Newton/QR core with family-specific link, observed
//! information, and marginal-effect conventions.

use crate::distributions::{
  chi_square_tail, normal_cdf, normal_pdf, normal_quantile, upper_mills_spacing,
};
use crate::matrix::{
  add_compensated, invert, qr_decompose_with_response, solve_upper_triangular, xtx_inverse_from_r,
};
use crate::{EstimationProblem, EstimationSample, StatsError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const TOLERANCE: f64 = 1e-10;
const NORMAL_95: f64 = 1.959963984540054;

/// Which binary response mechanism the maximum likelihood assumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryModel {
  Logit,
  Probit,
}

/// Minimum number of requested bins for a Hosmer–Lemeshow reference test.
pub const MIN_BINARY_GOODNESS_OF_FIT_GROUPS: usize = 3;
/// Maximum number of requested bins in the bounded binary GOF command.
pub const MAX_BINARY_GOODNESS_OF_FIT_GROUPS: usize = 20;

/// One quantile group in a retained binary Hosmer–Lemeshow report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryHosmerLemeshowGroup {
  pub group: usize,
  /// Upper fitted-probability boundary, inclusive.
  pub probability_upper_bound: f64,
  pub observation_count: usize,
  pub observed_events: usize,
  pub expected_events: f64,
  pub observed_nonevents: usize,
  pub expected_nonevents: f64,
}

/// Quantile-grouped Hosmer–Lemeshow calibration test for a binary fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryHosmerLemeshowResult {
  pub requested_group_count: usize,
  /// Tied fitted probabilities can make this smaller than requested.
  pub group_count: usize,
  pub statistic: f64,
  pub degrees_of_freedom: usize,
  pub p_value: f64,
  pub groups: Vec<BinaryHosmerLemeshowGroup>,
}

impl BinaryModel {
  fn label(self) -> &'static str {
    match self {
      Self::Logit => "logit",
      Self::Probit => "probit",
    }
  }
}

/// Normal Wald inference, with a fixed 95% confidence interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogitEstimate {
  pub name: String,
  pub value: f64,
  pub standard_error: f64,
  pub statistic: f64,
  pub p_value: f64,
  pub confidence_lower: f64,
  pub confidence_upper: f64,
}

/// Explicit iteration bound; runtime commands use the default bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogitOptions {
  pub max_iterations: usize,
}

impl Default for LogitOptions {
  fn default() -> Self {
    Self {
      max_iterations: 100,
    }
  }
}

/// Explicit iteration bound; runtime commands use the default bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbitOptions {
  pub max_iterations: usize,
}

impl Default for ProbitOptions {
  fn default() -> Self {
    Self {
      max_iterations: 100,
    }
  }
}

/// One-way ML score-sandwich metadata. Inference is normal, not Student t;
/// the G/(G-1) correction alone does not ensure reliable few-cluster inference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryCluster {
  pub variable: String,
  pub group_count: usize,
}

/// Joint zero test of all predictor-column coefficients, excluding an intercept.
/// Unavailable tests retain the requested df; no pseudoinverse or reduced-rank
/// reference is substituted. This does not invalidate the fitted model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryOmnibusWald {
  pub statistic: Option<f64>,
  pub degrees_of_freedom: usize,
  pub p_value: Option<f64>,
  pub unavailable_reason: Option<String>,
}

/// Descriptive binary classification counts and percentages at one probability cutpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryClassificationMetrics {
  pub cutoff: f64,
  pub observation_count: usize,
  pub actual_positive_count: usize,
  pub actual_negative_count: usize,
  pub predicted_positive_count: usize,
  pub predicted_negative_count: usize,
  pub true_positive: usize,
  pub false_positive: usize,
  pub false_negative: usize,
  pub true_negative: usize,
  /// Percentages on a 0–100 scale; absent when the denominator is zero.
  pub sensitivity: Option<f64>,
  pub specificity: Option<f64>,
  pub positive_predictive_value: Option<f64>,
  pub negative_predictive_value: Option<f64>,
  pub false_positive_rate_given_negative: Option<f64>,
  pub false_negative_rate_given_positive: Option<f64>,
  pub false_positive_rate_given_positive: Option<f64>,
  pub false_negative_rate_given_negative: Option<f64>,
  pub correctly_classified: Option<f64>,
}

/// Summarize binary predictions, classifying `p >= cutoff` as positive.
///
/// This is descriptive in-sample classification: it does not estimate
/// uncertainty, choose a cutpoint or imply a probability-model diagnostic.
pub fn binary_classification(
  outcomes: &[f64],
  predicted_probabilities: &[f64],
  cutoff: f64,
) -> Result<BinaryClassificationMetrics, StatsError> {
  if outcomes.len() != predicted_probabilities.len() {
    return Err(StatsError::DimensionMismatch(format!(
      "outcome length ({}) must match probability length ({})",
      outcomes.len(),
      predicted_probabilities.len()
    )));
  }
  if outcomes.is_empty() {
    return Err(StatsError::EmptySample);
  }
  if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) {
    return Err(StatsError::InvalidEstimation(
      "classification cutoff must be finite and between 0 and 1".into(),
    ));
  }

  let mut true_positive = 0usize;
  let mut false_positive = 0usize;
  let mut false_negative = 0usize;
  let mut true_negative = 0usize;
  for (&outcome, &probability) in outcomes.iter().zip(predicted_probabilities) {
    if !outcome.is_finite() || !probability.is_finite() {
      return Err(StatsError::NonFiniteValue(
        "classification outcomes and probabilities must be finite".into(),
      ));
    }
    if outcome != 0.0 && outcome != 1.0 {
      return Err(StatsError::InvalidEstimation(
        "classification outcomes must be exactly 0 or 1".into(),
      ));
    }
    if !(0.0..=1.0).contains(&probability) {
      return Err(StatsError::InvalidEstimation(
        "classification probabilities must be between 0 and 1".into(),
      ));
    }
    match (outcome == 1.0, probability >= cutoff) {
      (true, true) => true_positive += 1,
      (false, true) => false_positive += 1,
      (true, false) => false_negative += 1,
      (false, false) => true_negative += 1,
    }
  }

  let actual_positive_count = true_positive + false_negative;
  let actual_negative_count = false_positive + true_negative;
  let predicted_positive_count = true_positive + false_positive;
  let predicted_negative_count = false_negative + true_negative;
  let percent = |numerator: usize, denominator: usize| {
    (denominator > 0).then(|| 100.0 * numerator as f64 / denominator as f64)
  };

  Ok(BinaryClassificationMetrics {
    cutoff,
    observation_count: outcomes.len(),
    actual_positive_count,
    actual_negative_count,
    predicted_positive_count,
    predicted_negative_count,
    true_positive,
    false_positive,
    false_negative,
    true_negative,
    sensitivity: percent(true_positive, actual_positive_count),
    specificity: percent(true_negative, actual_negative_count),
    positive_predictive_value: percent(true_positive, predicted_positive_count),
    negative_predictive_value: percent(true_negative, predicted_negative_count),
    false_positive_rate_given_negative: percent(false_positive, actual_negative_count),
    false_negative_rate_given_positive: percent(false_negative, actual_positive_count),
    false_positive_rate_given_positive: percent(false_positive, predicted_positive_count),
    false_negative_rate_given_negative: percent(false_negative, predicted_negative_count),
    correctly_classified: percent(true_positive + true_negative, outcomes.len()),
  })
}

#[derive(Clone, Copy)]
enum BinaryCovariance<'a> {
  ModelBased,
  Robust,
  Cluster(&'a str),
}

/// Unweighted pooled-Bernoulli binary maximum likelihood result (logit
/// or probit). Covariance convention is family-specific: inverse Fisher
/// information for `Logit`, inverse observed information evaluated at the
/// converged coefficients for `Probit`, both without an N-K correction.
/// With `robust`, the covariance is instead the score sandwich with N/(N-1)
/// scaling, or G/(G-1) when `cluster` is present (not linear HC1).
/// Coefficient/AME inference is
/// asymptotic normal, never Student t; ordinary LR inference is suppressed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryMleResult {
  pub model: BinaryModel,
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub event_count: usize,
  pub coefficients: Vec<LogitEstimate>,
  pub covariance: Vec<Vec<f64>>,
  /// Score sandwich using the converged observed-information bread.
  #[serde(default)]
  pub robust: bool,
  #[serde(default)]
  pub cluster: Option<BinaryCluster>,
  /// Present for robust/clustered fits only; inference is asymptotic chi-square.
  #[serde(default)]
  pub omnibus_wald: Option<BinaryOmnibusWald>,
  pub log_likelihood: f64,
  pub null_log_likelihood: f64,
  pub likelihood_ratio: f64,
  pub likelihood_ratio_df: usize,
  /// None for robust fits or an intercept-only model (zero restrictions).
  pub likelihood_ratio_p_value: Option<f64>,
  pub mcfadden_r_squared: f64,
  /// Information evaluations, including the final convergence check.
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
  pub fitted_probabilities: Vec<f64>,
  /// Stable p*(1-p), even when a probability rounds to exactly one.
  pub fitted_weights: Vec<f64>,
  pub sample: Option<EstimationSample>,
}

/// Current-row fitted probability and its pointwise parameter uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryProbabilityPrediction {
  pub estimate: f64,
  pub standard_error: f64,
  /// Present only when a confidence level was requested.
  pub lower: Option<f64>,
  /// Present only when a confidence level was requested.
  pub upper: Option<f64>,
}

/// Compute current-row probability uncertainty conditional on the supplied
/// design row. The retained covariance already reflects the fit's
/// model-based, row-robust or one-way clustered choice. Intervals are formed
/// on the latent-index scale and transformed through the fitted link.
pub fn binary_probability_prediction(
  result: &BinaryMleResult,
  design: &[f64],
  interval_level: Option<f64>,
) -> Result<BinaryProbabilityPrediction, StatsError> {
  response_mean_prediction(
    result.model,
    &result.coefficients,
    &result.covariance,
    design,
    interval_level,
  )
}

/// Mean and parameter uncertainty for either Bernoulli ML or fractional QML.
/// The design row must already include the intercept column when fitted.
pub fn response_mean_prediction(
  model: BinaryModel,
  coefficients: &[LogitEstimate],
  covariance: &[Vec<f64>],
  design: &[f64],
  interval_level: Option<f64>,
) -> Result<BinaryProbabilityPrediction, StatsError> {
  let parameter_count = coefficients.len();
  if design.len() != parameter_count
    || covariance.len() != parameter_count
    || covariance.iter().any(|row| row.len() != parameter_count)
  {
    return Err(StatsError::DimensionMismatch(
      "binary prediction design and covariance dimensions must match coefficients".into(),
    ));
  }
  if parameter_count == 0 {
    return Err(StatsError::DimensionMismatch(
      "binary prediction requires at least one fitted coefficient".into(),
    ));
  }
  if design.iter().any(|value| !value.is_finite())
    || coefficients
      .iter()
      .any(|coefficient| !coefficient.value.is_finite())
    || covariance.iter().flatten().any(|value| !value.is_finite())
  {
    return Err(StatsError::NonFiniteValue(
      "binary prediction design, coefficients and covariance must be finite".into(),
    ));
  }
  if let Some(level) = interval_level
    && (!level.is_finite() || !(0.0..100.0).contains(&level))
  {
    return Err(StatsError::InvalidEstimation(
      "prediction interval level must be finite and strictly between 0 and 100".into(),
    ));
  }

  let mut eta = 0.0;
  let mut eta_correction = 0.0;
  for (coefficient, value) in coefficients.iter().zip(design) {
    let term = coefficient.value * value;
    if !term.is_finite() {
      return Err(StatsError::EstimationFailed(
        "binary prediction index is not finite".into(),
      ));
    }
    add_compensated(&mut eta, &mut eta_correction, term);
  }
  if !eta.is_finite() {
    return Err(StatsError::EstimationFailed(
      "binary prediction index is not finite".into(),
    ));
  }

  let design_scale = design
    .iter()
    .fold(0.0_f64, |maximum, value| maximum.max(value.abs()));
  let covariance_scale = covariance
    .iter()
    .flatten()
    .fold(0.0_f64, |maximum, value| maximum.max(value.abs()));
  let standard_error_eta = if design_scale == 0.0 || covariance_scale == 0.0 {
    0.0
  } else {
    let scaled_design = design
      .iter()
      .map(|value| value / design_scale)
      .collect::<Vec<_>>();
    let mut variance = 0.0;
    let mut variance_correction = 0.0;
    let mut magnitude = 0.0;
    let mut magnitude_correction = 0.0;
    for row in 0..parameter_count {
      for column in 0..parameter_count {
        let term =
          scaled_design[row] * (covariance[row][column] / covariance_scale) * scaled_design[column];
        add_compensated(&mut variance, &mut variance_correction, term);
        add_compensated(&mut magnitude, &mut magnitude_correction, term.abs());
      }
    }
    if variance < 0.0 {
      let roundoff_bound = 64.0 * f64::EPSILON * magnitude;
      if variance >= -roundoff_bound {
        variance = 0.0;
      } else {
        return Err(StatsError::EstimationFailed(
          "binary prediction variance is negative".into(),
        ));
      }
    }
    if variance == 0.0 {
      0.0
    } else {
      let log_standard_error =
        design_scale.ln() + 0.5 * covariance_scale.ln() + 0.5 * variance.ln();
      let standard_error = log_standard_error.exp();
      if !standard_error.is_finite() {
        return Err(StatsError::EstimationFailed(
          "binary prediction standard error is not finite".into(),
        ));
      }
      standard_error
    }
  };
  let (estimate, derivative) = binary_link_and_derivative(model, eta);
  let standard_error = derivative * standard_error_eta;
  if !estimate.is_finite() || !(0.0..=1.0).contains(&estimate) || !standard_error.is_finite() {
    return Err(StatsError::EstimationFailed(
      "binary probability prediction is not finite".into(),
    ));
  }
  let (lower, upper) = if let Some(level) = interval_level {
    let critical = normal_quantile(0.5 + level / 200.0);
    if !critical.is_finite() || critical <= 0.0 {
      return Err(StatsError::InvalidEstimation(
        "prediction interval level has no representable normal critical value".into(),
      ));
    }
    let half_width = critical * standard_error_eta;
    if !half_width.is_finite() {
      return Err(StatsError::EstimationFailed(
        "binary prediction interval width is not finite".into(),
      ));
    }
    let lower = binary_link_and_derivative(model, eta - half_width).0;
    let upper = binary_link_and_derivative(model, eta + half_width).0;
    if !lower.is_finite()
      || !upper.is_finite()
      || lower < 0.0
      || lower > estimate
      || estimate > upper
      || upper > 1.0
    {
      return Err(StatsError::EstimationFailed(
        "binary probability interval endpoints are invalid".into(),
      ));
    }
    (Some(lower), Some(upper))
  } else {
    (None, None)
  };

  Ok(BinaryProbabilityPrediction {
    estimate,
    standard_error,
    lower,
    upper,
  })
}

/// Test arbitrary linear restrictions on a retained logit or probit fit.
///
/// The selected model-based, independent-row robust or clustered covariance is
/// used as stored. The returned Wald statistic has an asymptotic chi-square
/// reference; no residual-F or few-cluster correction is implied.
pub fn binary_wald_test(
  result: &BinaryMleResult,
  r_matrix: &[Vec<f64>],
  r_vector: &[f64],
) -> Result<crate::WaldChiSquareTestResult, StatsError> {
  let coefficient_names = result
    .coefficients
    .iter()
    .map(|coefficient| coefficient.name.clone())
    .collect::<Vec<_>>();
  crate::post_estimation::validate_mean_coefficient_names(
    &coefficient_names,
    &result.predictor_names,
    result.include_intercept,
  )?;
  let parameters = result
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .collect::<Vec<_>>();
  crate::post_estimation::wald_chi_square_test(&parameters, &result.covariance, r_matrix, r_vector)
}

/// Evaluate an affine combination of retained logit or probit coefficients.
///
/// Uses the selected model-based, row-robust or one-way clustered covariance
/// and an asymptotic standard-normal reference. Factor dummy coefficients are
/// ordinary retained mean coefficients and may be named directly.
pub fn binary_linear_combination(
  result: &BinaryMleResult,
  weights: &[f64],
  offset: f64,
  confidence_level: f64,
) -> Result<crate::NormalLinearCombinationInferenceResult, StatsError> {
  let coefficient_names = result
    .coefficients
    .iter()
    .map(|coefficient| coefficient.name.clone())
    .collect::<Vec<_>>();
  crate::post_estimation::validate_mean_coefficient_names(
    &coefficient_names,
    &result.predictor_names,
    result.include_intercept,
  )?;
  let parameters = result
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .collect::<Vec<_>>();
  crate::post_estimation::linear_combination_normal_inference(
    &parameters,
    &result.covariance,
    weights,
    offset,
    confidence_level,
  )
}

/// Test grouped calibration on the retained model-based binary estimation sample.
///
/// The requested quantiles are formed over ordered fitted probabilities. Rows
/// with exactly equal fitted probabilities remain together at a cut boundary,
/// so the returned number of nonempty groups can be smaller than requested.
/// Robust, clustered and weighted fits are rejected because the standard
/// Hosmer–Lemeshow chi-square reference does not adjust for them. This follows
/// the grouped `estat gof, group(#)` construction in the Stata Base Reference
/// Manual (<https://www.stata.com/manuals/restatgof.pdf>); a bare
/// covariate-pattern Pearson test is a separate procedure.
pub fn binary_hosmer_lemeshow_test(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  requested_group_count: usize,
) -> Result<BinaryHosmerLemeshowResult, StatsError> {
  if !(MIN_BINARY_GOODNESS_OF_FIT_GROUPS..=MAX_BINARY_GOODNESS_OF_FIT_GROUPS)
    .contains(&requested_group_count)
  {
    return Err(invalid(
      result.model,
      "Hosmer-Lemeshow group count must be an integer from 3 to 20",
    ));
  }
  problem.validate()?;
  if result.robust
    || result.cluster.is_some()
    || problem.weights.is_some()
    || problem
      .sample
      .as_ref()
      .is_some_and(|sample| sample.weights.is_some() || sample.cluster_groups.is_some())
  {
    return Err(invalid(
      result.model,
      "Hosmer-Lemeshow calibration requires an unweighted model-based fit without clustering",
    ));
  }
  let observation_count = problem.observation_count();
  if result.outcome != problem.outcome
    || result.predictor_names != problem.predictor_names
    || result.include_intercept != problem.include_intercept
    || result.sample != problem.sample
    || result.observation_count != observation_count
    || result
      .coefficients
      .iter()
      .map(|coefficient| coefficient.name.clone())
      .collect::<Vec<_>>()
      != problem.parameter_names()
    || result.fitted_probabilities.len() != observation_count
    || result.fitted_weights.len() != observation_count
    || result
      .fitted_weights
      .iter()
      .any(|weight| !weight.is_finite() || !(0.0..=0.25).contains(weight))
  {
    return Err(invalid(
      result.model,
      "retained problem and fitted result do not describe the same outcome, design and estimation sample",
    ));
  }
  if problem
    .sample
    .as_ref()
    .is_some_and(|sample| sample.retained_indices.len() != observation_count)
  {
    return Err(invalid(
      result.model,
      "retained response, fitted probabilities and estimation sample do not align",
    ));
  }

  let mut ordered = problem
    .response
    .iter()
    .copied()
    .zip(result.fitted_probabilities.iter().copied())
    .zip(result.fitted_weights.iter().copied())
    .map(|((response, probability), fitted_weight)| {
      if !matches!(response, 0.0 | 1.0) {
        return Err(invalid(
          result.model,
          "retained response must contain only exact zero and one values",
        ));
      }
      if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return Err(invalid(
          result.model,
          "retained fitted probabilities must be finite values from zero to one",
        ));
      }
      // Recover the non-event tail when a fitted probability rounds to one;
      // the binary MLE retains p*(1-p) without that subtraction loss.
      let (event_probability, nonevent_probability) = if probability == 1.0 {
        if fitted_weight <= 0.0 || fitted_weight > f64::EPSILON {
          return Err(invalid(
            result.model,
            "a fitted probability rounded to one without a recoverable non-event tail",
          ));
        }
        let nonevent_probability = fitted_weight / probability;
        (1.0 - nonevent_probability, nonevent_probability)
      } else {
        (probability, 1.0 - probability)
      };
      Ok((
        probability,
        response,
        event_probability,
        nonevent_probability,
      ))
    })
    .collect::<Result<Vec<_>, _>>()?;
  if ordered.len() < MIN_BINARY_GOODNESS_OF_FIT_GROUPS {
    return Err(invalid(
      result.model,
      "Hosmer-Lemeshow test requires at least three retained observations",
    ));
  }
  ordered.sort_by(|left, right| left.0.total_cmp(&right.0));

  // Collapse exact probability ties before choosing quantile boundaries. The
  // reference manual keeps tied probabilities together, even when that makes
  // group sizes uneven or reduces the number of groups.
  let mut probability_patterns: Vec<(f64, usize)> = Vec::new();
  for (probability, _, _, _) in &ordered {
    if let Some((last_probability, count)) = probability_patterns.last_mut()
      && *last_probability == *probability
    {
      *count += 1;
    } else {
      probability_patterns.push((*probability, 1));
    }
  }

  let max_probability = probability_patterns
    .last()
    .expect("nonempty retained probabilities")
    .0;
  let mut boundaries = Vec::with_capacity(requested_group_count - 1);
  for quantile in 1..requested_group_count {
    // ceil(quantile * N / requested groups), calculated without multiplying N
    // by the quantile (which could overflow for a very large retained sample).
    let target = (observation_count / requested_group_count) * quantile
      + (observation_count % requested_group_count * quantile).div_ceil(requested_group_count);
    let mut cumulative = 0;
    for (probability, count) in &probability_patterns {
      cumulative += count;
      if cumulative >= target {
        if *probability < max_probability && boundaries.last() != Some(probability) {
          boundaries.push(*probability);
        }
        break;
      }
    }
  }

  #[derive(Default)]
  struct GroupAccumulator {
    observation_count: usize,
    observed_events: usize,
    expected_events: f64,
    expected_nonevents: f64,
    probability_upper_bound: f64,
  }
  let mut accumulators = (0..=boundaries.len())
    .map(|_| GroupAccumulator::default())
    .collect::<Vec<_>>();
  for (probability, response, event_probability, nonevent_probability) in ordered {
    // A probability equal to a cut remains in the lower group: intervals are
    // [p0, p1], (p1, p2], ... as in the reference manual.
    let group_index = boundaries.partition_point(|boundary| *boundary < probability);
    let group = &mut accumulators[group_index];
    group.observation_count += 1;
    group.observed_events += usize::from(response == 1.0);
    group.expected_events += event_probability;
    group.expected_nonevents += nonevent_probability;
    group.probability_upper_bound = probability;
  }

  let group_count = accumulators.len();
  if group_count < MIN_BINARY_GOODNESS_OF_FIT_GROUPS {
    return Err(invalid(
      result.model,
      "fitted-probability ties leave fewer than three nonempty Hosmer-Lemeshow groups",
    ));
  }
  let degrees_of_freedom = group_count - 2;
  let mut statistic = 0.0;
  let mut groups = Vec::with_capacity(group_count);
  for (index, group) in accumulators.into_iter().enumerate() {
    if group.observation_count == 0
      || !group.expected_events.is_finite()
      || !group.expected_nonevents.is_finite()
      || group.expected_events <= 0.0
      || group.expected_nonevents <= 0.0
    {
      return Err(invalid(
        result.model,
        "a Hosmer-Lemeshow group has an empty or zero expected outcome cell",
      ));
    }
    let observed_nonevents = group.observation_count - group.observed_events;
    let variance =
      group.expected_events * group.expected_nonevents / group.observation_count as f64;
    let residual = group.observed_events as f64 - group.expected_events;
    statistic += residual * residual / variance;
    groups.push(BinaryHosmerLemeshowGroup {
      group: index + 1,
      probability_upper_bound: group.probability_upper_bound,
      observation_count: group.observation_count,
      observed_events: group.observed_events,
      expected_events: group.expected_events,
      observed_nonevents,
      expected_nonevents: group.expected_nonevents,
    });
  }
  let p_value = chi_square_tail(statistic, degrees_of_freedom);
  if !statistic.is_finite() || !p_value.is_finite() || !(0.0..=1.0).contains(&p_value) {
    return Err(failed(
      result.model,
      "Hosmer-Lemeshow statistic or chi-square tail is non-finite",
    ));
  }
  Ok(BinaryHosmerLemeshowResult {
    requested_group_count,
    group_count,
    statistic,
    degrees_of_freedom,
    p_value,
    groups,
  })
}

/// Compatibility name for logit results before the shared binary core.
pub type BinaryLogitResult = BinaryMleResult;

/// Conditional-on-observed-design continuous average partial derivatives.
/// These are not discrete changes; continuous interaction terms use their
/// retained product-rule derivatives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogitMarginalEffects {
  #[serde(default)]
  pub robust: bool,
  #[serde(default)]
  pub cluster: Option<BinaryCluster>,
  pub observation_count: usize,
  pub effects: Vec<LogitEstimate>,
  /// True when effects differentiate original source variables through a
  /// row-varying design such as a continuous product term.
  #[serde(skip)]
  pub original_variable_derivatives: bool,
}

/// Row-specific predictor-design derivative for one original continuous input.
/// Each row contains derivatives with respect to the model's predictor columns,
/// excluding the optional intercept.
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryMarginalEffectDesign {
  pub predictor_name: String,
  pub row_derivatives: Vec<Vec<f64>>,
}

/// Average fitted-probability change when one binary predictor is set from
/// zero to one for every row in the retained estimation design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryDiscreteChange {
  pub model: BinaryModel,
  pub predictor: String,
  pub from_value: u8,
  pub to_value: u8,
  pub effect: LogitEstimate,
  pub robust: bool,
  pub cluster: Option<BinaryCluster>,
  pub observation_count: usize,
}

/// Fit-sample counterfactual rows for one original 0/1 source variable.
/// Rows include the optional intercept and follow the retained coefficient
/// order; interaction columns must already reflect each counterfactual value.
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryDiscreteChangeDesign {
  pub predictor_name: String,
  pub source_values: Vec<f64>,
  pub from_design_rows: Vec<Vec<f64>>,
  pub to_design_rows: Vec<Vec<f64>>,
}

/// One factor level's average fitted-probability difference from the baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryFactorContrast {
  pub level: String,
  pub effect: LogitEstimate,
}

/// Retained-design average probability contrasts for one categorical term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryFactorContrasts {
  pub model: BinaryModel,
  pub factor_variable: String,
  pub baseline_level: String,
  pub contrasts: Vec<BinaryFactorContrast>,
  pub robust: bool,
  pub cluster: Option<BinaryCluster>,
  pub observation_count: usize,
}

/// Treatment-coded retained factor layout passed to the binary contrast method.
/// `predictor_columns` is ordered like `levels`; an intercept-model baseline
/// uses `None`, while every included level maps to a design-matrix column.
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryFactorContrastDesign {
  pub variable: String,
  pub baseline_level: String,
  pub levels: Vec<String>,
  pub predictor_columns: Vec<Option<usize>>,
}

fn invalid(model: BinaryModel, message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("{}: {message}", model.label()))
}

fn failed(model: BinaryModel, message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("{}: {message}", model.label()))
}

pub(crate) fn inference(
  model: BinaryModel,
  name: String,
  value: f64,
  standard_error: f64,
) -> Result<LogitEstimate, StatsError> {
  let statistic = value / standard_error;
  // Chi-square(1) survival is the two-sided standard-normal tail. Direct
  // survival evaluation preserves very small representable probabilities.
  let p_value = chi_square_tail(statistic * statistic, 1);
  let confidence_lower = value - NORMAL_95 * standard_error;
  let confidence_upper = value + NORMAL_95 * standard_error;
  if standard_error <= 0.0
    || [
      value,
      standard_error,
      statistic,
      p_value,
      confidence_lower,
      confidence_upper,
    ]
    .iter()
    .any(|v| !v.is_finite())
  {
    return Err(failed(
      model,
      "normal inference is non-finite or has nonpositive variance",
    ));
  }
  Ok(LogitEstimate {
    name,
    value,
    standard_error,
    statistic,
    p_value,
    confidence_lower,
    confidence_upper,
  })
}

struct Evaluation {
  /// Fitted event probability per observation.
  probabilities: Vec<f64>,
  /// Stable p*(1-p) result payload; a probit step may use another diagonal.
  response_variances: Vec<f64>,
  /// Observed negative second derivatives with respect to the linear index.
  weights: Vec<f64>,
  /// Score residuals X'(these): logit y-p; probit (y-p)*phi/(p(1-p)).
  residuals: Vec<f64>,
  log_likelihood: f64,
}

fn evaluate(
  x: &[Vec<f64>],
  y: &[f64],
  beta: &[f64],
  model: BinaryModel,
) -> Result<Evaluation, StatsError> {
  let mut probabilities = Vec::with_capacity(y.len());
  let mut response_variances = Vec::with_capacity(y.len());
  let mut residuals = Vec::with_capacity(y.len());
  let mut weights = Vec::with_capacity(y.len());
  let mut log_likelihood = 0.0;
  for (row, &outcome) in x.iter().zip(y) {
    let eta: f64 = row.iter().zip(beta).map(|(a, b)| a * b).sum();
    if !eta.is_finite() {
      return Err(failed(model, "linear index is non-finite"));
    }
    match model {
      BinaryModel::Logit => {
        let tail = (-eta.abs()).exp();
        let denominator = 1.0 + tail;
        let (p, q) = if eta >= 0.0 {
          (1.0 / denominator, tail / denominator)
        } else {
          (tail / denominator, 1.0 / denominator)
        };
        probabilities.push(p);
        let complement = 1.0 - outcome;
        // Preserve a vanishing complement even when p rounds to one.
        residuals.push(outcome * q - complement * p);
        log_likelihood -= outcome * (-eta).max(0.0) + complement * eta.max(0.0) + tail.ln_1p();
        let variance = tail / denominator.powi(2);
        response_variances.push(variance);
        weights.push(variance);
      }
      BinaryModel::Probit => {
        let small = normal_cdf(-eta.abs());
        let large = 1.0 - small;
        let (p, q) = if eta < 0.0 {
          (small, large)
        } else {
          (large, small)
        };
        probabilities.push(p);
        response_variances.push(p * q);
        // Evaluate both terms of y log Phi(eta) + (1-y) log Phi(-eta).
        // Weighting the two *positive* curvatures avoids cancellation in
        // almost pure cells. Skip zero mass before any log-tail arithmetic.
        let density = normal_pdf(eta);
        let (mut score, mut curvature) = (0.0, 0.0);
        for (mass, sign, probability, complement) in
          [(outcome, 1.0, p, q), (1.0 - outcome, -1.0, q, p)]
        {
          if mass == 0.0 {
            continue;
          }
          let z = sign * eta;
          let (log_p, mills, spacing) = if z < -8.0 {
            let spacing = upper_mills_spacing(-z);
            let mills = spacing - z;
            // Phi(z) = phi(z) / mills, even after Phi(z) underflows.
            (crate::distributions::log_normal_upper(-z), mills, spacing)
          } else {
            let log_p = if z > 0.0 {
              (-complement).ln_1p()
            } else {
              probability.ln()
            };
            let mills = density / probability;
            (log_p, mills, mills + z)
          };
          log_likelihood += mass * log_p;
          score += sign * mass * mills;
          curvature += mass * mills * spacing;
        }
        residuals.push(score);
        weights.push(curvature);
      }
    }
  }
  if !log_likelihood.is_finite() {
    return Err(failed(model, "log likelihood is non-finite"));
  }
  if weights
    .iter()
    .any(|&value| !value.is_finite() || value < 0.0)
  {
    return Err(failed(model, "observed curvature is invalid"));
  }
  Ok(Evaluation {
    probabilities,
    response_variances,
    residuals,
    weights,
    log_likelihood,
  })
}

#[test]
fn probit_uses_both_tail_scores_past_probability_roundoff_and_underflow() {
  // R dnorm(10), pnorm(-40, log.p=TRUE), and
  // exp(dnorm(40, log=TRUE)-pnorm(-40,log.p=TRUE)) give the reference.
  // The final subtraction of 40 in R loses precision in the curvature.
  for sign in [1.0, -1.0] {
    let evaluate_at = |z, y| {
      evaluate(
        &[vec![1.]],
        &[if sign > 0. { y } else { 1. - y }],
        &[sign * z],
        BinaryModel::Probit,
      )
      .unwrap()
    };
    let pure = evaluate_at(10., 1.);
    assert!((sign * pure.residuals[0] / 7.69459862670642e-23 - 1.).abs() < 1e-14);
    let mixed = evaluate_at(40., 0.75);
    assert!((mixed.log_likelihood / 0.25 + 804.6084420137538).abs() < 2e-12);
    assert!((sign * mixed.residuals[0] / 0.25 + 40.02496884720634).abs() < 5e-12);
    assert!((mixed.weights[0] / 0.25 - 0.9993773315843453).abs() < 2e-10);
  }
}

/// Conditional probit score with respect to each observation's index.
/// Preserve the same tail conventions as observed-information binary ML.
pub(crate) fn probit_index_scores(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
) -> Result<Vec<f64>, StatsError> {
  let beta = result
    .coefficients
    .iter()
    .map(|b| b.value)
    .collect::<Vec<_>>();
  Ok(
    evaluate(
      &full_design(problem),
      &problem.response,
      &beta,
      BinaryModel::Probit,
    )?
    .residuals,
  )
}

fn full_design(problem: &EstimationProblem) -> Vec<Vec<f64>> {
  problem
    .design_matrix
    .iter()
    .map(|row| {
      std::iter::repeat_n(1.0, usize::from(problem.include_intercept))
        .chain(row.iter().copied())
        .collect()
    })
    .collect()
}

fn maximum_absolute(values: &[f64]) -> f64 {
  values.iter().map(|v| v.abs()).fold(0.0, f64::max)
}

/// Fit an unweighted independent-Bernoulli logit MLE using the default
/// iteration bound.
pub fn fit_binary_logit(problem: &EstimationProblem) -> Result<BinaryMleResult, StatsError> {
  fit_binary_logit_with_options(problem, &LogitOptions::default())
}

/// Fit an unweighted independent-Bernoulli probit MLE using the default
/// iteration bound. Covariance is inverse observed information evaluated at
/// the converged coefficients.
pub fn fit_binary_probit(problem: &EstimationProblem) -> Result<BinaryMleResult, StatsError> {
  fit_binary_probit_with_options(problem, &ProbitOptions::default())
}

/// Fit an unweighted independent-Bernoulli logit MLE with an explicit
/// iteration bound.
pub fn fit_binary_logit_with_options(
  problem: &EstimationProblem,
  options: &LogitOptions,
) -> Result<BinaryMleResult, StatsError> {
  fit_binary_mle(
    problem,
    BinaryModel::Logit,
    options.max_iterations,
    BinaryCovariance::ModelBased,
  )
}

pub fn fit_binary_probit_with_options(
  problem: &EstimationProblem,
  options: &ProbitOptions,
) -> Result<BinaryMleResult, StatsError> {
  fit_binary_mle(
    problem,
    BinaryModel::Probit,
    options.max_iterations,
    BinaryCovariance::ModelBased,
  )
}

/// Fit either binary family with unclustered score-sandwich covariance,
/// corrected by N/(N-1). Fitting and convergence are unchanged from the
/// model-based MLE. Ordinary LR p-values are unavailable under this inference.
pub fn fit_binary_robust(
  problem: &EstimationProblem,
  model: BinaryModel,
) -> Result<BinaryMleResult, StatsError> {
  fit_binary_mle(
    problem,
    model,
    LogitOptions::default().max_iterations,
    BinaryCovariance::Robust,
  )
}

/// Fit with one-way clustered individual scores and G/(G-1) correction.
/// The sample must contain a group identifier for every retained row and at
/// least two groups. Coefficient/conditional-X AME inference is asymptotic
/// normal, assuming independent clusters; ordinary LR inference is suppressed.
pub fn fit_binary_clustered(
  problem: &EstimationProblem,
  model: BinaryModel,
  cluster_variable: &str,
) -> Result<BinaryMleResult, StatsError> {
  fit_binary_mle(
    problem,
    model,
    LogitOptions::default().max_iterations,
    BinaryCovariance::Cluster(cluster_variable),
  )
}

fn add_score_outer(matrix: &mut [Vec<f64>], score: &[f64]) {
  for (i, row) in matrix.iter_mut().enumerate() {
    for (j, entry) in row.iter_mut().enumerate() {
      *entry += score[i] * score[j];
    }
  }
}

pub(crate) fn omnibus_wald(
  values: &[f64],
  covariance: &[Vec<f64>],
  include_intercept: bool,
  cluster_group_count: Option<usize>,
) -> BinaryOmnibusWald {
  let start = usize::from(include_intercept);
  let q = values.len() - start;
  let unavailable = |reason: &str| BinaryOmnibusWald {
    statistic: None,
    degrees_of_freedom: q,
    p_value: None,
    unavailable_reason: Some(reason.to_owned()),
  };
  if q == 0 {
    return unavailable("no_non_intercept_coefficients");
  }
  // Cluster score sums add to zero at the fitted estimating equations,
  // bounding meat rank by G-1.
  // Roundoff must not manufacture an invertible q>=G restriction covariance.
  if cluster_group_count.is_some_and(|groups| q >= groups) {
    return unavailable("insufficient_cluster_rank");
  }
  let slopes = &values[start..];
  let errors: Vec<f64> = (start..values.len())
    .map(|i| covariance[i][i].sqrt())
    .collect();
  if errors.iter().any(|s| !s.is_finite() || *s <= 0.0) {
    return unavailable("singular_slope_covariance");
  }
  // Inverting the slope correlation matrix avoids a rank decision that depends
  // on the measurement units of any predictor (not just their common scale).
  let correlation: Vec<Vec<f64>> = (0..q)
    .map(|i| {
      (0..q)
        .map(|j| covariance[start + i][start + j] / errors[i] / errors[j])
        .collect()
    })
    .collect();
  let Ok(inverse) = invert(&correlation) else {
    return unavailable("singular_slope_covariance");
  };
  let statistic: f64 = slopes
    .iter()
    .enumerate()
    .map(|(i, a)| {
      slopes
        .iter()
        .enumerate()
        .map(|(j, b)| (a / errors[i]) * inverse[i][j] * (b / errors[j]))
        .sum::<f64>()
    })
    .sum();
  let p_value = chi_square_tail(statistic, q);
  if !statistic.is_finite() || statistic < 0.0 || !p_value.is_finite() {
    return unavailable("nonfinite_wald_inference");
  }
  BinaryOmnibusWald {
    statistic: Some(statistic),
    degrees_of_freedom: q,
    p_value: Some(p_value),
    unavailable_reason: None,
  }
}

#[test]
fn omnibus_wald_does_not_invert_a_rank_deficient_slope_covariance() {
  let wald = omnibus_wald(&[1.0, 2.0], &[vec![1.0, 2.0], vec![2.0, 4.0]], false, None);
  assert_eq!(wald.degrees_of_freedom, 2);
  assert!(wald.statistic.is_none() && wald.p_value.is_none());
  assert_eq!(
    wald.unavailable_reason.as_deref(),
    Some("singular_slope_covariance")
  );
}

// For a logit Newton direction d, D = max |x_i d| bounds the derivative
// of each log information weight along d. Curvature at distance t is at
// most exp(t D) times initial curvature. Integrating this bound gives the
// conservative improving fraction log(1+D)/D. Only try it after the usual
// line search fails, and require the same finite Armijo check.
fn logit_damped_fraction(x: &[Vec<f64>], step: &[f64]) -> Option<f64> {
  let mut largest = 0_f64;
  for row in x {
    let delta = row.iter().zip(step).map(|(v, d)| v * d).sum::<f64>().abs();
    if !delta.is_finite() {
      return None;
    }
    largest = largest.max(delta);
  }
  (largest > 0.).then(|| largest.ln_1p() / largest)
}

#[derive(Clone, Copy, PartialEq)]
enum Response {
  Binary,
  Fractional,
}

// Common numerical solution. Only the ML wrapper computes binary event
// counts, LR inference and McFadden's statistic.
struct MeanSolution {
  coefficients: Vec<LogitEstimate>,
  covariance: Vec<Vec<f64>>,
  cluster: Option<BinaryCluster>,
  omnibus_wald: Option<BinaryOmnibusWald>,
  log_likelihood: f64,
  null_log_likelihood: f64,
  iterations: usize,
  max_abs_scaled_score: f64,
  max_abs_scaled_newton_step: f64,
  fitted_probabilities: Vec<f64>,
  fitted_weights: Vec<f64>,
}

fn fit_binary_mle(
  problem: &EstimationProblem,
  model: BinaryModel,
  max_iterations: usize,
  covariance_type: BinaryCovariance<'_>,
) -> Result<BinaryMleResult, StatsError> {
  let fit = fit_mean(
    problem,
    model,
    max_iterations,
    covariance_type,
    Response::Binary,
  )?;
  let robust = !matches!(covariance_type, BinaryCovariance::ModelBased);
  let likelihood_ratio = (2.0 * (fit.log_likelihood - fit.null_log_likelihood)).max(0.0);
  let df = problem.predictor_names.len();
  let likelihood_ratio_p_value = (df > 0 && !robust).then(|| chi_square_tail(likelihood_ratio, df));
  if likelihood_ratio_p_value.is_some_and(|p| !p.is_finite()) {
    return Err(failed(
      model,
      "likelihood-ratio chi-square inference is unavailable",
    ));
  }
  Ok(BinaryMleResult {
    model,
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    include_intercept: problem.include_intercept,
    observation_count: problem.observation_count(),
    event_count: problem.response.iter().filter(|&&v| v == 1.0).count(),
    coefficients: fit.coefficients,
    covariance: fit.covariance,
    robust,
    cluster: fit.cluster,
    omnibus_wald: fit.omnibus_wald,
    log_likelihood: fit.log_likelihood,
    null_log_likelihood: fit.null_log_likelihood,
    likelihood_ratio,
    likelihood_ratio_df: df,
    likelihood_ratio_p_value,
    mcfadden_r_squared: -likelihood_ratio / (2.0 * fit.null_log_likelihood),
    iterations: fit.iterations,
    max_abs_scaled_score: fit.max_abs_scaled_score,
    max_abs_scaled_newton_step: fit.max_abs_scaled_newton_step,
    fitted_probabilities: fit.fitted_probabilities,
    fitted_weights: fit.fitted_weights,
    sample: problem.sample.clone(),
  })
}

/// Equal-row Bernoulli quasi-maximum likelihood for shares, including 0 and 1.
/// Inference always uses an observed-bread sandwich. Endpoint counts refer to
/// retained rows and do not imply Bernoulli trial denominators.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FractionalResult {
  pub model: BinaryModel,
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub zero_count: usize,
  pub one_count: usize,
  pub response_mean: f64,
  pub coefficients: Vec<LogitEstimate>,
  pub covariance: Vec<Vec<f64>>,
  pub cluster: Option<BinaryCluster>,
  pub omnibus_wald: BinaryOmnibusWald,
  pub quasi_log_likelihood: f64,
  pub null_quasi_log_likelihood: f64,
  pub mean_squared_error: f64,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
  pub fitted_means: Vec<f64>,
  pub sample: Option<EstimationSample>,
}

pub fn fit_fractional(
  problem: &EstimationProblem,
  model: BinaryModel,
  cluster_variable: Option<&str>,
) -> Result<FractionalResult, StatsError> {
  let covariance = cluster_variable.map_or(BinaryCovariance::Robust, BinaryCovariance::Cluster);
  let fit = fit_mean(
    problem,
    model,
    LogitOptions::default().max_iterations,
    covariance,
    Response::Fractional,
  )?;
  let n = problem.observation_count();
  let mean_squared_error = problem
    .response
    .iter()
    .zip(&fit.fitted_probabilities)
    .map(|(y, p)| (y - p).powi(2))
    .sum::<f64>()
    / n as f64;
  Ok(FractionalResult {
    model,
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    include_intercept: problem.include_intercept,
    observation_count: n,
    zero_count: problem.response.iter().filter(|&&v| v == 0.0).count(),
    one_count: problem.response.iter().filter(|&&v| v == 1.0).count(),
    response_mean: response_sum(&problem.response) / n as f64,
    coefficients: fit.coefficients,
    covariance: fit.covariance,
    cluster: fit.cluster,
    omnibus_wald: fit
      .omnibus_wald
      .expect("fractional inference always uses a sandwich"),
    quasi_log_likelihood: fit.log_likelihood,
    null_quasi_log_likelihood: fit.null_log_likelihood,
    mean_squared_error,
    iterations: fit.iterations,
    max_abs_scaled_score: fit.max_abs_scaled_score,
    max_abs_scaled_newton_step: fit.max_abs_scaled_newton_step,
    fitted_means: fit.fitted_probabilities,
    sample: problem.sample.clone(),
  })
}

fn response_sum(y: &[f64]) -> f64 {
  let (mut sum, mut correction) = (0.0, 0.0);
  for &value in y {
    add_compensated(&mut sum, &mut correction, value);
  }
  sum
}

/// Scaled Newton/QR with deterministic backtracking for both binary families.
/// A small likelihood change or score alone does not establish convergence
/// under separation: the *full* Newton step must also be small. Singular
/// information or exhaustion fails without publishing coefficients. This is
/// not an analytic separation classifier. Both use observed information.
fn fit_mean(
  problem: &EstimationProblem,
  model: BinaryModel,
  max_iterations: usize,
  covariance_type: BinaryCovariance<'_>,
  response: Response,
) -> Result<MeanSolution, StatsError> {
  problem.validate()?;
  if max_iterations == 0 {
    return Err(invalid(model, "max_iterations must be positive"));
  }
  if problem.weights.is_some() || problem.sample.as_ref().is_some_and(|s| s.weights.is_some()) {
    return Err(invalid(model, "weights are not implemented"));
  }
  let groups = problem
    .sample
    .as_ref()
    .and_then(|sample| sample.cluster_groups.as_ref());
  let cluster = match covariance_type {
    BinaryCovariance::Cluster(variable) => {
      if variable.trim().is_empty() {
        return Err(invalid(model, "cluster variable must be named"));
      }
      let groups = groups.ok_or_else(|| invalid(model, "cluster groups are required"))?;
      if groups.len() != problem.observation_count() {
        return Err(invalid(
          model,
          "cluster groups must align with the estimation sample",
        ));
      }
      let group_count = groups.iter().collect::<BTreeSet<_>>().len();
      if group_count < 2 {
        return Err(invalid(
          model,
          "cluster covariance requires at least two retained groups",
        ));
      }
      Some(BinaryCluster {
        variable: variable.to_owned(),
        group_count,
      })
    }
    _ => {
      if groups.is_some() {
        return Err(invalid(model, "cluster groups require a clustered fit"));
      }
      None
    }
  };
  let robust = !matches!(covariance_type, BinaryCovariance::ModelBased);
  if response == Response::Fractional {
    if problem.response.iter().any(|v| !(0.0..=1.0).contains(v)) {
      return Err(invalid(
        model,
        "fractional response must be in [0, 1] on the estimation sample",
      ));
    }
    if problem.response.windows(2).all(|v| v[0] == v[1]) {
      return Err(invalid(
        model,
        "fractional response must vary on the estimation sample",
      ));
    }
  } else if problem.response.iter().any(|v| *v != 0.0 && *v != 1.0) {
    return Err(invalid(
      model,
      "outcome must be exactly 0 or 1 on the estimation sample",
    ));
  }
  let n = problem.observation_count();
  let k = problem.parameter_count();
  if n <= k {
    return Err(StatsError::InsufficientObservations(format!(
      "{} requires more observations than parameters",
      model.label()
    )));
  }
  let total = response_sum(&problem.response);
  if response == Response::Binary && (total == 0.0 || total == n as f64) {
    return Err(invalid(
      model,
      "this bounded workflow requires both outcome classes",
    ));
  }
  let names = problem.parameter_names();
  if names.iter().collect::<BTreeSet<_>>().len() != k {
    return Err(invalid(
      model,
      "parameter names must be distinct, including the intercept",
    ));
  }
  let mut x = full_design(problem);
  let scales: Vec<f64> = (0..k)
    .map(|j| x.iter().fold(0.0_f64, |norm, row| norm.hypot(row[j])))
    .collect();
  if scales.iter().any(|s| !s.is_finite() || *s <= 0.0) {
    return Err(invalid(
      model,
      "predictor norms must be finite and positive",
    ));
  }
  for row in &mut x {
    for (entry, scale) in row.iter_mut().zip(&scales) {
      *entry /= scale;
    }
  }
  let zero_response = vec![0.0; n];
  // Reject a deficient original design separately from vanishing information.
  qr_decompose_with_response(&x, &zero_response)?;
  let mut beta = vec![0.0; k];
  let proportion = total / n as f64;
  if !(proportion > 0.0 && proportion < 1.0) {
    return Err(invalid(
      model,
      "response mean must be representably inside (0, 1)",
    ));
  }
  let null_log_likelihood = if problem.include_intercept {
    // The start inverts the family link at the response mean, in
    // unit-column-norm coordinates; everything else starts at zero.
    beta[0] = match model {
      BinaryModel::Logit => (proportion / (1.0 - proportion)).ln() * scales[0],
      BinaryModel::Probit => normal_quantile(proportion) * scales[0],
    };
    total * proportion.ln() + (n as f64 - total) * (-proportion).ln_1p()
  } else {
    -(n as f64) * std::f64::consts::LN_2
  };
  for iteration in 1..=max_iterations {
    let current = evaluate(&x, &problem.response, &beta, model)?;
    let weighted: Vec<Vec<f64>> = x
      .iter()
      .zip(&current.weights)
      .map(|(row, w)| row.iter().map(|entry| entry * w.sqrt()).collect())
      .collect();
    let qr = qr_decompose_with_response(&weighted, &zero_response).map_err(|_| {
      failed(
        model,
        "information is singular or numerically unidentified (possible separation)",
      )
    })?;
    let score: Vec<f64> = (0..k)
      .map(|j| {
        // Sparse cells can amplify summation error through the inverse
        // information, obscuring a genuinely small full Newton step.
        let (mut score, mut correction) = (0., 0.);
        for (row, residual) in x.iter().zip(&current.residuals) {
          add_compensated(&mut score, &mut correction, row[j] * residual);
        }
        score
      })
      .collect();
    // R'R step = score, without forming the normal matrix or dividing a
    // working response by tiny/zero Bernoulli standard deviations.
    let mut intermediate = vec![0.0; k];
    for i in 0..k {
      let preceding: f64 = (0..i).map(|j| qr.r[j][i] * intermediate[j]).sum();
      intermediate[i] = (score[i] - preceding) / qr.r[i][i];
    }
    let step = solve_upper_triangular(&qr.r, &intermediate)?;
    if step.iter().chain(&score).any(|v| !v.is_finite()) {
      return Err(failed(model, "Newton step or score is non-finite"));
    }
    let step_norm = maximum_absolute(&step);
    let score_norm = maximum_absolute(&score);
    // Absolute in unit-column-norm coordinates: another large coefficient
    // must not relax the bound on a still-diverging separation direction.
    if step_norm <= TOLERANCE && score_norm <= TOLERANCE {
      let scaled_covariance = xtx_inverse_from_r(&qr.r)?;
      let scaled_covariance = if robust {
        // Sum outer products of bread * individual score. Work in the same
        // unit-column-norm coordinates as the Newton core, then transform
        // back once below; forming an unscaled meat can overflow needlessly.
        let mut sandwich = vec![vec![0.0; k]; k];
        let mut grouped = BTreeMap::<&str, Vec<f64>>::new();
        for (index, (row, residual)) in x.iter().zip(&current.residuals).enumerate() {
          let influence: Vec<f64> = scaled_covariance
            .iter()
            .map(|bread_row| bread_row.iter().zip(row).map(|(a, b)| a * b).sum::<f64>() * residual)
            .collect();
          if cluster.is_some() {
            let group = grouped
              .entry(groups.unwrap()[index].as_str())
              .or_insert_with(|| vec![0.0; k]);
            for (entry, value) in group.iter_mut().zip(&influence) {
              *entry += value;
            }
          } else {
            add_score_outer(&mut sandwich, &influence);
          }
        }
        // Aggregate within cluster before the outer product: individual
        // outer products would discard the within-cluster cross terms.
        for score in grouped.values() {
          add_score_outer(&mut sandwich, score);
        }
        let units = cluster.as_ref().map_or(n, |cluster| cluster.group_count);
        let correction = units as f64 / (units - 1) as f64;
        for row in &mut sandwich {
          for entry in row {
            *entry *= correction;
          }
        }
        sandwich
      } else {
        scaled_covariance
      };
      let covariance: Vec<Vec<f64>> = scaled_covariance
        .iter()
        .enumerate()
        .map(|(i, row)| {
          row
            .iter()
            .enumerate()
            .map(|(j, v)| v / scales[i] / scales[j])
            .collect()
        })
        .collect();
      if covariance.iter().flatten().any(|v| !v.is_finite()) {
        return Err(failed(
          model,
          "covariance cannot be represented in original predictor units",
        ));
      }
      let coefficients: Vec<LogitEstimate> = (0..k)
        .map(|j| {
          inference(
            model,
            names[j].clone(),
            beta[j] / scales[j],
            covariance[j][j].sqrt(),
          )
        })
        .collect::<Result<Vec<_>, _>>()?;
      let likelihood_ratio = 2.0 * (current.log_likelihood - null_log_likelihood);
      if likelihood_ratio < -1e-10 * (1.0 + null_log_likelihood.abs()) {
        return Err(failed(
          model,
          "fitted likelihood is below the nested null model",
        ));
      }
      let omnibus_wald = robust.then(|| {
        omnibus_wald(
          &coefficients.iter().map(|c| c.value).collect::<Vec<_>>(),
          &covariance,
          problem.include_intercept,
          cluster.as_ref().map(|c| c.group_count),
        )
      });
      return Ok(MeanSolution {
        coefficients,
        covariance,
        cluster,
        omnibus_wald,
        log_likelihood: current.log_likelihood,
        null_log_likelihood,
        iterations: iteration,
        max_abs_scaled_score: score_norm,
        max_abs_scaled_newton_step: step_norm,
        fitted_probabilities: current.probabilities,
        fitted_weights: current.response_variances,
      });
    }
    let directional: f64 = step.iter().zip(&score).map(|(a, b)| a * b).sum();
    let trial = |fraction: f64| {
      let candidate: Vec<f64> = beta
        .iter()
        .zip(&step)
        .map(|(b, d)| b + fraction * d)
        .collect();
      if let Ok(evaluation) = evaluate(&x, &problem.response, &candidate, model) {
        // Allow likelihood accumulation roundoff, not a convergence shortcut.
        let slack = 1e-12 * (1.0 + current.log_likelihood.abs());
        if evaluation.log_likelihood
          >= current.log_likelihood + 1e-4 * fraction * directional - slack
        {
          return Some(candidate);
        }
      }
      None
    };
    let mut fraction = 1.0;
    let mut accepted = None;
    for _ in 0..50 {
      accepted = trial(fraction);
      if accepted.is_some() {
        break;
      }
      fraction *= 0.5;
    }
    if accepted.is_none() && model == BinaryModel::Logit {
      accepted = logit_damped_fraction(&x, &step)
        .filter(|&h| h < 2.0 * fraction)
        .and_then(trial);
    }
    beta = accepted
      .ok_or_else(|| failed(model, "backtracking could not find a finite improving step"))?;
  }
  Err(failed(
    model,
    &format!(
      "did not converge within {} information evaluations; possible separation or ill-conditioning",
      max_iterations
    ),
  ))
}

/// Average effects for every numeric predictor column over the *retained
/// training X*. Use [`binary_average_marginal_effects_for_columns`] to select a
/// subset of columns in an expanded design. Caller must provide the exact
/// problem used for this fit. Uncertainty is the normal delta method
/// conditional on observed X, through the fitted family's own covariance
/// convention, including intercept/slopes' covariance. It does not estimate the
/// sampling variation of X's distribution.
pub fn binary_average_marginal_effects(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
) -> Result<LogitMarginalEffects, StatsError> {
  let predictor_columns = (0..problem.predictor_names.len()).collect::<Vec<_>>();
  binary_average_marginal_effects_for_columns(problem, result, &predictor_columns)
}

/// Average continuous predictor-column effects over the retained training X,
/// computing only the requested columns. Column indices refer to
/// `problem.predictor_names`; gradients and uncertainty still use the full
/// fitted coefficient vector and covariance. The caller must provide the exact
/// problem used for the fit.
pub fn binary_average_marginal_effects_for_columns(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  predictor_columns: &[usize],
) -> Result<LogitMarginalEffects, StatsError> {
  let n = problem.observation_count();
  let predictor_count = problem.predictor_names.len();
  let mut designs = Vec::with_capacity(predictor_columns.len());
  let mut selected_columns = BTreeSet::new();
  if predictor_columns
    .iter()
    .any(|column| *column >= predictor_count || !selected_columns.insert(*column))
  {
    return Err(invalid(
      result.model,
      "marginal effect columns must be unique retained predictors",
    ));
  }
  for &column in predictor_columns {
    let mut row_derivatives = vec![vec![0.0; predictor_count]; n];
    for row in &mut row_derivatives {
      row[column] = 1.0;
    }
    designs.push(BinaryMarginalEffectDesign {
      predictor_name: problem.predictor_names[column].clone(),
      row_derivatives,
    });
  }
  let mut effects = binary_average_marginal_effects_for_derivatives(problem, result, &designs)?;
  effects.original_variable_derivatives = false;
  Ok(effects)
}

/// Average original-variable derivatives through a retained nonlinear link.
/// `row_derivatives` allows the caller to describe product-rule terms while
/// this routine applies the full coefficient covariance delta method.
pub fn binary_average_marginal_effects_for_derivatives(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  derivative_designs: &[BinaryMarginalEffectDesign],
) -> Result<LogitMarginalEffects, StatsError> {
  problem.validate()?;
  let model = result.model;
  let n = problem.observation_count();
  let k = problem.parameter_count();
  if result.outcome != problem.outcome
    || result.predictor_names != problem.predictor_names
    || result.include_intercept != problem.include_intercept
    || result.sample != problem.sample
    || result.observation_count != n
    || result
      .coefficients
      .iter()
      .map(|c| c.name.clone())
      .collect::<Vec<_>>()
      != problem.parameter_names()
    || result.fitted_probabilities.len() != n
    || result.fitted_weights.len() != n
    || result.covariance.len() != k
    || result.covariance.iter().any(|row| row.len() != k)
  {
    return Err(invalid(
      model,
      "marginal effects require the exact retained fit/design/sample",
    ));
  }
  if result
    .fitted_probabilities
    .iter()
    .any(|p| !p.is_finite() || !(0.0..=1.0).contains(p))
    || result
      .fitted_weights
      .iter()
      .any(|w| !w.is_finite() || !(0.0..=0.25).contains(w))
    || result.covariance.iter().flatten().any(|v| !v.is_finite())
    || result.coefficients.iter().any(|c| !c.value.is_finite())
  {
    return Err(failed(
      model,
      "marginal effects require finite fit quantities",
    ));
  }
  let predictor_count = problem.predictor_names.len();
  let mut names = BTreeSet::new();
  for design in derivative_designs {
    if design.predictor_name.is_empty()
      || !names.insert(design.predictor_name.as_str())
      || design.row_derivatives.len() != n
      || design
        .row_derivatives
        .iter()
        .any(|row| row.len() != predictor_count || row.iter().any(|value| !value.is_finite()))
    {
      return Err(invalid(
        model,
        "marginal-effect derivative designs must have unique names and finite retained-row dimensions",
      ));
    }
  }
  let x = full_design(problem);
  let (link_derivatives, link_second_derivatives) = match model {
    BinaryModel::Logit => {
      // Stored from the converged fit: stable p*(1-p) stays the link
      // derivative even when a probability rounds to exactly one.
      (
        result.fitted_weights.clone(),
        result
          .fitted_weights
          .iter()
          .zip(&result.fitted_probabilities)
          .map(|(weight, probability)| weight * (1.0 - 2.0 * probability))
          .collect(),
      )
    }
    BinaryModel::Probit => {
      // Density pieces recomputed from the reported coefficients and the
      // retained design, so saturation in the stored probabilities cannot
      // echo into the delta method.
      let etas: Vec<f64> = x
        .iter()
        .map(|row| {
          row
            .iter()
            .zip(&result.coefficients)
            .map(|(a, c)| a * c.value)
            .sum()
        })
        .collect();
      if etas.iter().any(|z| !z.is_finite()) {
        return Err(failed(
          model,
          "marginal effects require finite fit quantities",
        ));
      }
      let derivatives = etas.iter().map(|z| normal_pdf(*z)).collect::<Vec<_>>();
      let second_derivatives: Vec<f64> = etas
        .iter()
        .zip(&derivatives)
        .map(|(z, derivative)| -(z * derivative))
        .collect();
      (derivatives, second_derivatives)
    }
  };
  let mut effects = Vec::new();
  let intercept = usize::from(problem.include_intercept);
  for design in derivative_designs {
    let mut estimate = 0.0;
    let mut gradient = vec![0.0; k];
    for observation in 0..n {
      let derivative = &design.row_derivatives[observation];
      let eta_derivative = derivative
        .iter()
        .enumerate()
        .map(|(column, value)| value * result.coefficients[column + intercept].value)
        .sum::<f64>();
      estimate += link_derivatives[observation] * eta_derivative;
      for parameter in 0..k {
        let row_derivative = if parameter < intercept {
          0.0
        } else {
          derivative[parameter - intercept]
        };
        gradient[parameter] +=
          link_second_derivatives[observation] * eta_derivative * x[observation][parameter]
            + link_derivatives[observation] * row_derivative;
      }
    }
    estimate /= n as f64;
    for value in &mut gradient {
      *value /= n as f64;
    }
    let variance: f64 = (0..k)
      .map(|i| {
        (0..k)
          .map(|j| gradient[i] * result.covariance[i][j] * gradient[j])
          .sum::<f64>()
      })
      .sum();
    effects.push(inference(
      model,
      design.predictor_name.clone(),
      estimate,
      variance.sqrt(),
    )?);
  }
  Ok(LogitMarginalEffects {
    robust: result.robust,
    cluster: result.cluster.clone(),
    observation_count: n,
    effects,
    original_variable_derivatives: true,
  })
}

fn binary_link_and_derivative(model: BinaryModel, eta: f64) -> (f64, f64) {
  match model {
    BinaryModel::Logit => {
      let tail = (-eta.abs()).exp();
      let denominator = 1.0 + tail;
      let probability = if eta >= 0.0 {
        1.0 / denominator
      } else {
        tail / denominator
      };
      (probability, tail / denominator.powi(2))
    }
    BinaryModel::Probit => (normal_cdf(eta), normal_pdf(eta)),
  }
}

/// Estimate the average discrete probability change for one numeric 0/1
/// predictor over the retained fit design. Other predictors stay at their
/// observed row values. The full gradient is evaluated against the fitted
/// model-based, robust or clustered covariance and inference is asymptotic
/// normal conditional on observed X.
pub fn binary_average_discrete_change(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  predictor: &str,
) -> Result<BinaryDiscreteChange, StatsError> {
  problem.validate()?;
  let model = result.model;
  let Some(predictor_index) = problem
    .predictor_names
    .iter()
    .position(|name| name == predictor)
  else {
    return Err(invalid(
      model,
      &format!("discrete change predictor '{predictor}' is not in the retained model"),
    ));
  };
  let source_values = problem
    .design_matrix
    .iter()
    .map(|row| row[predictor_index])
    .collect::<Vec<_>>();
  let mut from_design_rows = full_design(problem);
  let mut to_design_rows = from_design_rows.clone();
  let column_index = predictor_index + usize::from(problem.include_intercept);
  for (from, to) in from_design_rows.iter_mut().zip(&mut to_design_rows) {
    from[column_index] = 0.0;
    to[column_index] = 1.0;
  }
  binary_average_discrete_change_for_design(
    problem,
    result,
    &BinaryDiscreteChangeDesign {
      predictor_name: predictor.to_owned(),
      source_values,
      from_design_rows,
      to_design_rows,
    },
  )
}

/// Estimate a discrete probability change from retained counterfactual design
/// rows. The full delta gradient covers every coefficient and covariance cross
/// term, including interaction columns changed by the original 0/1 source.
pub fn binary_average_discrete_change_for_design(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  design: &BinaryDiscreteChangeDesign,
) -> Result<BinaryDiscreteChange, StatsError> {
  problem.validate()?;
  let model = result.model;
  let n = problem.observation_count();
  let k = problem.parameter_count();
  let parameter_names = problem.parameter_names();
  if result.outcome != problem.outcome
    || result.predictor_names != problem.predictor_names
    || result.include_intercept != problem.include_intercept
    || result.sample != problem.sample
    || result.observation_count != n
    || result
      .coefficients
      .iter()
      .map(|coefficient| coefficient.name.clone())
      .collect::<Vec<_>>()
      != parameter_names
    || result.covariance.len() != k
    || result.covariance.iter().any(|row| row.len() != k)
    || result.fitted_probabilities.len() != n
  {
    return Err(invalid(
      model,
      "discrete changes require the exact retained fit/design/sample",
    ));
  }
  if result
    .coefficients
    .iter()
    .any(|coefficient| !coefficient.value.is_finite())
    || result
      .covariance
      .iter()
      .flatten()
      .any(|value| !value.is_finite())
  {
    return Err(failed(
      model,
      "discrete changes require finite fit quantities",
    ));
  }
  if design.predictor_name.is_empty() || design.source_values.len() != n {
    return Err(invalid(
      model,
      "discrete changes require a named source and one retained source value per observation",
    ));
  }
  if design
    .source_values
    .iter()
    .any(|value| *value != 0.0 && *value != 1.0)
  {
    return Err(invalid(
      model,
      &format!(
        "discrete change predictor '{}' must contain only 0 and 1 in the retained estimation sample",
        design.predictor_name
      ),
    ));
  }
  if !design.source_values.contains(&0.0) || !design.source_values.contains(&1.0) {
    return Err(invalid(
      model,
      &format!(
        "discrete change predictor '{}' requires both 0 and 1 in the retained estimation sample",
        design.predictor_name
      ),
    ));
  }
  if design.from_design_rows.len() != n
    || design.to_design_rows.len() != n
    || design
      .from_design_rows
      .iter()
      .chain(&design.to_design_rows)
      .any(|row| row.len() != k || row.iter().any(|value| !value.is_finite()))
  {
    return Err(invalid(
      model,
      "discrete changes require finite retained counterfactual design rows",
    ));
  }

  let coefficient_values = result
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .collect::<Vec<_>>();
  let linear_index = |row: &[f64]| {
    row
      .iter()
      .zip(&coefficient_values)
      .map(|(value, coefficient)| value * coefficient)
      .sum::<f64>()
  };
  let mut effect_sum = 0.0;
  let mut gradient_sum = vec![0.0; k];
  for (from, to) in design.from_design_rows.iter().zip(&design.to_design_rows) {
    let eta_from = linear_index(from);
    let eta_to = linear_index(to);
    if !eta_from.is_finite() || !eta_to.is_finite() {
      return Err(failed(model, "discrete change linear index is non-finite"));
    }
    let (probability_from, derivative_from) = binary_link_and_derivative(model, eta_from);
    let (probability_to, derivative_to) = binary_link_and_derivative(model, eta_to);
    if [
      probability_from,
      derivative_from,
      probability_to,
      derivative_to,
    ]
    .iter()
    .any(|value| !value.is_finite())
    {
      return Err(failed(model, "discrete change probability is non-finite"));
    }
    effect_sum += probability_to - probability_from;
    for column in 0..k {
      gradient_sum[column] += derivative_to * to[column] - derivative_from * from[column];
    }
  }
  let effect_value = effect_sum / n as f64;
  let gradient = gradient_sum
    .into_iter()
    .map(|value| value / n as f64)
    .collect::<Vec<_>>();
  let variance = (0..k)
    .map(|i| {
      (0..k)
        .map(|j| gradient[i] * result.covariance[i][j] * gradient[j])
        .sum::<f64>()
    })
    .sum::<f64>();
  if !effect_value.is_finite() || !variance.is_finite() || variance <= 0.0 {
    return Err(failed(
      model,
      "discrete change delta variance is non-finite or nonpositive",
    ));
  }
  let effect = inference(
    model,
    design.predictor_name.clone(),
    effect_value,
    variance.sqrt(),
  )?;
  Ok(BinaryDiscreteChange {
    model,
    predictor: design.predictor_name.clone(),
    from_value: 0,
    to_value: 1,
    effect,
    robust: result.robust,
    cluster: result.cluster.clone(),
    observation_count: n,
  })
}

/// Estimate the retained-sample average fitted-probability contrast for every
/// non-baseline level of one factor. All other design terms remain at their
/// observed values. The full gradient is evaluated against the fitted model,
/// robust or clustered covariance; inference is conditional on observed X.
pub fn binary_average_factor_contrasts(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  design: &BinaryFactorContrastDesign,
) -> Result<BinaryFactorContrasts, StatsError> {
  binary_average_factor_contrasts_with_products(problem, result, design, &[])
}

/// Recompute treatment-coded interaction columns under each counterfactual.
/// Triples are (output, left input, right input) in the predictor matrix,
/// without an intercept. Both inputs must precede their product.
pub fn binary_average_factor_contrasts_with_products(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
  design: &BinaryFactorContrastDesign,
  products: &[(usize, usize, usize)],
) -> Result<BinaryFactorContrasts, StatsError> {
  problem.validate()?;
  let model = result.model;
  let n = problem.observation_count();
  let k = problem.parameter_count();
  if result.outcome != problem.outcome
    || result.predictor_names != problem.predictor_names
    || result.include_intercept != problem.include_intercept
    || result.sample != problem.sample
    || result.observation_count != n
    || result
      .coefficients
      .iter()
      .map(|coefficient| coefficient.name.clone())
      .collect::<Vec<_>>()
      != problem.parameter_names()
    || result.covariance.len() != k
    || result.covariance.iter().any(|row| row.len() != k)
    || result.fitted_probabilities.len() != n
  {
    return Err(invalid(
      model,
      "factor contrasts require the exact retained fit/design/sample",
    ));
  }
  if result
    .coefficients
    .iter()
    .any(|coefficient| !coefficient.value.is_finite())
    || result
      .covariance
      .iter()
      .flatten()
      .any(|value| !value.is_finite())
    || result
      .fitted_probabilities
      .iter()
      .any(|probability| !probability.is_finite() || !(0.0..=1.0).contains(probability))
  {
    return Err(failed(
      model,
      "factor contrasts require finite fit quantities",
    ));
  }

  if design.variable.trim().is_empty()
    || design.levels.len() < 2
    || design.levels.len() != design.predictor_columns.len()
  {
    return Err(invalid(model, "factor contrast design is incomplete"));
  }
  let Some(baseline_index) = design
    .levels
    .iter()
    .position(|level| level == &design.baseline_level)
  else {
    return Err(invalid(
      model,
      "factor contrast baseline is absent from retained levels",
    ));
  };
  if design
    .levels
    .iter()
    .enumerate()
    .any(|(index, level)| design.levels[..index].contains(level))
  {
    return Err(invalid(model, "factor contrast levels must be unique"));
  }
  if design
    .predictor_columns
    .iter()
    .flatten()
    .any(|column| *column >= problem.predictor_names.len())
    || design
      .predictor_columns
      .iter()
      .flatten()
      .copied()
      .collect::<std::collections::HashSet<_>>()
      .len()
      != design.predictor_columns.iter().flatten().count()
  {
    return Err(invalid(
      model,
      "factor contrast columns do not match the retained design",
    ));
  }
  for (index, column) in design.predictor_columns.iter().enumerate() {
    let omitted_baseline = problem.include_intercept && index == baseline_index;
    if column.is_none() != omitted_baseline {
      return Err(invalid(
        model,
        "factor contrast columns do not match the intercept convention",
      ));
    }
  }

  let mut previous = None;
  for &(output, left, right) in products {
    if output >= problem.predictor_names.len()
      || left >= output
      || right >= output
      || left == right
      || previous.is_some_and(|index| index >= output)
      || design.predictor_columns.contains(&Some(output))
      || problem
        .design_matrix
        .iter()
        .any(|row| row[output] != row[left] * row[right])
    {
      return Err(invalid(
        model,
        "factor products do not match the retained design",
      ));
    }
    previous = Some(output);
  }
  let design_rows = full_design(problem);
  for row in &problem.design_matrix {
    let matching_levels = (0..design.levels.len())
      .filter(|candidate| {
        design
          .predictor_columns
          .iter()
          .enumerate()
          .all(|(level_index, column)| {
            column.is_none_or(|column| row[column] == f64::from(level_index == *candidate))
          })
      })
      .count();
    if matching_levels != 1 {
      return Err(invalid(
        model,
        "factor contrast columns do not encode one retained level per row",
      ));
    }
  }

  let coefficients = result
    .coefficients
    .iter()
    .map(|coefficient| coefficient.value)
    .collect::<Vec<_>>();
  let parameter_offset = usize::from(problem.include_intercept);
  let evaluate_level = |row: &[f64], level_index: usize| {
    let mut design_row = row.to_vec();
    for (index, column) in design.predictor_columns.iter().enumerate() {
      if let Some(column) = column {
        design_row[column + parameter_offset] = f64::from(index == level_index);
      }
    }
    for &(output, left, right) in products {
      design_row[output + parameter_offset] =
        design_row[left + parameter_offset] * design_row[right + parameter_offset];
    }
    let eta = design_row
      .iter()
      .zip(&coefficients)
      .map(|(value, coefficient)| value * coefficient)
      .sum::<f64>();
    (design_row, eta)
  };

  let mut contrasts = Vec::with_capacity(design.levels.len() - 1);
  for (target_index, target_level) in design.levels.iter().enumerate() {
    if target_index == baseline_index {
      continue;
    }
    let mut effect_sum = 0.0;
    let mut gradient_sum = vec![0.0; k];
    for row in &design_rows {
      let (baseline_design, baseline_eta) = evaluate_level(row, baseline_index);
      let (target_design, target_eta) = evaluate_level(row, target_index);
      if !baseline_eta.is_finite() || !target_eta.is_finite() {
        return Err(failed(model, "factor contrast linear index is non-finite"));
      }
      let (baseline_probability, baseline_derivative) =
        binary_link_and_derivative(model, baseline_eta);
      let (target_probability, target_derivative) = binary_link_and_derivative(model, target_eta);
      if [
        baseline_probability,
        baseline_derivative,
        target_probability,
        target_derivative,
      ]
      .iter()
      .any(|value| !value.is_finite())
      {
        return Err(failed(model, "factor contrast probability is non-finite"));
      }
      effect_sum += target_probability - baseline_probability;
      for column in 0..k {
        gradient_sum[column] +=
          target_derivative * target_design[column] - baseline_derivative * baseline_design[column];
      }
    }
    let effect_value = effect_sum / n as f64;
    let gradient = gradient_sum
      .into_iter()
      .map(|value| value / n as f64)
      .collect::<Vec<_>>();
    let variance = (0..k)
      .map(|i| {
        (0..k)
          .map(|j| gradient[i] * result.covariance[i][j] * gradient[j])
          .sum::<f64>()
      })
      .sum::<f64>();
    if !effect_value.is_finite() || !variance.is_finite() || variance <= 0.0 {
      return Err(failed(
        model,
        "factor contrast delta variance is non-finite or nonpositive",
      ));
    }
    let name = format!(
      "{}: {} vs {}",
      design.variable, target_level, design.baseline_level
    );
    let effect = inference(model, name, effect_value, variance.sqrt())?;
    contrasts.push(BinaryFactorContrast {
      level: target_level.clone(),
      effect,
    });
  }

  Ok(BinaryFactorContrasts {
    model,
    factor_variable: design.variable.clone(),
    baseline_level: design.baseline_level.clone(),
    contrasts,
    robust: result.robust,
    cluster: result.cluster.clone(),
    observation_count: n,
  })
}

/// Compatibility name for the logit variant of the shared binary core. It
/// only admits logit results, so prior callers stay name-checked.
pub fn logit_average_marginal_effects(
  problem: &EstimationProblem,
  result: &BinaryMleResult,
) -> Result<LogitMarginalEffects, StatsError> {
  if result.model != BinaryModel::Logit {
    return Err(invalid(
      BinaryModel::Logit,
      "the logit compatibility alias requires a logit result",
    ));
  }
  binary_average_marginal_effects(problem, result)
}
