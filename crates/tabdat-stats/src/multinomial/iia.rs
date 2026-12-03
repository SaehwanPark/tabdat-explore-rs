use super::{
  MultinomialLogitResult, MultinomialOptions, fit_multinomial_logit, multinomial_outcome_code,
  retained_fit_layout,
};
use crate::{
  EstimationProblem, StatsError,
  distributions::chi_square_tail,
  matrix::{covariance_difference_quadratic, multiply_vector, sandwich},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultinomialIiaTest {
  pub excluded_category: i64,
  pub full_count: usize,
  pub reduced_count: usize,
  pub base_outcome: i64,
  pub reduced_categories: Vec<i64>,
  pub parameter_names: Vec<String>,
  pub full_coefficients: Vec<f64>,
  pub reduced_coefficients: Vec<f64>,
  pub full_covariance: Vec<Vec<f64>>,
  pub reduced_covariance: Vec<Vec<f64>>,
  pub covariance_difference: Vec<Vec<f64>>,
  pub minimum_scaled_pivot: f64,
  pub statistic: f64,
  pub degrees_of_freedom: usize,
  pub p_value: f64,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

/// Classical Hausman–McFadden comparison for a single excluded outcome.
/// Both fits are model-based; the unrestricted coefficients and covariance
/// are transformed to the base used by the reduced choice set.
pub fn multinomial_iia_test(
  problem: &EstimationProblem,
  full: &MultinomialLogitResult,
  excluded_category: i64,
) -> Result<MultinomialIiaTest, StatsError> {
  let (k, nonbase) = retained_fit_layout(problem, full)?;
  if problem.predictor_names.is_empty() || full.category_levels.len() < 3 {
    return Err(invalid(
      "IIA testing requires a predictor and at least three fitted categories",
    ));
  }
  if full
    .category_levels
    .binary_search(&excluded_category)
    .is_err()
  {
    return Err(invalid(
      "excluded outcome is absent from the retained categories",
    ));
  }
  let base_outcome = if full.base_outcome == excluded_category {
    *full
      .category_levels
      .iter()
      .find(|&&code| code != excluded_category)
      .unwrap()
  } else {
    full.base_outcome
  };
  let mut outcomes = Vec::new();
  let mut design = Vec::new();
  let mut counts = vec![0; full.category_levels.len()];
  for (&outcome, row) in problem.response.iter().zip(&problem.design_matrix) {
    let code = multinomial_outcome_code(outcome)?;
    let position = full
      .category_levels
      .binary_search(&code)
      .map_err(|_| invalid("retained outcomes do not match the fitted categories"))?;
    counts[position] += 1;
    if code != excluded_category {
      outcomes.push(outcome);
      design.push(row.clone());
    }
  }
  if counts != full.category_counts || problem.sample != full.sample {
    return Err(invalid("retained sample does not match the full fit"));
  }
  let reduced_problem = EstimationProblem::new(
    &problem.outcome,
    problem.predictor_names.clone(),
    outcomes,
    design,
  )?
  .with_intercept(problem.include_intercept)
  .with_intercept_name(problem.intercept_name.clone());
  let reduced = fit_multinomial_logit(
    &reduced_problem,
    &MultinomialOptions {
      base_outcome: Some(base_outcome),
      ..Default::default()
    },
  )?;
  let block = |code| {
    nonbase
      .iter()
      .position(|&i| full.category_levels[i] == code)
  };
  let alignment = reduced
    .coefficients
    .chunks_exact(k)
    .flat_map(|terms| {
      let category = block(terms[0].category);
      let base = block(base_outcome);
      (0..k).map(move |term| {
        let mut row = vec![0.0; full.coefficients.len()];
        if let Some(index) = category {
          row[index * k + term] = 1.0;
        }
        if let Some(index) = base {
          row[index * k + term] -= 1.0;
        }
        row
      })
    })
    .collect::<Vec<_>>();
  let full_values = full
    .coefficients
    .iter()
    .map(|term| term.estimate.value)
    .collect::<Vec<_>>();
  let full_coefficients = multiply_vector(&alignment, &full_values)?;
  let full_covariance = sandwich(&alignment, &full.covariance)?;
  let reduced_coefficients = reduced
    .coefficients
    .iter()
    .map(|term| term.estimate.value)
    .collect::<Vec<_>>();
  let difference = reduced_coefficients
    .iter()
    .zip(&full_coefficients)
    .map(|(a, b)| a - b)
    .collect::<Vec<_>>();
  let (covariance_difference, statistic, minimum_scaled_pivot) = covariance_difference_quadratic(
    &difference,
    &reduced.covariance,
    &full_covariance,
    invalid,
    "reduced minus full covariance is not safely positive definite",
  )?;
  let degrees_of_freedom = difference.len();
  let p_value = chi_square_tail(statistic, degrees_of_freedom);
  if !p_value.is_finite() {
    return Err(invalid("nonfinite IIA chi-square probability"));
  }
  Ok(MultinomialIiaTest {
    excluded_category,
    full_count: full.observation_count,
    reduced_count: reduced.observation_count,
    base_outcome,
    reduced_categories: reduced.category_levels,
    parameter_names: reduced
      .coefficients
      .iter()
      .map(|term| format!("{}:{}", term.category, term.estimate.name))
      .collect(),
    full_coefficients,
    reduced_coefficients,
    full_covariance,
    reduced_covariance: reduced.covariance,
    covariance_difference,
    minimum_scaled_pivot,
    statistic,
    degrees_of_freedom,
    p_value,
  })
}
