//! Pointwise choice inference conditional on the current design. Compute the
//! log odds against all other alternatives directly from utilities so a rounded
//! probability of one never forces an artificial zero derivative.
use crate::{
  ConditionalLogitResult, LinearIndexInference, LinearIndexPrediction, MultinomialLogitResult,
  StatsError, conditional_logit::current_choice_scores, multinomial::result_layout,
  multinomial_predict_row,
};

fn invalid(reason: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("choice prediction: {reason}"))
}

fn logistic(z: f64) -> f64 {
  let tail = (-z.abs()).exp();
  if z >= 0. {
    1. / (1. + tail)
  } else {
    tail / (1. + tail)
  }
}

/// For j, return eta_j - log(sum_{h!=j} exp eta_h) and the softmax over
/// competitors alone. Subtract their maximum before taking exponentials.
fn against_rest(eta: &[f64], j: usize) -> (f64, Vec<f64>) {
  let center = eta
    .iter()
    .enumerate()
    .filter(|(h, _)| *h != j)
    .map(|(_, v)| *v)
    .fold(f64::NEG_INFINITY, f64::max);
  let mut weights = eta
    .iter()
    .enumerate()
    .map(|(h, v)| if j == h { 0. } else { (v - center).exp() })
    .collect::<Vec<_>>();
  let sum = weights.iter().sum::<f64>();
  for w in &mut weights {
    *w /= sum;
  }
  ((eta[j] - center) - sum.ln(), weights)
}

fn probability(
  delta: &LinearIndexInference,
  estimate: f64,
  log_odds: f64,
  gradient: &[f64],
) -> Result<LinearIndexPrediction, StatsError> {
  let odds = delta.predict_with_offset(gradient, log_odds)?;
  // Evaluate p(1-p) on the log scale, including when directly exponentiating
  // the tail would underflow before multiplication by a large standard error.
  let a = log_odds.abs();
  let se = if odds.standard_error == 0. {
    0.
  } else {
    (odds.standard_error.ln() - a - 2. * (-a).exp().ln_1p()).exp()
  };
  let interval = odds.interval.map(|(lo, hi)| {
    if odds.standard_error == 0. {
      (estimate, estimate)
    } else {
      (logistic(lo), logistic(hi))
    }
  });
  Ok(LinearIndexPrediction {
    estimate,
    standard_error: se,
    interval,
  })
}

/// One selection from a category-major MNL. The base category has no parameter
/// block but its probability depends on every estimated block.
pub struct MultinomialInference<'a> {
  result: &'a MultinomialLogitResult,
  nonbase: Vec<usize>,
  selected: usize,
  delta: LinearIndexInference,
}

impl<'a> MultinomialInference<'a> {
  pub fn new(
    result: &'a MultinomialLogitResult,
    category: i64,
    level: Option<f64>,
  ) -> Result<Self, StatsError> {
    let (k, nonbase) = result_layout(result)?;
    let selected = result
      .category_levels
      .binary_search(&category)
      .map_err(|_| invalid("unknown category"))?;
    let p = result.coefficients.len();
    let intercept = &result.coefficients[0].estimate.name;
    if k > 32
      || p > 128
      || (result.include_intercept
        && (intercept.trim().is_empty()
          || result.predictor_names.contains(intercept)
          || result
            .coefficients
            .chunks_exact(k)
            .any(|block| block[0].estimate.name != *intercept)))
      || result.coefficients.chunks_exact(k).any(|block| {
        block[usize::from(result.include_intercept)..]
          .iter()
          .zip(&result.predictor_names)
          .any(|(b, name)| b.estimate.name != *name)
      })
    {
      return Err(invalid("misaligned multinomial design"));
    }
    let delta = LinearIndexInference::normal_delta(p, &result.covariance, level)?;
    Ok(Self {
      result,
      nonbase,
      selected,
      delta,
    })
  }

  /// The base-relative index is a linear contrast. A probability interval
  /// instead uses the nonlinear log odds of the selected outcome vs the rest.
  pub fn predict(
    &self,
    predictors: &[f64],
    probability_scale: bool,
  ) -> Result<LinearIndexPrediction, StatsError> {
    let (p, eta) = multinomial_predict_row(self.result, predictors)?;
    let j = self.selected;
    let (center, weights) = if probability_scale {
      against_rest(&eta, j)
    } else {
      (eta[j], vec![0.; eta.len()])
    };
    let mut gradient = Vec::with_capacity(self.result.coefficients.len());
    for &c in &self.nonbase {
      let weight = if c == j { 1. } else { -weights[c] };
      if self.result.include_intercept {
        gradient.push(weight);
      }
      gradient.extend(predictors.iter().map(|x| weight * x));
    }
    if probability_scale {
      probability(&self.delta, p[j], center, &gradient)
    } else {
      self.delta.predict_with_offset(&gradient, center)
    }
  }
}

/// Inference for a complete current choice set with a shared utility slope.
pub struct ConditionalChoiceInference<'a> {
  result: &'a ConditionalLogitResult,
  delta: LinearIndexInference,
}

impl<'a> ConditionalChoiceInference<'a> {
  pub fn new(result: &'a ConditionalLogitResult, level: Option<f64>) -> Result<Self, StatsError> {
    let k = result.predictor_names.len();
    if !(1..=32).contains(&k)
      || result.coefficients.len() != k
      || result
        .coefficients
        .iter()
        .zip(&result.predictor_names)
        .any(|(b, name)| b.name != *name || !b.value.is_finite())
      || result.choice_set_size != result.alternative_levels.len()
      || !(2..=16).contains(&result.choice_set_size)
      || result.alternative_levels.windows(2).any(|a| a[0] >= a[1])
    {
      return Err(invalid("misaligned conditional choice design"));
    }
    Ok(Self {
      result,
      delta: LinearIndexInference::normal_delta(k, &result.covariance, level)?,
    })
  }

  pub fn predict_set(
    &self,
    rows: &[Vec<f64>],
    codes: &[i64],
  ) -> Result<Vec<LinearIndexPrediction>, StatsError> {
    let (p, eta) = current_choice_scores(self.result, rows, codes)?;
    p.into_iter()
      .enumerate()
      .map(|(j, value)| {
        let (center, weights) = against_rest(&eta, j);
        // Difference first, preserving any common shift in the utility inputs.
        let gradient = (0..self.result.predictor_names.len())
          .map(|r| {
            rows
              .iter()
              .zip(&weights)
              .filter(|(_, w)| **w != 0.)
              .map(|(x, w)| w * (rows[j][r] - x[r]))
              .sum::<f64>()
          })
          .collect::<Vec<_>>();
        probability(&self.delta, value, center, &gradient)
      })
      .collect()
  }
}
