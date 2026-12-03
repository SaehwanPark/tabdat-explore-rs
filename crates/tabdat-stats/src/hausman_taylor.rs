use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
  CoefficientEstimate, CovarianceMatrix, CovarianceType, EstimationProblem, EstimationSample,
  InstrumentalVariablesProblem, IvOptions, SarganResult, StatsError, fit_least_squares,
  fit_two_stage_least_squares, normal_cdf, sargan_test,
};

/// The timing and unit-effect assumptions of a Hausman–Taylor regressor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HausmanTaylorRole {
  pub name: String,
  pub varies_within_unit: bool,
  pub correlated_with_unit_effect: bool,
}

/// Feasible Hausman–Taylor 2SLS on a balanced one-way error-components model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HausmanTaylorResult {
  pub sample: EstimationSample,
  pub group_count: usize,
  pub group_size: usize,
  pub predictor_roles: Vec<HausmanTaylorRole>,
  pub coefficients: Vec<CoefficientEstimate>,
  pub covariance: CovarianceMatrix,
  pub residual_df: usize,
  pub instrument_names: Vec<String>,
  pub sigma_e_squared: f64,
  pub raw_sigma_u_squared: f64,
  pub sigma_u_squared: f64,
  pub theta: f64,
  pub fitted_level: Vec<f64>,
  pub residual_level: Vec<f64>,
  pub fitted_transformed: Vec<f64>,
  pub residual_transformed: Vec<f64>,
  pub overidentification: Option<SarganResult>,
}

fn design_error(message: &str) -> StatsError {
  StatsError::DimensionMismatch(message.into())
}

