//! Proportional-odds logistic likelihood in the natural slope/cut coordinates.

use crate::distributions::chi_square_tail;
use crate::matrix::{choice_information_inverse, qr_decompose_with_response, sandwich};
use crate::{EstimationProblem, EstimationSample, LogitEstimate, StatsError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod margins;
mod proportional_odds;
pub use margins::{
  OrdinalLogitEffect, OrdinalLogitMarginalEffects, ordinal_logit_marginal_effects,
};
pub use proportional_odds::{ProportionalOddsTest, proportional_odds_score_test};

pub const MAX_ORDINAL_LOGIT_ROWS: usize = 10_000;
pub const MAX_ORDINAL_LOGIT_PREDICTORS: usize = 32;
const MAX_CATEGORIES: usize = 16;
const TOLERANCE: f64 = 1e-10;
const NORMAL_95: f64 = 1.959963984540054;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinalLogitCut {
  pub lower_category: i64,
  pub upper_category: i64,
  #[serde(flatten)]
  pub estimate: LogitEstimate,
}

/// Covariance rows and columns are slopes in predictor order, followed by cuts
/// in ascending category order. Covariance uses the observed information sum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinalLogitResult {
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub category_levels: Vec<i64>,
  pub category_counts: Vec<usize>,
  pub observation_count: usize,
  pub coefficients: Vec<LogitEstimate>,
  pub cutpoints: Vec<OrdinalLogitCut>,
  pub covariance: Vec<Vec<f64>>,
  pub log_likelihood: f64,
  pub null_log_likelihood: f64,
  pub likelihood_ratio: f64,
  pub likelihood_ratio_df: usize,
  pub likelihood_ratio_p_value: f64,
  pub mcfadden_r_squared: f64,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
  pub sample: Option<EstimationSample>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(message.into())
}

fn log_sigmoid(x: f64) -> f64 {
  x.min(0.0) - (-x.abs()).exp().ln_1p()
}

fn sigmoid(x: f64) -> f64 {
  let tail = (-x.abs()).exp();
  if x >= 0.0 {
    1.0 / (1.0 + tail)
  } else {
    tail / (1.0 + tail)
  }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
  a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn maximum_absolute(values: &[f64]) -> f64 {
  values.iter().map(|v| v.abs()).fold(0.0, f64::max)
}

fn log_probability(lower: Option<f64>, upper: Option<f64>, index: f64) -> f64 {
  match (lower, upper) {
    (None, Some(upper)) => log_sigmoid(upper - index),
    (Some(lower), None) => log_sigmoid(index - lower),
    // Factor the CDF difference. Use the cut gap directly to avoid rounding
    // away the gap when the two bounds have a large common linear index.
    (Some(lower), Some(upper)) => log_cdf_difference(upper - index, lower - index, upper - lower),
    (None, None) => unreachable!("ordinal probability requires at least one cut"),
  }
}

fn log_cdf_difference(upper: f64, lower: f64, gap: f64) -> f64 {
  log_sigmoid(upper) + log_sigmoid(-lower) + (-(-gap).exp_m1()).ln()
}

struct Likelihood<'a> {
  design: &'a [Vec<f64>],
  category_positions: &'a [usize],
  slope_count: usize,
}

