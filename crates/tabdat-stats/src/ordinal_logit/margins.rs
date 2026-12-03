use super::{NORMAL_95, OrdinalLogitResult, dot, failed, invalid, log_cdf_difference, sigmoid};
use crate::StatsError;
use crate::distributions::chi_square_tail;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinalLogitEffect {
  pub category: i64,
  pub predictor: String,
  pub value: f64,
  pub standard_error: f64,
  pub statistic: Option<f64>,
  pub p_value: Option<f64>,
  pub confidence_lower: f64,
  pub confidence_upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinalLogitMarginalEffects {
  pub observation_count: usize,
  pub category_levels: Vec<i64>,
  pub discrete_predictor: Option<String>,
  /// Category order, then predictor order for continuous derivatives.
  pub effects: Vec<OrdinalLogitEffect>,
}

struct CumulativeEffect {
  value: f64,
  slopes: Vec<f64>,
  cut: f64,
}

fn density(argument: f64) -> f64 {
  sigmoid(argument) * sigmoid(-argument)
}

fn continuous_effects(
  design: &[Vec<f64>],
  slopes: &[f64],
  index: &[f64],
  cut: f64,
) -> Vec<CumulativeEffect> {
  let n = design.len() as f64;
  let mut mean_density = 0.0;
  let mut mean_curvature = 0.0;
  let mut curvature_times_x = vec![0.0; slopes.len()];
  for (row, index) in design.iter().zip(index) {
    let argument = cut - index;
    let f = density(argument);
    let curvature = -f * (0.5 * argument).tanh();
    mean_density += f / n;
    mean_curvature += curvature / n;
    for (average, x) in curvature_times_x.iter_mut().zip(row) {
      *average += (curvature / n) * x;
    }
  }
  slopes
    .iter()
    .enumerate()
    .map(|(predictor, &slope)| {
      let mut gradient = curvature_times_x
        .iter()
        .map(|v| slope * v)
        .collect::<Vec<_>>();
      gradient[predictor] -= mean_density;
      CumulativeEffect {
        value: -slope * mean_density,
        slopes: gradient,
        cut: -slope * mean_curvature,
      }
    })
    .collect()
}

fn discrete_effect(
  design: &[Vec<f64>],
  index_at_zero: &[f64],
  predictor: usize,
  slope: f64,
  cut: f64,
) -> CumulativeEffect {
  let n = design.len() as f64;
  let mut result = CumulativeEffect {
    value: 0.0,
    slopes: vec![0.0; design[0].len()],
    cut: 0.0,
  };
  for (row, index) in design.iter().zip(index_at_zero) {
    let at_zero = cut - index;
    let at_one = cut - (index + slope);
    let difference = -slope.signum()
      * log_cdf_difference(at_zero.max(at_one), at_zero.min(at_one), slope.abs()).exp();
    let f0 = density(at_zero);
    let f1 = density(at_one);
    result.value += difference / n;
    result.cut += (f1 - f0) / n;
    for (column, (gradient, x)) in result.slopes.iter_mut().zip(row).enumerate() {
      *gradient += if column == predictor {
        -f1 / n
      } else {
        ((f0 - f1) / n) * x
      };
    }
  }
  result
}

fn estimate(
  category: i64,
  predictor: &str,
  value: f64,
  gradient: &[f64],
  covariance: &[Vec<f64>],
) -> Result<OrdinalLogitEffect, StatsError> {
  let variance = gradient
    .iter()
    .zip(covariance)
    .map(|(g, row)| g * dot(row, gradient))
    .sum::<f64>();
  if !value.is_finite()
    || !variance.is_finite()
    || (variance <= 0.0 && gradient.iter().any(|&g| g != 0.0))
  {
    return Err(failed("nonfinite ordered effect or invalid delta variance"));
  }
  let standard_error = variance.sqrt();
  let statistic = (standard_error > 0.0).then(|| value / standard_error);
  if statistic.is_some_and(|z| !z.is_finite()) {
    return Err(failed("nonfinite ordered effect statistic"));
  }
  let p_value = statistic.map(|z| chi_square_tail(z * z, 1));
  let confidence_lower = value - NORMAL_95 * standard_error;
  let confidence_upper = value + NORMAL_95 * standard_error;
  if p_value.is_some_and(|p| !p.is_finite())
    || !confidence_lower.is_finite()
    || !confidence_upper.is_finite()
  {
    return Err(failed("nonfinite ordered effect inference"));
  }
  Ok(OrdinalLogitEffect {
    category,
    predictor: predictor.into(),
    value,
    standard_error,
    statistic,
    p_value,
    confidence_lower,
    confidence_upper,
  })
}

/// Average category probability derivatives on the retained design, or average
/// differences from setting one observed binary predictor first to 0 and then
/// to 1. Delta inference uses the complete joint slope/cutpoint covariance.
pub fn ordinal_logit_marginal_effects(
  result: &OrdinalLogitResult,
  design: &[Vec<f64>],
  discrete_predictor: Option<&str>,
) -> Result<OrdinalLogitMarginalEffects, StatsError> {
  let k = result.predictor_names.len();
  let dimension = k + result.cutpoints.len();
  if design.is_empty()
    || design.len() != result.observation_count
    || result.coefficients.len() != k
    || result.category_levels.len() != result.cutpoints.len() + 1
    || result.covariance.len() != dimension
    || result.covariance.iter().any(|row| row.len() != dimension)
    || design
      .iter()
      .any(|row| row.len() != k || row.iter().any(|x| !x.is_finite()))
  {
    return Err(invalid(
      "ordered margins require the complete retained estimation design and fit",
    ));
  }
  let slopes = result
    .coefficients
    .iter()
    .map(|b| b.value)
    .collect::<Vec<_>>();
  let discrete = discrete_predictor
    .map(|name| {
      let index = result
        .predictor_names
        .iter()
        .position(|x| x == name)
        .ok_or_else(|| invalid(&format!("unknown retained predictor: {name}")))?;
      if design.iter().any(|row| !matches!(row[index], 0.0 | 1.0))
        || !design.iter().any(|row| row[index] == 0.0)
        || !design.iter().any(|row| row[index] == 1.0)
      {
        return Err(invalid(
          "discrete() requires a retained numeric predictor with both 0 and 1 and no other values",
        ));
      }
      Ok(index)
    })
    .transpose()?;
  let mut index_slopes = slopes.clone();
  if let Some(j) = discrete {
    index_slopes[j] = 0.0;
  }
  let index = design
    .iter()
    .map(|row| dot(row, &index_slopes))
    .collect::<Vec<_>>();
  if index
    .iter()
    .any(|v| !v.is_finite() || discrete.is_some_and(|j| !(v + slopes[j]).is_finite()))
  {
    return Err(failed("nonfinite ordered margins index"));
  }
  let cumulative = result
    .cutpoints
    .iter()
    .map(|cut| {
      let cut = cut.estimate.value;
      if let Some(j) = discrete {
        vec![discrete_effect(design, &index, j, slopes[j], cut)]
      } else {
        continuous_effects(design, &slopes, &index, cut)
      }
    })
    .collect::<Vec<_>>();
  let predictors = discrete.map_or(result.predictor_names.as_slice(), |j| {
    &result.predictor_names[j..=j]
  });
  let mut effects = Vec::with_capacity(result.category_levels.len() * predictors.len());
  let mut gradient = vec![0.0; dimension];
  for (category, &code) in result.category_levels.iter().enumerate() {
    for (j, name) in predictors.iter().enumerate() {
      gradient.fill(0.0);
      let mut value = 0.0;
      let bounds = category
        .checked_sub(1)
        .map(|i| (i, -1.0))
        .into_iter()
        .chain((category < cumulative.len()).then_some((category, 1.0)));
      for (i, sign) in bounds {
        let effect = &cumulative[i][j];
        value += sign * effect.value;
        for (derivative, slope) in gradient.iter_mut().zip(&effect.slopes) {
          *derivative += sign * slope;
        }
        gradient[k + i] = sign * effect.cut;
      }
      effects.push(estimate(code, name, value, &gradient, &result.covariance)?);
    }
  }
  Ok(OrdinalLogitMarginalEffects {
    observation_count: design.len(),
    category_levels: result.category_levels.clone(),
    discrete_predictor: discrete_predictor.map(str::to_owned),
    effects,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{EstimationProblem, fit_ordinal_logit};

  #[test]
  fn symmetric_middle_effect_has_zero_first_order_uncertainty() {
    let outcome = vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0];
    let design = vec![
      vec![0.0],
      vec![0.0],
      vec![0.0],
      vec![1.0],
      vec![1.0],
      vec![1.0],
    ];
    let problem = EstimationProblem::new("y", vec!["x".into()], outcome, design)
      .unwrap()
      .with_intercept(false);
    let fit = fit_ordinal_logit(&problem).unwrap();
    for kind in [None, Some("x")] {
      let effects = ordinal_logit_marginal_effects(&fit, &problem.design_matrix, kind).unwrap();
      let middle = &effects.effects[1];
      assert_eq!(middle.value, 0.0);
      assert_eq!(middle.standard_error, 0.0);
      assert_eq!(middle.confidence_lower, 0.0);
      assert_eq!(middle.confidence_upper, 0.0);
      assert_eq!(middle.statistic, None);
      assert_eq!(middle.p_value, None);
      assert!(effects.effects[0].standard_error > 0.0);
    }
  }

  #[test]
  fn discrete_cumulative_difference_keeps_a_small_tail_probability() {
    let effect = discrete_effect(&[vec![0.0]], &[-650.], 0, 1e-12, 0.0);
    assert!(effect.value < 0.0);
    let expected = -(-650.0_f64).exp() * 1e-12;
    assert!((effect.value / expected - 1.0).abs() < 1e-11);
  }
}