/// The sample must supply one group key per retained observation and a common
/// group size. Callers that track time keys also validate common periods.
pub fn fit_hausman_taylor(
  problem: &EstimationProblem,
  correlated_predictors: &[String],
) -> Result<HausmanTaylorResult, StatsError> {
  problem.validate()?;
  if problem.weights.is_some() || !problem.include_intercept {
    return Err(design_error(
      "Hausman–Taylor requires an unweighted model with an intercept",
    ));
  }
  let sample = problem
    .sample
    .as_ref()
    .ok_or_else(|| design_error("Hausman–Taylor requires a panel sample"))?;
  let keys = sample
    .cluster_groups
    .as_ref()
    .ok_or_else(|| design_error("Hausman–Taylor requires panel unit keys"))?;
  let y = &problem.response;
  let x = &problem.design_matrix;
  let names = &problem.predictor_names;
  let mut groups = BTreeMap::<&str, Vec<usize>>::new();
  for (index, key) in keys.iter().enumerate() {
    groups.entry(key).or_default().push(index);
  }
  let group_count = groups.len();
  let group_size = groups.values().next().map_or(0, Vec::len);
  if group_count < 2 || group_size < 2 || groups.values().any(|rows| rows.len() != group_size) {
    return Err(design_error(
      "Hausman–Taylor requires at least two units with the same number of at least two observations",
    ));
  }
  let correlated = correlated_predictors
    .iter()
    .map(String::as_str)
    .collect::<BTreeSet<_>>();
  if correlated.len() != correlated_predictors.len()
    || correlated
      .iter()
      .any(|name| !names.iter().any(|candidate| candidate == name))
  {
    return Err(design_error(
      "correlated() requires distinct predictors in the model",
    ));
  }
  let predictor_roles = names
    .iter()
    .enumerate()
    .map(|(column, name)| HausmanTaylorRole {
      name: name.clone(),
      varies_within_unit: groups.values().any(|rows| {
        let first = x[rows[0]][column];
        rows.iter().skip(1).any(|&row| x[row][column] != first)
      }),
      correlated_with_unit_effect: correlated.contains(name.as_str()),
    })
    .collect::<Vec<_>>();
  let select = |varying, correlated: Option<bool>| {
    predictor_roles
      .iter()
      .enumerate()
      .filter_map(move |(column, role)| {
        (role.varies_within_unit == varying
          && correlated.is_none_or(|value| role.correlated_with_unit_effect == value))
        .then_some(column)
      })
      .collect::<Vec<_>>()
  };
  let varying = select(true, None);
  let varying_exogenous = select(true, Some(false));
  let invariant_exogenous = select(false, Some(false));
  let invariant_correlated = select(false, Some(true));
  if varying.is_empty() {
    return Err(design_error(
      "Hausman–Taylor requires a predictor that varies within units",
    ));
  }
  if invariant_correlated.len() > varying_exogenous.len() {
    return Err(design_error(
      "each correlated time-invariant predictor requires a time-varying uncorrelated predictor",
    ));
  }
  let selected_names = |columns: &[usize]| {
    columns
      .iter()
      .map(|&column| names[column].clone())
      .collect()
  };
  let select_columns = |matrix: &[Vec<f64>], columns: &[usize]| -> Vec<Vec<f64>> {
    matrix
      .iter()
      .map(|row| columns.iter().map(|&column| row[column]).collect())
      .collect()
  };
  let mut mean_index = vec![0; y.len()];
  let mut means = Vec::with_capacity(group_count);
  let mut mean_y = Vec::with_capacity(group_count);
  let periods = group_size as f64;
  for rows in groups.values() {
    let mut averages = vec![0.0; names.len()];
    let mut outcome_mean = 0.0;
    for &row in rows {
      mean_index[row] = means.len();
      outcome_mean += y[row] / periods;
      for (average, value) in averages.iter_mut().zip(&x[row]) {
        *average += value / periods;
      }
    }
    means.push(averages);
    mean_y.push(outcome_mean);
  }
  let within = x
    .iter()
    .zip(&mean_index)
    .map(|(row, &group)| {
      varying
        .iter()
        .map(|&column| row[column] - means[group][column])
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let within_y = y
    .iter()
    .zip(&mean_index)
    .map(|(value, &group)| value - mean_y[group])
    .collect();
  let pilot = fit_least_squares(
    &EstimationProblem::new(
      &problem.outcome,
      selected_names(&varying),
      within_y,
      within.clone(),
    )?
    .with_intercept(false),
  )?;
  let sigma_e_squared = residual_sum_squares(&pilot.residuals) / (y.len() - group_count) as f64;
  let unit_target = mean_y
    .iter()
    .zip(&means)
    .map(|(outcome, mean)| {
      outcome
        - varying
          .iter()
          .zip(&pilot.coefficients)
          .map(|(&column, beta)| mean[column] * beta.value)
          .sum::<f64>()
    })
    .collect::<Vec<_>>();
  let component_response = mean_index
    .iter()
    .map(|&group| unit_target[group])
    .collect::<Vec<_>>();
  let component_exogenous = select_columns(x, &invariant_exogenous);
  let component_fit = if invariant_correlated.is_empty() {
    fit_least_squares(&EstimationProblem::new(
      &problem.outcome,
      selected_names(&invariant_exogenous),
      component_response,
      component_exogenous,
    )?)?
  } else {
    fit_two_stage_least_squares(
      &InstrumentalVariablesProblem {
        outcome: problem.outcome.clone(),
        exogenous_names: selected_names(&invariant_exogenous),
        endogenous_names: selected_names(&invariant_correlated),
        instrument_names: selected_names(&varying_exogenous),
        exogenous: component_exogenous,
        endogenous: select_columns(x, &invariant_correlated),
        instruments: select_columns(x, &varying_exogenous),
        response: component_response,
        include_intercept: true,
        sample: None,
      },
      &IvOptions::default(),
    )?
    .regression
  };
  let sigma_group = residual_sum_squares(&component_fit.residuals) / group_count as f64;
  if !sigma_group.is_finite() || !sigma_e_squared.is_finite() || sigma_e_squared <= 0.0 {
    return Err(design_error(
      "Hausman–Taylor variance components are undefined",
    ));
  }
  let raw_sigma_u_squared = (sigma_group - sigma_e_squared) / periods;
  let sigma_u_squared = raw_sigma_u_squared.max(0.0);
  let intercept_scale = (sigma_e_squared / (sigma_e_squared + periods * sigma_u_squared)).sqrt();
  if !intercept_scale.is_finite() || intercept_scale <= 0.0 {
    return Err(design_error(
      "Hausman–Taylor quasi-demeaning is numerically singular",
    ));
  }
  let theta = 1.0 - intercept_scale;
  let transformed_y = y
    .iter()
    .zip(&mean_index)
    .map(|(value, &index)| value - theta * mean_y[index])
    .collect();
  let transformed_x = x
    .iter()
    .zip(&mean_index)
    .map(|(row, &index)| {
      row
        .iter()
        .zip(&means[index])
        .map(|(value, average)| value - theta * average)
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let instrumented = (0..names.len())
    .filter(|index| !invariant_exogenous.contains(index))
    .collect::<Vec<_>>();
  let instrument_names = varying
    .iter()
    .map(|&column| format!("within:{}", names[column]))
    .chain(
      varying_exogenous
        .iter()
        .map(|&column| format!("mean:{}", names[column])),
    )
    .collect::<Vec<_>>();
  let mut instrument_rows = within;
  for (instruments, &group) in instrument_rows.iter_mut().zip(&mean_index) {
    instruments.extend(varying_exogenous.iter().map(|&column| means[group][column]));
  }
  let final_problem = InstrumentalVariablesProblem {
    outcome: problem.outcome.clone(),
    exogenous_names: selected_names(&invariant_exogenous),
    endogenous_names: selected_names(&instrumented),
    instrument_names,
    exogenous: select_columns(&transformed_x, &invariant_exogenous),
    endogenous: select_columns(&transformed_x, &instrumented),
    instruments: instrument_rows,
    response: transformed_y,
    include_intercept: true,
    sample: Some(sample.clone()),
  };
  let fit = fit_two_stage_least_squares(&final_problem, &IvOptions::default())?.regression;
  let overidentification = (final_problem.instrument_names.len()
    > final_problem.endogenous_names.len())
  .then(|| sargan_test(&final_problem, &fit.residuals))
  .transpose()?;
  let instrument_names = std::iter::once("intercept".to_owned())
    .chain(final_problem.exogenous_names)
    .chain(final_problem.instrument_names)
    .collect();
  let mut order = vec![0; names.len() + 1];
  for (position, &index) in invariant_exogenous.iter().chain(&instrumented).enumerate() {
    order[index + 1] = position + 1;
  }
  let scale = |position| {
    if position == 0 {
      intercept_scale.recip()
    } else {
      1.0
    }
  };
  let ordered_names = order
    .iter()
    .map(|&index| fit.parameter_names[index].clone())
    .collect::<Vec<_>>();
  let matrix = order
    .iter()
    .map(|&row| {
      order
        .iter()
        .map(|&column| fit.covariance.matrix[row][column] * scale(row) * scale(column))
        .collect()
    })
    .collect();
  let covariance = CovarianceMatrix::new(ordered_names, CovarianceType::NonRobust, matrix)?;
  let coefficients = order
    .iter()
    .enumerate()
    .map(|(position, &index)| {
      let estimate = fit.coefficients[index].value * scale(index);
      let se = covariance.matrix[position][position].sqrt();
      let p = (se > 0.0).then(|| 2.0 * normal_cdf(-(estimate / se).abs()));
      CoefficientEstimate::new(&fit.parameter_names[index], estimate, Some(se), p)
    })
    .collect::<Vec<_>>();
  let fitted_level = x
    .iter()
    .map(|row| {
      coefficients[0].value
        + row
          .iter()
          .zip(&coefficients[1..])
          .map(|(value, term)| value * term.value)
          .sum::<f64>()
    })
    .collect::<Vec<_>>();
  let residual_level = y
    .iter()
    .zip(&fitted_level)
    .map(|(actual, fitted)| actual - fitted)
    .collect();
  Ok(HausmanTaylorResult {
    sample: sample.clone(),
    group_count,
    group_size,
    predictor_roles,
    coefficients,
    covariance,
    residual_df: fit.fit_statistics.degrees_of_freedom,
    instrument_names,
    sigma_e_squared,
    raw_sigma_u_squared,
    sigma_u_squared,
    theta,
    fitted_level,
    residual_level,
    fitted_transformed: fit.fitted_values,
    residual_transformed: fit.residuals,
    overidentification,
  })
}

fn residual_sum_squares(residuals: &[f64]) -> f64 {
  residuals.iter().map(|residual| residual * residual).sum()
}