impl Likelihood<'_> {
  fn value(&self, parameters: &[f64]) -> f64 {
    let (slopes, cuts) = parameters.split_at(self.slope_count);
    if parameters.iter().any(|v| !v.is_finite()) || cuts.windows(2).any(|c| c[0] >= c[1]) {
      return f64::NEG_INFINITY;
    }
    self
      .design
      .iter()
      .zip(self.category_positions)
      .map(|(row, &category)| {
        let index = dot(row, slopes);
        if !index.is_finite() {
          return f64::NEG_INFINITY;
        }
        log_probability(
          category.checked_sub(1).map(|i| cuts[i]),
          cuts.get(category).copied(),
          index,
        )
      })
      .sum()
  }

  fn derivatives(&self, parameters: &[f64]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let (slopes, cuts) = parameters.split_at(self.slope_count);
    let dimension = parameters.len();
    let mut score = vec![0.0; dimension];
    let mut information = vec![vec![0.0; dimension]; dimension];
    let mut direction = Vec::with_capacity(self.slope_count + 1);

    for (row, &category) in self.design.iter().zip(self.category_positions) {
      let index = dot(row, slopes);
      let upper = cuts.get(category);
      let lower = category.checked_sub(1).map(|lower| &cuts[lower]);
      for (cut, sign, argument) in upper
        .map(|upper| (category, 1.0, upper - index))
        .into_iter()
        .chain(lower.map(|lower| (category - 1, -1.0, index - lower)))
      {
        direction.clear();
        direction.extend(row.iter().enumerate().map(|(i, &x)| (i, -sign * x)));
        direction.push((self.slope_count + cut, sign));
        let tail = sigmoid(-argument);
        accumulate(
          &mut score,
          &mut information,
          &direction,
          tail,
          tail * sigmoid(argument),
        );
      }
      if let (Some(lower), Some(upper)) = (lower, upper) {
        let negative_gap = lower - upper;
        let denominator = -negative_gap.exp_m1();
        let gradient = negative_gap.exp() / denominator;
        accumulate(
          &mut score,
          &mut information,
          &[
            (self.slope_count + category - 1, -1.0),
            (self.slope_count + category, 1.0),
          ],
          gradient,
          gradient / denominator,
        );
      }
    }
    let n = self.design.len() as f64;
    for (i, value) in score.iter_mut().enumerate() {
      *value /= n;
      let (previous, remaining) = information.split_at_mut(i);
      let row = &mut remaining[0];
      for (entry, previous_row) in row.iter_mut().zip(previous) {
        *entry /= n;
        previous_row[i] = *entry;
      }
      row[i] /= n;
    }
    (score, information)
  }
}

fn accumulate(
  score: &mut [f64],
  information: &mut [Vec<f64>],
  direction: &[(usize, f64)],
  gradient: f64,
  curvature: f64,
) {
  for &(i, value) in direction {
    score[i] += gradient * value;
  }
  accumulate_information(information, direction, curvature);
}

fn accumulate_information(
  information: &mut [Vec<f64>],
  direction: &[(usize, f64)],
  curvature: f64,
) {
  for (position, &(i, value)) in direction.iter().enumerate() {
    for &(j, other) in &direction[..=position] {
      information[i][j] += curvature * value * other;
    }
  }
}

struct MaximumLikelihood {
  parameters: Vec<f64>,
  covariance: Vec<Vec<f64>>,
  value: f64,
  iterations: usize,
  score_bound: f64,
  step_bound: f64,
}

fn maximize(
  likelihood: Likelihood<'_>,
  mut parameters: Vec<f64>,
) -> Result<MaximumLikelihood, StatsError> {
  let mut value = likelihood.value(&parameters);
  for iterations in 1..=100 {
    let (score, information) = likelihood.derivatives(&parameters);
    let inverse = choice_information_inverse(&information)?;
    let step = inverse
      .iter()
      .map(|row| dot(row, &score))
      .collect::<Vec<_>>();
    if step.iter().any(|v| !v.is_finite()) {
      return Err(failed("nonfinite Newton step"));
    }
    let score_bound = maximum_absolute(&score);
    let step_bound = maximum_absolute(&step);
    if score_bound <= TOLERANCE && step_bound <= TOLERANCE {
      let n = likelihood.design.len() as f64;
      let covariance = inverse
        .into_iter()
        .map(|row| row.into_iter().map(|v| v / n).collect())
        .collect();
      return Ok(MaximumLikelihood {
        parameters,
        covariance,
        value,
        iterations,
        score_bound,
        step_bound,
      });
    }
    let mut damping = 1.0;
    let mut accepted = None;
    for _ in 0..40 {
      let candidate = parameters
        .iter()
        .zip(&step)
        .map(|(b, s)| b + damping * s)
        .collect::<Vec<_>>();
      let next_value = likelihood.value(&candidate);
      if next_value.is_finite() && next_value >= value - 1e-12 * (1.0 + value.abs()) {
        accepted = Some((candidate, next_value));
        break;
      }
      damping *= 0.5;
    }
    (parameters, value) = accepted.ok_or_else(|| failed("Newton line search did not converge"))?;
  }
  Err(failed(
    "iteration limit reached; possible separation or nonidentification",
  ))
}

