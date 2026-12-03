//! Difference-GMM kernel for dynamic-panel first-difference equations.
//!
//! The caller supplies already constructed equations and instruments. This
//! module owns only the numerical stages: the first-step `Z'HZ` metric, the
//! optional two-step moment metric, and model-based/CR0-Windmeijer covariance.

#![allow(clippy::needless_range_loop)]

use serde::{Deserialize, Serialize};

use crate::StatsError;
use crate::cluster_gmm::spd_inverse;
use crate::distributions::{chi_square_tail, normal_cdf};
use crate::matrix::{multiply, multiply_vector, sandwich, transpose};

#[derive(Debug, Clone, PartialEq)]
pub struct DifferenceGmmBlock {
  pub periods: Vec<i64>,
  pub response: Vec<f64>,
  pub predictors: Vec<Vec<f64>>,
  pub instruments: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemGmmBlock {
  pub differences: DifferenceGmmBlock,
  pub levels: DifferenceGmmBlock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmFit {
  pub coefficients: Vec<f64>,
  pub covariance: Vec<Vec<f64>>,
  pub fitted_values: Vec<Vec<f64>>,
  pub residuals: Vec<Vec<f64>>,
  pub one_step_coefficients: Vec<f64>,
  pub overidentification: Option<DifferenceGmmOverid>,
  #[serde(default)]
  pub serial_correlation: Vec<DifferenceGmmSerialTest>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmOverid {
  pub statistic: f64,
  pub degrees_of_freedom: usize,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmSerialTest {
  pub order: usize,
  pub pairs: usize,
  pub statistic: Option<f64>,
  pub p_value: Option<f64>,
}

fn invalid(message: impl Into<String>) -> StatsError {
  StatsError::InvalidEstimation(format!("difference GMM: {}", message.into()))
}

fn failed(message: impl Into<String>) -> StatsError {
  StatsError::EstimationFailed(format!("difference GMM: {}", message.into()))
}

fn add_outer(target: &mut [Vec<f64>], left: &[f64], right: &[f64], multiplier: f64) {
  for i in 0..left.len() {
    for j in 0..right.len() {
      target[i][j] += multiplier * left[i] * right[j];
    }
  }
}

fn add_symmetric_outer(target: &mut [Vec<f64>], vector: &[f64], multiplier: f64) {
  add_outer(target, vector, vector, multiplier);
}

fn add_cross(target: &mut [Vec<f64>], left: &[f64], right: &[f64], multiplier: f64) {
  add_outer(target, left, right, multiplier);
}

fn validate_and_dimensions(
  blocks: &[DifferenceGmmBlock],
) -> Result<(usize, usize, usize), StatsError> {
  if blocks.is_empty() {
    return Err(StatsError::EmptySample);
  }
  let first = &blocks[0];
  let p = first.predictors.first().map_or(0, Vec::len);
  let q = first.instruments.first().map_or(0, Vec::len);
  if p == 0 || q == 0 {
    return Err(invalid("each equation requires predictors and instruments"));
  }
  let mut observations = 0usize;
  for (block_index, block) in blocks.iter().enumerate() {
    let n = block.periods.len();
    if n == 0
      || block.response.len() != n
      || block.predictors.len() != n
      || block.instruments.len() != n
    {
      return Err(invalid(format!(
        "block {block_index} has inconsistent equation lengths"
      )));
    }
    if block.periods.windows(2).any(|pair| pair[0] >= pair[1]) {
      return Err(invalid(format!(
        "block {block_index} periods must be strictly increasing"
      )));
    }
    for row in &block.predictors {
      if row.len() != p {
        return Err(StatsError::DimensionMismatch(format!(
          "block {block_index} predictor width differs across equations"
        )));
      }
    }
    for row in &block.instruments {
      if row.len() != q {
        return Err(StatsError::DimensionMismatch(format!(
          "block {block_index} instrument width differs across equations"
        )));
      }
    }
    if block
      .response
      .iter()
      .chain(block.predictors.iter().flatten())
      .chain(block.instruments.iter().flatten())
      .any(|value| !value.is_finite())
    {
      return Err(StatsError::NonFiniteValue(format!(
        "block {block_index} contains a non-finite equation value"
      )));
    }
    observations = observations
      .checked_add(n)
      .ok_or_else(|| invalid("equation count overflowed"))?;
  }
  if observations <= p {
    return Err(StatsError::InsufficientObservations(
      "difference GMM requires more equations than coefficients".into(),
    ));
  }
  if q < p {
    return Err(StatsError::Underidentified {
      endogenous_regressors: p,
      excluded_instruments: q,
    });
  }
  Ok((observations, p, q))
}

struct SystemPreparation {
  blocks: Vec<DifferenceGmmBlock>,
  difference_lengths: Vec<usize>,
  observations: usize,
  p: usize,
  q: usize,
}

#[derive(Clone, Copy)]
struct FitDimensions {
  observations: usize,
  p: usize,
  q: usize,
}

#[derive(Clone, Copy)]
struct FitOptions {
  two_step: bool,
  robust: bool,
  system: bool,
}

fn validate_system_partition(
  partition: &DifferenceGmmBlock,
  unit: usize,
  label: &str,
  p: &mut Option<usize>,
  q: &mut Option<usize>,
) -> Result<usize, StatsError> {
  let n = partition.periods.len();
  if n == 0 {
    if !partition.response.is_empty()
      || !partition.predictors.is_empty()
      || !partition.instruments.is_empty()
    {
      return Err(invalid(format!(
        "system GMM unit {unit} {label} partition is partially empty"
      )));
    }
    return Ok(0);
  }
  if partition.response.len() != n
    || partition.predictors.len() != n
    || partition.instruments.len() != n
  {
    return Err(invalid(format!(
      "system GMM unit {unit} {label} partition has inconsistent equation lengths"
    )));
  }
  if partition.periods.windows(2).any(|pair| pair[0] >= pair[1]) {
    return Err(invalid(format!(
      "system GMM unit {unit} {label} periods must be strictly increasing"
    )));
  }
  let partition_p = partition.predictors[0].len();
  let partition_q = partition.instruments[0].len();
  if p.is_some_and(|value| value != partition_p) {
    return Err(StatsError::DimensionMismatch(format!(
      "system GMM unit {unit} {label} predictor width differs across partitions"
    )));
  }
  if q.is_some_and(|value| value != partition_q) {
    return Err(StatsError::DimensionMismatch(format!(
      "system GMM unit {unit} {label} instrument width differs across partitions"
    )));
  }
  *p = Some(partition_p);
  *q = Some(partition_q);
  for row in &partition.predictors {
    if row.len() != partition_p {
      return Err(StatsError::DimensionMismatch(format!(
        "system GMM unit {unit} {label} predictor width is inconsistent"
      )));
    }
  }
  for row in &partition.instruments {
    if row.len() != partition_q {
      return Err(StatsError::DimensionMismatch(format!(
        "system GMM unit {unit} {label} instrument width is inconsistent"
      )));
    }
  }
  if partition
    .response
    .iter()
    .chain(partition.predictors.iter().flatten())
    .chain(partition.instruments.iter().flatten())
    .any(|value| !value.is_finite())
  {
    return Err(StatsError::NonFiniteValue(format!(
      "system GMM unit {unit} {label} partition contains a non-finite value"
    )));
  }
  Ok(n)
}

fn prepare_system_blocks(blocks: &[SystemGmmBlock]) -> Result<SystemPreparation, StatsError> {
  if blocks.is_empty() {
    return Err(StatsError::EmptySample);
  }
  let mut p = None;
  let mut q = None;
  let mut difference_observations = 0usize;
  let mut level_observations = 0usize;
  let mut prepared = Vec::with_capacity(blocks.len());
  let mut difference_lengths = Vec::with_capacity(blocks.len());
  for (unit, system_block) in blocks.iter().enumerate() {
    let difference_length = validate_system_partition(
      &system_block.differences,
      unit,
      "difference",
      &mut p,
      &mut q,
    )?;
    let level_length =
      validate_system_partition(&system_block.levels, unit, "level", &mut p, &mut q)?;
    difference_observations = difference_observations
      .checked_add(difference_length)
      .ok_or_else(|| invalid("system GMM difference equation count overflowed"))?;
    level_observations = level_observations
      .checked_add(level_length)
      .ok_or_else(|| invalid("system GMM level equation count overflowed"))?;
    let mut merged = DifferenceGmmBlock {
      periods: system_block.differences.periods.clone(),
      response: system_block.differences.response.clone(),
      predictors: system_block.differences.predictors.clone(),
      instruments: system_block.differences.instruments.clone(),
    };
    merged
      .periods
      .extend(system_block.levels.periods.iter().copied());
    merged
      .response
      .extend(system_block.levels.response.iter().copied());
    merged
      .predictors
      .extend(system_block.levels.predictors.iter().cloned());
    merged
      .instruments
      .extend(system_block.levels.instruments.iter().cloned());
    prepared.push(merged);
    difference_lengths.push(difference_length);
  }
  let Some(p) = p else {
    return Err(invalid("system GMM requires predictors and instruments"));
  };
  let Some(q) = q else {
    return Err(invalid("system GMM requires predictors and instruments"));
  };
  if p == 0 || q == 0 {
    return Err(invalid("system GMM requires predictors and instruments"));
  }
  if difference_observations == 0 || level_observations == 0 {
    return Err(invalid(
      "system GMM requires both difference and level equations",
    ));
  }
  let observations = difference_observations
    .checked_add(level_observations)
    .ok_or_else(|| invalid("system GMM equation count overflowed"))?;
  if observations <= p {
    return Err(StatsError::InsufficientObservations(
      "system GMM requires more equations than coefficients".into(),
    ));
  }
  if q < p {
    return Err(StatsError::Underidentified {
      endogenous_regressors: p,
      excluded_instruments: q,
    });
  }
  Ok(SystemPreparation {
    blocks: prepared,
    difference_lengths,
    observations,
    p,
    q,
  })
}

fn cross_product(blocks: &[DifferenceGmmBlock], p: usize, q: usize) -> (Vec<Vec<f64>>, Vec<f64>) {
  let mut cross = vec![vec![0.0; p]; q];
  let mut response = vec![0.0; q];
  for block in blocks {
    for row in 0..block.response.len() {
      for instrument in 0..q {
        response[instrument] += block.instruments[row][instrument] * block.response[row];
        for predictor in 0..p {
          cross[instrument][predictor] +=
            block.instruments[row][instrument] * block.predictors[row][predictor];
        }
      }
    }
  }
  (cross, response)
}

/// Build `Z'HZ` without materializing the block-tridiagonal H matrix.
fn h_weighted_instruments(
  blocks: &[DifferenceGmmBlock],
  difference_lengths: &[usize],
  q: usize,
) -> Vec<Vec<f64>> {
  let mut weighted = vec![vec![0.0; q]; q];
  for (block, &difference_length) in blocks.iter().zip(difference_lengths) {
    for row in 0..block.instruments.len() {
      let diagonal = if row < difference_length { 2.0 } else { 1.0 };
      add_symmetric_outer(&mut weighted, &block.instruments[row], diagonal);
      if row + 1 < difference_length
        && block.periods[row].checked_add(1) == Some(block.periods[row + 1])
      {
        add_cross(
          &mut weighted,
          &block.instruments[row],
          &block.instruments[row + 1],
          -1.0,
        );
        add_cross(
          &mut weighted,
          &block.instruments[row + 1],
          &block.instruments[row],
          -1.0,
        );
      }
    }
  }
  weighted
}

fn fitted_and_residuals(
  blocks: &[DifferenceGmmBlock],
  coefficients: &[f64],
) -> Result<BlockValues, StatsError> {
  let mut fitted = Vec::with_capacity(blocks.len());
  let mut residuals = Vec::with_capacity(blocks.len());
  for block in blocks {
    let mut block_fitted = Vec::with_capacity(block.response.len());
    let mut block_residuals = Vec::with_capacity(block.response.len());
    for (response, predictors) in block.response.iter().zip(&block.predictors) {
      let value = predictors
        .iter()
        .zip(coefficients)
        .map(|(x, beta)| x * beta)
        .sum::<f64>();
      let residual = response - value;
      if !value.is_finite() || !residual.is_finite() {
        return Err(failed("fitted value or residual is non-finite"));
      }
      block_fitted.push(value);
      block_residuals.push(residual);
    }
    fitted.push(block_fitted);
    residuals.push(block_residuals);
  }
  Ok((fitted, residuals))
}

struct UnitMoments {
  moment: Vec<f64>,
  cross: Vec<Vec<f64>>,
}

type BlockValues = (Vec<Vec<f64>>, Vec<Vec<f64>>);

fn unit_moments(
  blocks: &[DifferenceGmmBlock],
  residuals: &[Vec<f64>],
  p: usize,
  q: usize,
) -> Result<(Vec<Vec<f64>>, Vec<UnitMoments>), StatsError> {
  let mut total = vec![vec![0.0; q]; q];
  let mut all = Vec::with_capacity(blocks.len());
  for (block, block_residuals) in blocks.iter().zip(residuals) {
    let mut moment = vec![0.0; q];
    let mut cross = vec![vec![0.0; p]; q];
    for row in 0..block.response.len() {
      for instrument in 0..q {
        moment[instrument] += block.instruments[row][instrument] * block_residuals[row];
        for predictor in 0..p {
          cross[instrument][predictor] +=
            block.instruments[row][instrument] * block.predictors[row][predictor];
        }
      }
    }
    if moment
      .iter()
      .chain(cross.iter().flatten())
      .any(|value| !value.is_finite())
    {
      return Err(failed("unit moment is non-finite"));
    }
    add_symmetric_outer(&mut total, &moment, 1.0);
    all.push(UnitMoments { moment, cross });
  }
  Ok((total, all))
}

fn global_moment(blocks: &[DifferenceGmmBlock], residuals: &[Vec<f64>], q: usize) -> Vec<f64> {
  let mut moment = vec![0.0; q];
  for (block, block_residuals) in blocks.iter().zip(residuals) {
    for row in 0..block.response.len() {
      for instrument in 0..q {
        moment[instrument] += block.instruments[row][instrument] * block_residuals[row];
      }
    }
  }
  moment
}

fn serial_correlation_tests(
  blocks: &[DifferenceGmmBlock],
  residuals: &[Vec<f64>],
  difference_lengths: &[usize],
  influence: &[Vec<f64>],
  covariance: &[Vec<f64>],
) -> Vec<DifferenceGmmSerialTest> {
  [1usize, 2]
    .into_iter()
    .map(|order| {
      serial_correlation_test(
        order,
        blocks,
        residuals,
        difference_lengths,
        influence,
        covariance,
      )
    })
    .collect()
}

fn serial_correlation_test(
  order: usize,
  blocks: &[DifferenceGmmBlock],
  residuals: &[Vec<f64>],
  difference_lengths: &[usize],
  influence: &[Vec<f64>],
  covariance: &[Vec<f64>],
) -> DifferenceGmmSerialTest {
  let p = covariance.len();
  let q = influence.first().map_or(0, Vec::len);
  let unavailable = |pairs| DifferenceGmmSerialTest {
    order,
    pairs,
    statistic: None,
    p_value: None,
  };
  let mut pairs = 0usize;
  let mut numerator = 0.0;
  let mut eve = 0.0;
  let mut zve = vec![0.0; q];
  let mut ex = vec![0.0; p];
  for (block_index, (block, &difference_length)) in
    blocks.iter().zip(difference_lengths).enumerate()
  {
    let mut unit_cross = 0.0;
    let mut unit_moment = vec![0.0; q];
    for (row, ((predictors, instruments), &residual)) in block
      .predictors
      .iter()
      .zip(&block.instruments)
      .zip(&residuals[block_index])
      .enumerate()
    {
      let lagged = (row < difference_length)
        .then(|| block.periods[row].checked_sub(order as i64))
        .flatten()
        .and_then(|period| {
          block.periods[..difference_length]
            .binary_search(&period)
            .ok()
        });
      if let Some(lag_row) = lagged {
        let lagged_residual = residuals[block_index][lag_row];
        unit_cross += residual * lagged_residual;
        pairs += 1;
        for (predictor, value) in ex.iter_mut().zip(predictors) {
          *predictor += value * lagged_residual;
        }
      }
      for (moment, &instrument) in unit_moment.iter_mut().zip(instruments) {
        *moment += instrument * residual;
      }
    }
    numerator += unit_cross;
    eve += unit_cross * unit_cross;
    for instrument in 0..q {
      zve[instrument] += unit_moment[instrument] * unit_cross;
    }
  }
  if pairs == 0
    || !numerator.is_finite()
    || !eve.is_finite()
    || ex.iter().any(|value| !value.is_finite())
    || zve.iter().any(|value| !value.is_finite())
  {
    return unavailable(pairs);
  }

  let influence_zve = match multiply_vector(influence, &zve) {
    Ok(value) => value,
    Err(_) => return unavailable(pairs),
  };
  let cross_term = ex
    .iter()
    .zip(influence_zve)
    .map(|(left, right)| left * right)
    .sum::<f64>();
  let covariance_ex = match multiply_vector(covariance, &ex) {
    Ok(value) => value,
    Err(_) => return unavailable(pairs),
  };
  let variance_term = ex
    .iter()
    .zip(covariance_ex)
    .map(|(left, right)| left * right)
    .sum::<f64>();
  let denominator = eve - 2.0 * cross_term + variance_term;
  let statistic = (denominator.is_finite() && denominator > 0.0)
    .then(|| numerator / denominator.sqrt())
    .filter(|value| value.is_finite());
  let p_value = statistic
    .map(|value| 2.0 * normal_cdf(-value.abs()))
    .filter(|value| value.is_finite());
  DifferenceGmmSerialTest {
    order,
    pairs,
    statistic,
    p_value,
  }
}

fn solve_h_quadratic(
  periods: &[i64],
  residuals: &[f64],
  difference_length: usize,
) -> Result<f64, StatsError> {
  let n = periods.len();
  let mut upper = vec![0.0; n];
  let mut transformed = vec![0.0; n];
  for row in 0..n {
    let lower = if row > 0
      && row < difference_length
      && row - 1 < difference_length
      && periods[row - 1].checked_add(1) == Some(periods[row])
    {
      -1.0
    } else {
      0.0
    };
    let above =
      if row + 1 < difference_length && periods[row].checked_add(1) == Some(periods[row + 1]) {
        -1.0
      } else {
        0.0
      };
    let diagonal = if row < difference_length { 2.0 } else { 1.0 };
    let denominator: f64 = if row == 0 {
      diagonal
    } else {
      diagonal - lower * upper[row - 1]
    };
    if !denominator.is_finite() || denominator <= 0.0 {
      return Err(StatsError::SingularMatrix(
        "difference-GMM H factorization is not positive definite".into(),
      ));
    }
    upper[row] = above / denominator;
    transformed[row] = if row == 0 {
      residuals[row] / denominator
    } else {
      (residuals[row] - lower * transformed[row - 1]) / denominator
    };
  }
  let mut solution = vec![0.0; n];
  for row in (0..n).rev() {
    solution[row] = if row + 1 == n {
      transformed[row]
    } else {
      transformed[row] - upper[row] * solution[row + 1]
    };
  }
  let value = residuals
    .iter()
    .zip(solution)
    .map(|(residual, value)| residual * value)
    .sum::<f64>();
  if !value.is_finite() || value < 0.0 {
    return Err(failed("H-weighted residual quadratic form is non-finite"));
  }
  Ok(value)
}

fn validate_covariance(covariance: &[Vec<f64>], label: &str) -> Result<(), StatsError> {
  let p = covariance.len();
  if covariance.iter().any(|row| row.len() != p)
    || covariance.iter().flatten().any(|value| !value.is_finite())
    || (0..p).any(|index| covariance[index][index] <= 0.0)
  {
    return Err(failed(format!(
      "{label} covariance is non-finite or non-positive"
    )));
  }
  Ok(())
}

fn quadratic(moment: &[f64], weight: &[Vec<f64>]) -> Result<f64, StatsError> {
  let weighted = multiply_vector(weight, moment)?;
  let value = moment
    .iter()
    .zip(weighted)
    .map(|(left, right)| left * right)
    .sum::<f64>();
  if !value.is_finite() || value < 0.0 {
    return Err(failed("moment quadratic form is non-finite or negative"));
  }
  Ok(value)
}

fn result_overid(
  statistic: f64,
  degrees_of_freedom: usize,
) -> Result<DifferenceGmmOverid, StatsError> {
  let p_value = chi_square_tail(statistic, degrees_of_freedom);
  if !p_value.is_finite() {
    return Err(failed("overidentification probability is non-finite"));
  }
  Ok(DifferenceGmmOverid {
    statistic,
    degrees_of_freedom,
    p_value,
  })
}

/// Fit a one-step or two-step dynamic-panel difference-GMM system.
pub fn fit_difference_gmm(
  blocks: &[DifferenceGmmBlock],
  two_step: bool,
  robust: bool,
) -> Result<DifferenceGmmFit, StatsError> {
  let (observations, p, q) = validate_and_dimensions(blocks)?;
  let difference_lengths = blocks
    .iter()
    .map(|block| block.periods.len())
    .collect::<Vec<_>>();
  fit_difference_core(
    blocks,
    &difference_lengths,
    FitDimensions { observations, p, q },
    FitOptions {
      two_step,
      robust,
      system: false,
    },
  )
}

/// Fit a system-GMM estimator with difference and level equations per unit.
pub fn fit_system_gmm(
  blocks: &[SystemGmmBlock],
  two_step: bool,
  robust: bool,
) -> Result<DifferenceGmmFit, StatsError> {
  let prepared = prepare_system_blocks(blocks)?;
  fit_difference_core(
    &prepared.blocks,
    &prepared.difference_lengths,
    FitDimensions {
      observations: prepared.observations,
      p: prepared.p,
      q: prepared.q,
    },
    FitOptions {
      two_step,
      robust,
      system: true,
    },
  )
}

fn fit_difference_core(
  blocks: &[DifferenceGmmBlock],
  difference_lengths: &[usize],
  dimensions: FitDimensions,
  options: FitOptions,
) -> Result<DifferenceGmmFit, StatsError> {
  let FitDimensions { observations, p, q } = dimensions;
  let FitOptions {
    two_step,
    robust,
    system,
  } = options;
  let (cross, response) = cross_product(blocks, p, q);
  let h_weighted = h_weighted_instruments(blocks, difference_lengths, q);
  let w1 = spd_inverse(&h_weighted, "difference-GMM first-step H metric")?;
  let cross_t = transpose(&cross)?;
  let cross_t_w1 = multiply(&cross_t, &w1)?;
  let b1 = spd_inverse(
    &multiply(&cross_t_w1, &cross)?,
    "difference-GMM first-step information",
  )?;
  let one_step_coefficients = multiply_vector(&b1, &multiply_vector(&cross_t_w1, &response)?)?;
  if one_step_coefficients.iter().any(|value| !value.is_finite()) {
    return Err(failed("one-step coefficients are non-finite"));
  }
  let (_, one_step_residuals) = fitted_and_residuals(blocks, &one_step_coefficients)?;
  let (s1, unit_data) = unit_moments(blocks, &one_step_residuals, p, q)?;
  let one_step_influence = multiply(&b1, &cross_t_w1)?;
  let v1_robust = sandwich(&one_step_influence, &s1)?;
  let sigma2 = if !two_step && !robust && !system {
    if observations <= p {
      return Err(StatsError::InsufficientObservations(
        "model-based one-step variance requires positive residual degrees of freedom".into(),
      ));
    }
    let h_quadratic = blocks
      .iter()
      .zip(&one_step_residuals)
      .zip(difference_lengths)
      .map(|((block, residuals), &difference_length)| {
        solve_h_quadratic(&block.periods, residuals, difference_length)
      })
      .try_fold(0.0_f64, |sum, value| Ok::<_, StatsError>(sum + value?))?;
    let sigma2 = h_quadratic / (observations - p) as f64;
    if !sigma2.is_finite() || sigma2 <= 0.0 {
      return Err(failed(
        "one-step model-based residual variance is non-positive",
      ));
    }
    Some(sigma2)
  } else {
    None
  };

  if !two_step {
    let first_covariance = if robust || system {
      v1_robust.clone()
    } else {
      let sigma2 = sigma2.ok_or_else(|| failed("one-step residual variance was not computed"))?;
      b1.iter()
        .map(|row| row.iter().map(|value| sigma2 * value).collect())
        .collect()
    };
    validate_covariance(&first_covariance, "one-step")?;
    let overidentification = if !system && !robust && q > p {
      let statistic = quadratic(&global_moment(blocks, &one_step_residuals, q), &w1)?;
      let sigma2 = sigma2.ok_or_else(|| failed("one-step residual variance was not computed"))?;
      Some(result_overid(statistic / sigma2, q - p)?)
    } else {
      None
    };
    let (fitted_values, residuals) = fitted_and_residuals(blocks, &one_step_coefficients)?;
    let serial_correlation = serial_correlation_tests(
      blocks,
      &residuals,
      difference_lengths,
      &one_step_influence,
      &first_covariance,
    );
    return Ok(DifferenceGmmFit {
      coefficients: one_step_coefficients.clone(),
      covariance: first_covariance,
      fitted_values,
      residuals,
      one_step_coefficients,
      overidentification,
      serial_correlation,
    });
  }

  let w2 = spd_inverse(&s1, "difference-GMM second-step moment covariance")?;
  let cross_t_w2 = multiply(&cross_t, &w2)?;
  let b2 = spd_inverse(
    &multiply(&cross_t_w2, &cross)?,
    "difference-GMM second-step information",
  )?;
  let two_step_coefficients = multiply_vector(&b2, &multiply_vector(&cross_t_w2, &response)?)?;
  if two_step_coefficients.iter().any(|value| !value.is_finite()) {
    return Err(failed("two-step coefficients are non-finite"));
  }
  let (_, two_step_residuals) = fitted_and_residuals(blocks, &two_step_coefficients)?;
  let overidentification = if q > p {
    let g2 = global_moment(blocks, &two_step_residuals, q);
    Some(result_overid(quadratic(&g2, &w2)?, q - p)?)
  } else {
    None
  };

  let covariance = if robust {
    let w2_g2 = multiply_vector(&w2, &global_moment(blocks, &two_step_residuals, q))?;
    let mut derivative = vec![vec![0.0; p]; p];
    for parameter in 0..p {
      let mut d_s = vec![vec![0.0; q]; q];
      for unit in 0..blocks.len() {
        let g = &unit_data[unit].moment;
        let column: Vec<_> = unit_data[unit]
          .cross
          .iter()
          .map(|row| row[parameter])
          .collect();
        add_outer(&mut d_s, &column, g, -1.0);
        add_outer(&mut d_s, g, &column, -1.0);
      }
      let weighted_derivative = multiply(&w2, &d_s)?;
      let projected = multiply_vector(&cross_t, &multiply_vector(&weighted_derivative, &w2_g2)?)?;
      let column = multiply_vector(&b2, &projected)?;
      for row in 0..p {
        derivative[row][parameter] = -column[row];
      }
    }
    let derivative_bread = multiply(&derivative, &b2)?;
    let derivative_bread_t = transpose(&derivative_bread)?;
    let derivative_v1 = sandwich(&derivative, &v1_robust)?;
    let mut covariance = b2.clone();
    for row in 0..p {
      for column in 0..p {
        covariance[row][column] += derivative_bread[row][column]
          + derivative_bread_t[row][column]
          + derivative_v1[row][column];
      }
    }
    covariance
  } else {
    b2.clone()
  };
  validate_covariance(&covariance, "two-step")?;
  let (fitted_values, residuals) = fitted_and_residuals(blocks, &two_step_coefficients)?;
  let two_step_influence = multiply(&b2, &cross_t_w2)?;
  let serial_correlation = serial_correlation_tests(
    blocks,
    &residuals,
    difference_lengths,
    &two_step_influence,
    &covariance,
  );
  Ok(DifferenceGmmFit {
    coefficients: two_step_coefficients,
    covariance,
    fitted_values,
    residuals,
    one_step_coefficients,
    overidentification,
    serial_correlation,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn synthetic_block(unit: usize, periods: std::ops::Range<i64>) -> DifferenceGmmBlock {
    let mut response = Vec::new();
    let mut predictors = Vec::new();
    let mut instruments = Vec::new();
    for period in periods.clone() {
      let t = period as f64;
      let x = 0.8 + 0.15 * unit as f64 + 0.2 * t;
      let residual = 0.1 * ((unit + period as usize) % 5) as f64 - 0.2;
      response.push(0.7 * x + residual);
      predictors.push(vec![x]);
      instruments.push(vec![
        1.0 + 0.2 * unit as f64 + 0.1 * t,
        0.4 + 0.3 * unit as f64 + 0.2 * t,
      ]);
    }
    DifferenceGmmBlock {
      periods: periods.collect(),
      response,
      predictors,
      instruments,
    }
  }

  fn synthetic_system() -> Vec<SystemGmmBlock> {
    (0..6)
      .map(|unit| SystemGmmBlock {
        differences: synthetic_block(unit, 1..5),
        levels: synthetic_block(unit, 5..7),
      })
      .collect()
  }

  #[test]
  fn system_gmm_keeps_partitions_and_uses_robust_first_step() {
    let blocks = synthetic_system();
    let model_flag = fit_system_gmm(&blocks, false, false).expect("system one-step fit");
    let robust_flag = fit_system_gmm(&blocks, false, true).expect("system robust one-step fit");
    assert_eq!(model_flag.coefficients, robust_flag.coefficients);
    assert_eq!(model_flag.covariance, robust_flag.covariance);
    assert!(model_flag.overidentification.is_none());
    assert_eq!(model_flag.fitted_values[0].len(), 6);
    assert_eq!(model_flag.residuals[0].len(), 6);
    assert_eq!(model_flag.serial_correlation[0].pairs, 18);
    assert_eq!(model_flag.serial_correlation[1].pairs, 12);
    assert!(
      model_flag
        .serial_correlation
        .iter()
        .all(|test| test.statistic.is_some() && test.p_value.is_some())
    );

    let two_step = fit_system_gmm(&blocks, true, false).expect("system two-step fit");
    assert_eq!(two_step.fitted_values[0].len(), 6);
    assert!(two_step.overidentification.is_some());
    assert!(two_step.coefficients.iter().all(|value| value.is_finite()));

    let empty = DifferenceGmmBlock {
      periods: Vec::new(),
      response: Vec::new(),
      predictors: Vec::new(),
      instruments: Vec::new(),
    };
    let mut unbalanced = synthetic_system();
    unbalanced[0].levels = empty.clone();
    unbalanced[1].differences = empty;
    let unbalanced_fit = fit_system_gmm(&unbalanced, false, false).expect("unbalanced system fit");
    assert_eq!(unbalanced_fit.fitted_values[0].len(), 4);
    assert_eq!(unbalanced_fit.fitted_values[1].len(), 2);
  }
}
