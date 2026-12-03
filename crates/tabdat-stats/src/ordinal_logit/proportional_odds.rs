use super::{
  MAX_CATEGORIES, MAX_ORDINAL_LOGIT_PREDICTORS, MAX_ORDINAL_LOGIT_ROWS, OrdinalLogitResult,
  accumulate_information, center_scale_design, dot, failed, invalid, log_probability, log_sigmoid,
};
use crate::{StatsError, distributions::chi_square_tail, matrix::choice_information_inverse};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProportionalOddsTest {
  pub outcome: String,
  pub predictor_names: Vec<String>,
  pub category_levels: Vec<i64>,
  pub observation_count: usize,
  pub statistic: f64,
  pub degrees_of_freedom: usize,
  pub p_value: f64,
  /// Maximum absolute restricted score in centered/RMS-scaled coordinates,
  /// averaged over the estimation rows.
  pub max_abs_restricted_score: f64,
}

/// Rao score test of common slopes across cuts. The alternative information is
/// expected conditional on the retained design. Evaluate both the score and
/// information at the fitted restricted model.
pub fn proportional_odds_score_test(
  fit: &OrdinalLogitResult,
  retained_design: &[Vec<f64>],
  outcomes: &[i64],
) -> Result<ProportionalOddsTest, StatsError> {
  let n = fit.observation_count;
  let k = fit.predictor_names.len();
  let categories = &fit.category_levels;
  if n == 0
    || n > MAX_ORDINAL_LOGIT_ROWS
    || !(1..=MAX_ORDINAL_LOGIT_PREDICTORS).contains(&k)
    || !(3..=MAX_CATEGORIES).contains(&categories.len())
    || fit.coefficients.len() != k
    || fit.cutpoints.len() + 1 != categories.len()
    || outcomes.len() != n
    || retained_design.len() != n
    || retained_design
      .iter()
      .any(|row| row.len() != k || row.iter().any(|v| !v.is_finite()))
    || categories.windows(2).any(|levels| levels[0] >= levels[1])
  {
    return Err(invalid(
      "requires an identified ordered logit and its complete retained estimation rows",
    ));
  }
  let block = k + 1;
  let dimension = block * fit.cutpoints.len();
  if dimension > 128 || n * categories.len() * block.pow(2) > 30_000_000 {
    return Err(invalid(
      "requires at most 128 alternative parameters and N × levels × (predictors + 1)^2 <= 30000000",
    ));
  }

  let mut design = retained_design.to_vec();
  let (centers, scales) = center_scale_design(&mut design, &fit.predictor_names)?;
  let raw_slopes = fit.coefficients.iter().map(|b| b.value).collect::<Vec<_>>();
  let slopes = raw_slopes
    .iter()
    .zip(scales)
    .map(|(b, s)| b * s)
    .collect::<Vec<_>>();
  let shift = dot(&centers, &raw_slopes);
  let cuts = fit
    .cutpoints
    .iter()
    .map(|cut| cut.estimate.value - shift)
    .collect::<Vec<_>>();
  if cuts.iter().chain(&slopes).any(|v| !v.is_finite())
    || cuts.windows(2).any(|bounds| bounds[0] >= bounds[1])
  {
    return Err(failed(
      "nonfinite coefficients or unordered cutpoints in the restricted fit",
    ));
  }

  let normalizer = 1.0 / n as f64;
  let mut score = vec![0.0; dimension];
  let mut information = vec![vec![0.0; dimension]; dimension];
  let mut counts = vec![0; categories.len()];
  let mut log_density = vec![0.0; cuts.len()];
  let mut weighted_direction = Vec::with_capacity(2 * block);
  for (row, outcome) in design.iter().zip(outcomes) {
    let observed = categories
      .binary_search(outcome)
      .map_err(|_| invalid("retained outcome is absent from the ordered categories"))?;
    counts[observed] += 1;
    let index = dot(row, &slopes);
    if !index.is_finite() {
      return Err(failed("nonfinite index in the retained estimation design"));
    }
    for (density, cut) in log_density.iter_mut().zip(&cuts) {
      let argument = cut - index;
      *density = log_sigmoid(argument) + log_sigmoid(-argument);
    }
    for category in 0..categories.len() {
      let lower = category.checked_sub(1);
      let upper = (category < cuts.len()).then_some(category);
      let log_p = log_probability(lower.map(|j| cuts[j]), upper.map(|j| cuts[j]), index);
      if !log_p.is_finite() {
        return Err(failed(
          "nonfinite category log probability in the retained design",
        ));
      }
      weighted_direction.clear();
      for (cut, sign) in lower
        .map(|j| (j, -1.0))
        .into_iter()
        .chain(upper.map(|j| (j, 1.0)))
      {
        // The CDF derivative is the logistic density times [1,-x]. Scale by
        // sqrt(p) before the outer product to avoid dividing tiny p and f².
        let root = sign * (log_density[cut] - 0.5 * log_p).exp();
        let offset = cut * block;
        weighted_direction.push((offset, root));
        weighted_direction.extend(
          row
            .iter()
            .enumerate()
            .map(|(j, x)| (offset + 1 + j, -root * x)),
        );
        if category == observed {
          let derivative = normalizer * sign * (log_density[cut] - log_p).exp();
          score[offset] += derivative;
          for (gradient, x) in score[offset + 1..offset + block].iter_mut().zip(row) {
            *gradient -= derivative * x;
          }
        }
      }
      accumulate_information(&mut information, &weighted_direction, normalizer);
    }
  }
  if counts != fit.category_counts || score.iter().any(|value| !value.is_finite()) {
    return Err(failed(
      "invalid outcome counts or nonfinite score in the retained sample",
    ));
  }

  // The cut intercept scores and summed slopes span the restricted model.
  let cut_score = score.iter().step_by(block).map(|value| value.abs());
  let slope_score = (1..block).map(|j| score[j..].iter().step_by(block).sum::<f64>().abs());
  let max_abs_restricted_score = cut_score.chain(slope_score).fold(0.0, f64::max);
  if max_abs_restricted_score > 1e-8 {
    return Err(failed(
      "retained fit is not stationary for the proportional-odds null",
    ));
  }
  let inverse = choice_information_inverse(&information)?;
  let solved = inverse
    .iter()
    .map(|row| dot(row, &score))
    .collect::<Vec<_>>();
  let statistic = n as f64 * dot(&score, &solved);
  let degrees_of_freedom = (categories.len() - 2) * k;
  let p_value = chi_square_tail(statistic, degrees_of_freedom);
  if !statistic.is_finite() || !p_value.is_finite() {
    return Err(failed("invalid proportional-odds score statistic"));
  }
  Ok(ProportionalOddsTest {
    outcome: fit.outcome.clone(),
    predictor_names: fit.predictor_names.clone(),
    category_levels: categories.clone(),
    observation_count: n,
    statistic,
    degrees_of_freedom,
    p_value,
    max_abs_restricted_score,
  })
}