fn inference(name: String, value: f64, variance: f64) -> Result<LogitEstimate, StatsError> {
  let standard_error = variance.sqrt();
  let statistic = value / standard_error;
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
    return Err(failed("nonfinite normal inference or nonpositive variance"));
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

fn center_scale_design(
  design: &mut [Vec<f64>],
  predictors: &[String],
) -> Result<(Vec<f64>, Vec<f64>), StatsError> {
  let n = design.len();
  let k = predictors.len();
  let mut centers = Vec::with_capacity(k);
  let mut scales = Vec::with_capacity(k);
  for (column, name) in predictors.iter().enumerate() {
    let max = design
      .iter()
      .map(|row| row[column].abs())
      .fold(0.0, f64::max);
    let center = if max == 0.0 {
      0.0
    } else {
      max * (design.iter().map(|row| row[column] / max).sum::<f64>() / n as f64)
    };
    for row in design.iter_mut() {
      row[column] -= center;
    }
    let max_deviation = design
      .iter()
      .map(|row| row[column].abs())
      .fold(0.0, f64::max);
    if max_deviation == 0.0 {
      return Err(invalid(&format!("no variation in predictor: {name}")));
    }
    let scale = max_deviation
      * (design
        .iter()
        .map(|row| (row[column] / max_deviation).powi(2))
        .sum::<f64>()
        / n as f64)
        .sqrt();
    if !(scale > 0.0 && (1.0 / scale).is_finite()) || !scale.is_finite() {
      return Err(failed("undefined predictor scale"));
    }
    for row in design.iter_mut() {
      row[column] /= scale;
    }
    centers.push(center);
    scales.push(scale);
  }
  Ok((centers, scales))
}

/// Fit an unweighted proportional-odds model with one common coefficient per
/// predictor, an estimated cut between each observed adjacent pair, and no
/// separate constant. The caller supplies the complete finite sample.
pub fn fit_ordinal_logit(problem: &EstimationProblem) -> Result<OrdinalLogitResult, StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let k = problem.predictor_names.len();
  if problem.include_intercept || problem.weights.is_some() {
    return Err(invalid(
      "ordered logit requires an unweighted design without a separate intercept",
    ));
  }
  if n > MAX_ORDINAL_LOGIT_ROWS || k > MAX_ORDINAL_LOGIT_PREDICTORS {
    return Err(invalid(
      "requires at most 10000 observations and 32 predictors",
    ));
  }
  let mut categories = BTreeMap::new();
  let codes = problem
    .response
    .iter()
    .map(|&code| {
      if code.fract() != 0.0 || code.abs() > 9_007_199_254_740_991.0 {
        return Err(invalid(
          "outcomes must be exact integer codes within +/- (2^53-1)",
        ));
      }
      let code = code as i64;
      *categories.entry(code).or_insert(0usize) += 1;
      Ok(code)
    })
    .collect::<Result<Vec<_>, _>>()?;
  if !(3..=MAX_CATEGORIES).contains(&categories.len()) {
    return Err(invalid("requires between 3 and 16 observed outcome levels"));
  }
  let (category_levels, category_counts): (Vec<_>, Vec<_>) = categories.into_iter().unzip();
  let positions = codes
    .iter()
    .map(|code| {
      category_levels
        .binary_search(code)
        .expect("code was counted")
    })
    .collect::<Vec<_>>();
  let dimension = k + category_levels.len() - 1;
  if n <= dimension {
    return Err(StatsError::ZeroDegreesOfFreedom {
      observations: n,
      parameters: dimension,
    });
  }
  if n * (k + 1).pow(2) > 10_000_000 {
    return Err(invalid("requires N × (predictors + 1)^2 <= 10000000"));
  }

  let mut design = problem.design_matrix.clone();
  let (centers, scales) = center_scale_design(&mut design, &problem.predictor_names)?;
  // A constant linear combination would shift every cut by the same amount.
  for row in &mut design {
    row.push(1.0);
  }
  qr_decompose_with_response(&design, &vec![0.0; n])?;
  for row in &mut design {
    row.pop();
  }

  let mut initial = vec![0.0; k];
  let mut cumulative = 0;
  for count in &category_counts[..category_counts.len() - 1] {
    cumulative += count;
    initial.push((cumulative as f64 / (n - cumulative) as f64).ln());
  }
  let likelihood = Likelihood {
    design: &design,
    category_positions: &positions,
    slope_count: k,
  };
  let fitted = maximize(likelihood, initial)?;
  let mut transform = vec![vec![0.0; dimension]; dimension];
  for (i, row) in transform.iter_mut().enumerate() {
    if i < k {
      row[i] = 1.0 / scales[i];
    } else {
      for j in 0..k {
        row[j] = centers[j] / scales[j];
      }
      row[i] = 1.0;
    }
  }
  let parameters = transform
    .iter()
    .map(|row| dot(row, &fitted.parameters))
    .collect::<Vec<_>>();
  let covariance = sandwich(&transform, &fitted.covariance)?;
  if parameters[k..].windows(2).any(|c| c[0] >= c[1])
    || covariance.iter().flatten().any(|v| !v.is_finite())
  {
    return Err(failed(
      "ordered cuts or covariance could not be represented on the original predictor scale",
    ));
  }
  let coefficients = problem
    .predictor_names
    .iter()
    .enumerate()
    .map(|(i, name)| inference(name.clone(), parameters[i], covariance[i][i]))
    .collect::<Result<Vec<_>, _>>()?;
  let cutpoints = category_levels
    .windows(2)
    .enumerate()
    .map(|(i, adjacent)| {
      let (lower_category, upper_category) = (adjacent[0], adjacent[1]);
      Ok(OrdinalLogitCut {
        lower_category,
        upper_category,
        estimate: inference(
          format!("cut[{lower_category}|{upper_category}]"),
          parameters[k + i],
          covariance[k + i][k + i],
        )?,
      })
    })
    .collect::<Result<Vec<_>, StatsError>>()?;
  let null_log_likelihood = category_counts
    .iter()
    .map(|&count| count as f64 * (count as f64 / n as f64).ln())
    .sum::<f64>();
  let likelihood_ratio = (2.0 * (fitted.value - null_log_likelihood)).max(0.0);
  Ok(OrdinalLogitResult {
    outcome: problem.outcome.clone(),
    predictor_names: problem.predictor_names.clone(),
    category_levels,
    category_counts,
    observation_count: n,
    coefficients,
    cutpoints,
    covariance,
    log_likelihood: fitted.value,
    null_log_likelihood,
    likelihood_ratio,
    likelihood_ratio_df: k,
    likelihood_ratio_p_value: chi_square_tail(likelihood_ratio, k),
    mcfadden_r_squared: 1.0 - fitted.value / null_log_likelihood,
    iterations: fitted.iterations,
    max_abs_scaled_score: fitted.score_bound,
    max_abs_scaled_newton_step: fitted.step_bound,
    sample: problem.sample.clone(),
  })
}

/// Score the raw linear index and optionally one category probability using the
/// retained ordered categories. Current outcomes are irrelevant to prediction.
pub fn ordinal_logit_predict_row(
  result: &OrdinalLogitResult,
  predictors: &[f64],
  category_position: Option<usize>,
) -> Result<f64, StatsError> {
  if predictors.len() != result.coefficients.len()
    || predictors.iter().any(|v| !v.is_finite())
    || category_position.is_some_and(|p| p > result.cutpoints.len() || result.cutpoints.is_empty())
  {
    return Err(invalid(
      "prediction requires a finite predictor row and a retained category",
    ));
  }
  let index = result
    .coefficients
    .iter()
    .zip(predictors)
    .map(|(b, x)| b.value * x)
    .sum::<f64>();
  if !index.is_finite() {
    return Err(failed("nonfinite prediction index"));
  }
  Ok(match category_position {
    Some(category) => {
      let lower = category
        .checked_sub(1)
        .map(|i| result.cutpoints[i].estimate.value);
      let upper = result.cutpoints.get(category).map(|cut| cut.estimate.value);
      log_probability(lower, upper, index).exp()
    }
    None => index,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn interior_log_probability_keeps_the_cut_gap_in_extreme_tails() {
    let upper = 1e-12_f64;
    let expected = -1000.0 + upper.ln();
    for index in [-1000.0, 1000.0] {
      let actual = log_probability(Some(0.0), Some(upper), index);
      assert!((actual - expected).abs() < 2e-12, "{actual} != {expected}");
    }
  }

  #[test]
  fn exact_frequencies_identify_four_nonconsecutive_levels_and_shifted_cuts() {
    let levels = [-7., 0., 3., 20.];
    let mut outcome = Vec::new();
    let mut design = Vec::new();
    for (i, counts) in [[1, 1, 1, 1], [15, 20, 28, 42], [35, 56, 104, 260]]
      .into_iter()
      .enumerate()
    {
      for (level, count) in levels.into_iter().zip(counts) {
        for _ in 0..count {
          outcome.push(level);
          design.push(vec![10.0 + 2.0 * i as f64]);
        }
      }
    }
    let problem = EstimationProblem::new("y", vec!["x".into()], outcome, design)
      .unwrap()
      .with_intercept(false);
    let fit = fit_ordinal_logit(&problem).unwrap();
    assert_eq!(fit.category_levels, [-7, 0, 3, 20]);
    let beta = 2.0_f64.ln() / 2.0;
    assert!((fit.coefficients[0].value - beta).abs() < 1e-9);
    for (cut, odds) in fit.cutpoints.iter().zip([1.0_f64 / 3.0, 1.0, 3.0]) {
      assert!((cut.estimate.value - (odds.ln() + 10.0 * beta)).abs() < 1e-8);
    }
    for (category, frequency) in [35, 56, 104, 260].into_iter().enumerate() {
      let probability = ordinal_logit_predict_row(&fit, &[14.0], Some(category)).unwrap();
      assert!((probability - f64::from(frequency) / 455.0).abs() < 1e-10);
    }
    let mut codes = problem
      .response
      .iter()
      .map(|&value| value as i64)
      .collect::<Vec<_>>();
    let diagnostic = proportional_odds_score_test(&fit, &problem.design_matrix, &codes).unwrap();
    assert_eq!(diagnostic.degrees_of_freedom, 2);
    assert!(diagnostic.statistic < 1e-16);
    let last = codes.len() - 1;
    codes.swap(0, last);
    assert!(matches!(
      proportional_odds_score_test(&fit, &problem.design_matrix, &codes),
      Err(StatsError::EstimationFailed(message)) if message.contains("not stationary")
    ));
  }

  #[test]
  fn separated_and_intercept_confounded_designs_fail() {
    let outcome = vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0];
    for rows in [
      vec![
        vec![-2.0],
        vec![-1.0],
        vec![0.0],
        vec![0.0],
        vec![1.0],
        vec![2.0],
      ],
      vec![vec![1.0]; 6],
      vec![
        vec![1., 0.],
        vec![1., 0.],
        vec![0., 1.],
        vec![0., 1.],
        vec![1., 0.],
        vec![0., 1.],
      ],
    ] {
      let names = (0..rows[0].len()).map(|i| format!("x{i}")).collect();
      let problem = EstimationProblem::new("y", names, outcome.clone(), rows)
        .unwrap()
        .with_intercept(false);
      assert!(fit_ordinal_logit(&problem).is_err());
    }
  }
}
