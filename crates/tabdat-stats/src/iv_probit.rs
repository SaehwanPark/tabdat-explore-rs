//! Joint Gaussian recursive probit with one continuous endogenous regressor
//! and one excluded instrument. In this just-identified case the two reduced
//! equations are unrestricted, so their independent maxima are the joint ML
//! solution whenever the first-stage exclusion coefficient is nonzero.

use crate::{
  BinaryCluster, BinaryModel, ControlFunctionCovariance, EstimationProblem, EstimationSample,
  InstrumentalVariablesProblem, LogitEstimate, StatsError,
  binary::{inference, probit_index_scores},
  control_function::{cluster_metadata, scaled_first_stage},
  fit_binary_probit,
  matrix::{joint_score_sandwich, sandwich},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IvProbitCovariance<'a> {
  Observed,
  Robust,
  Cluster(&'a str),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IvProbitTest {
  pub parameter: String,
  pub statistic: f64,
  pub degrees_of_freedom: usize,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IvProbitResult {
  pub outcome: String,
  pub exogenous: Vec<String>,
  pub endogenous: String,
  pub instrument: String,
  pub include_intercept: bool,
  pub sample: Option<EstimationSample>,
  pub observation_count: usize,
  pub event_count: usize,
  pub coefficients: Vec<LogitEstimate>,
  pub first_stage_coefficients: Vec<LogitEstimate>,
  pub log_sigma: LogitEstimate,
  pub atanh_rho: LogitEstimate,
  pub sigma: f64,
  pub rho: f64,
  pub first_stage_r_squared: Option<f64>,
  pub excluded_instrument_test: IvProbitTest,
  pub exogeneity_test: IvProbitTest,
  pub covariance_parameter_names: Vec<String>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub robust: bool,
  pub cluster: Option<BinaryCluster>,
  pub covariance_multiplier: f64,
  pub first_stage_log_likelihood: f64,
  pub conditional_log_likelihood: f64,
  pub log_likelihood: f64,
  pub brier_score: f64,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
  /// Conditional equation in unfactored columns [C, x, z].
  pub conditional_coefficients: Vec<LogitEstimate>,
  pub conditional_covariance: Vec<Vec<f64>>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.to_owned())
}

fn wald(coefficient: &LogitEstimate) -> Result<IvProbitTest, StatsError> {
  let statistic = coefficient.statistic.powi(2);
  if !statistic.is_finite() {
    return Err(invalid("unrepresentable Wald statistic"));
  }
  Ok(IvProbitTest {
    parameter: coefficient.name.clone(),
    statistic,
    degrees_of_freedom: 1,
    p_value: coefficient.p_value,
  })
}

// Reduce parameters [delta(C,x,z), pi(C,z), ln sigma] to
// [beta(C,x), pi(C,z), ln sigma, atanh rho]. The same Jacobian propagates
// first-stage uncertainty and the empirical cross-equation covariance.
struct Structural {
  values: Vec<f64>,
  jacobian: Vec<Vec<f64>>,
  rho: f64,
}

fn recover(delta: &[f64], pi: &[f64], sigma: f64) -> Result<Structural, StatsError> {
  let k = pi.len();
  let p = 2 * k + 2;
  let gamma = pi[k - 1];
  let r = -delta[k] / gamma;
  let t = sigma * r;
  let s = 1. / t.hypot(1.);
  let rho = t * s;
  if !rho.is_finite() || rho.abs() >= 1. {
    return Err(invalid("error correlation is on a numerical boundary"));
  }
  let mut values = vec![0.; p];
  let mut jacobian = vec![vec![0.; p]; p];
  let mut dr = vec![0.; p];
  dr[k] = -1. / gamma;
  dr[2 * k] = -r / gamma;
  let mut dtau = dr.iter().map(|a| a * sigma * s).collect::<Vec<_>>();
  dtau[p - 1] = rho;
  for j in 0..k {
    let loading = if j + 1 == k { -1. } else { pi[j] };
    let beta = s * (delta[j] + r * loading);
    values[j] = beta;
    for h in 0..p {
      jacobian[j][h] = s * loading * dr[h] - beta * rho * dtau[h];
    }
    jacobian[j][j] += s;
    if j + 1 < k {
      jacobian[j][k + 1 + j] += s * r;
    }
    values[k + j] = pi[j];
    jacobian[k + j][k + 1 + j] = 1.;
  }
  values[2 * k] = sigma.ln();
  jacobian[2 * k][p - 1] = 1.;
  values[p - 1] = t.asinh();
  jacobian[p - 1] = dtau;
  if values
    .iter()
    .chain(jacobian.iter().flatten())
    .any(|v| !v.is_finite())
  {
    return Err(invalid("nonfinite first-stage transformation"));
  }
  Ok(Structural {
    values,
    jacobian,
    rho,
  })
}

/// Exact-identification ML with one excluded variable. The response in
/// problem is binary. Each endogenous row contains one continuous value.
pub fn fit_iv_probit(
  problem: &InstrumentalVariablesProblem,
  covariance: IvProbitCovariance<'_>,
) -> Result<IvProbitResult, StatsError> {
  problem.validate()?;
  if problem.endogenous_names.len() != 1 || problem.instrument_names.len() != 1 {
    return Err(invalid(
      "requires one continuous endogenous variable and one excluded instrument",
    ));
  }
  let mode = match covariance {
    IvProbitCovariance::Observed => ControlFunctionCovariance::Homoskedastic,
    IvProbitCovariance::Robust => ControlFunctionCovariance::Robust,
    IvProbitCovariance::Cluster(name) => ControlFunctionCovariance::Cluster(name),
  };
  let cluster = cluster_metadata(problem, mode)?;
  let robust = covariance == IvProbitCovariance::Robust;
  let n = problem.response.len();
  let intercept = problem.include_intercept;
  let k = problem.exogenous_names.len() + usize::from(intercept) + 1;
  let p = 2 * k + 2;
  if n <= k + 1 {
    return Err(invalid("too few rows for the conditional probit"));
  }
  // Two distinct values cannot represent a continuous Gaussian first stage.
  let x0 = problem.endogenous[0][0];
  if !problem
    .endogenous
    .iter()
    .map(|v| v[0])
    .find(|x| *x != x0)
    .is_some_and(|x1| problem.endogenous.iter().any(|x| x[0] != x0 && x[0] != x1))
  {
    return Err(invalid("endogenous variable must be continuous"));
  }
  let stage = scaled_first_stage(problem)?;
  if stage.first.coefficients[k - 1].abs() <= 1e-10 {
    return Err(invalid(
      "excluded instrument has zero or numerically negligible first-stage coefficient",
    ));
  }
  let sigma_scaled = (stage.first.residuals.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt();
  let sigma = sigma_scaled * stage.sx;
  if !sigma.is_finite() || sigma <= 0.0 {
    return Err(invalid("unrepresentable Gaussian residual scale"));
  }
  let names = problem
    .exogenous_names
    .iter()
    .chain(&problem.endogenous_names)
    .chain(&problem.instrument_names)
    .cloned()
    .collect::<Vec<_>>();
  let conditional = EstimationProblem::new(
    &problem.outcome,
    names,
    problem.response.clone(),
    problem
      .exogenous
      .iter()
      .zip(&problem.endogenous)
      .zip(&problem.instruments)
      .map(|((c, x), z)| c.iter().copied().chain([x[0], z[0]]).collect())
      .collect(),
  )?
  .with_intercept(intercept);
  let reduced = fit_binary_probit(&conditional)?;
  let delta = reduced
    .coefficients
    .iter()
    .map(|b| b.value)
    .collect::<Vec<_>>();
  let pi = stage
    .first
    .coefficients
    .iter()
    .zip(&stage.scales)
    .map(|(b, s)| b * (stage.sx / s))
    .collect::<Vec<_>>();
  let mapping = recover(&delta, &pi, sigma)?;

  // The joint reduced information is block diagonal at the maximum.
  // Work in unit-column coordinates for the Gaussian parameters until the
  // full empirical score sandwich has been formed, including both equations.
  let mut bread = vec![vec![0.; p]; p];
  for (i, row) in reduced.covariance.iter().enumerate() {
    bread[i][..=k].copy_from_slice(row);
  }
  for (i, row) in stage.first.inverse.iter().enumerate() {
    for (j, value) in row.iter().enumerate() {
      bread[k + 1 + i][k + 1 + j] = value * sigma_scaled.powi(2);
    }
  }
  bread[p - 1][p - 1] = 0.5 / n as f64;
  let mut v = if robust || cluster.is_some() {
    let slopes = probit_index_scores(&conditional, &reduced)?;
    let scores = conditional
      .design_matrix
      .iter()
      .zip(slopes)
      .zip(&stage.first.design)
      .zip(&stage.first.residuals)
      .map(|(((row, h), z), e)| {
        let u = e / sigma_scaled;
        intercept
          .then_some(h)
          .into_iter()
          .chain(row.iter().map(|x| h * x))
          .chain(z.iter().map(|x| x * u / sigma_scaled))
          .chain([u * u - 1.])
          .collect()
      })
      .collect::<Vec<Vec<f64>>>();
    let groups = problem
      .sample
      .as_ref()
      .and_then(|s| s.cluster_groups.as_deref());
    joint_score_sandwich(&bread, &scores, groups)
  } else {
    bread
  };
  let mut units = vec![1.; p];
  for (i, scale) in stage.scales.iter().enumerate() {
    units[k + 1 + i] = stage.sx / scale;
  }
  for i in 0..p {
    for j in 0..=i {
      let value = v[i][j].midpoint(v[j][i]) * units[i] * units[j];
      if !value.is_finite() {
        return Err(invalid("nonfinite reduced covariance in original units"));
      }
      v[i][j] = value;
      v[j][i] = value;
    }
  }
  let mut matrix = sandwich(&mapping.jacobian, &v)?;
  if matrix.iter().flatten().any(|v| !v.is_finite()) {
    return Err(invalid("nonfinite structural covariance"));
  }
  for i in 1..p {
    let (above, below) = matrix.split_at_mut(i);
    for (j, row) in above.iter_mut().enumerate() {
      let value = below[0][j].midpoint(row[i]);
      below[0][j] = value;
      row[i] = value;
    }
  }

  let names = conditional.parameter_names();
  let covariance_parameter_names = names[..k]
    .iter()
    .cloned()
    .chain(
      names[..k - 1]
        .iter()
        .chain([&names[k]])
        .map(|s| format!("first:{s}")),
    )
    .chain(["lnsigma".to_owned(), "athrho".to_owned()])
    .collect::<Vec<_>>();
  if covariance_parameter_names
    .iter()
    .collect::<BTreeSet<_>>()
    .len()
    != p
  {
    return Err(invalid("ambiguous parameter names across equations"));
  }
  let estimates = |labels: &[String], values: &[f64], cov: &[Vec<f64>]| {
    labels
      .iter()
      .zip(values)
      .enumerate()
      .map(|(i, (name, value))| {
        inference(BinaryModel::Probit, name.clone(), *value, cov[i][i].sqrt())
      })
      .collect::<Result<Vec<_>, _>>()
  };
  let mut joint = estimates(&covariance_parameter_names, &mapping.values, &matrix)?;
  let atanh_rho = joint.pop().unwrap();
  let log_sigma = joint.pop().unwrap();
  let first_stage_coefficients = joint.split_off(k);
  let conditional_coefficients = estimates(&names, &delta, &v)?;
  let conditional_covariance = v
    .into_iter()
    .take(k + 1)
    .map(|mut row| {
      row.truncate(k + 1);
      row
    })
    .collect();
  let first_stage_log_likelihood =
    -0.5 * n as f64 * (1. + std::f64::consts::TAU.ln() + 2. * sigma.ln());
  let brier_score = problem
    .response
    .iter()
    .zip(&reduced.fitted_probabilities)
    .map(|(y, p)| (y - p).powi(2))
    .sum::<f64>()
    / n as f64;
  let independent = cluster.as_ref().map_or(n, |group| group.group_count);
  let covariance_multiplier = if robust || cluster.is_some() {
    independent as f64 / (independent - 1) as f64
  } else {
    1.
  };
  Ok(IvProbitResult {
    outcome: problem.outcome.clone(),
    exogenous: problem.exogenous_names.clone(),
    endogenous: problem.endogenous_names[0].clone(),
    instrument: problem.instrument_names[0].clone(),
    include_intercept: intercept,
    sample: problem.sample.clone(),
    observation_count: n,
    event_count: reduced.event_count,
    coefficients: joint,
    first_stage_r_squared: stage.first.r_squared,
    excluded_instrument_test: wald(&first_stage_coefficients[k - 1])?,
    exogeneity_test: wald(&atanh_rho)?,
    first_stage_coefficients,
    log_sigma,
    atanh_rho,
    sigma,
    rho: mapping.rho,
    covariance_parameter_names,
    covariance_matrix: matrix,
    robust,
    cluster,
    covariance_multiplier,
    first_stage_log_likelihood,
    conditional_log_likelihood: reduced.log_likelihood,
    log_likelihood: reduced.log_likelihood + first_stage_log_likelihood,
    brier_score,
    iterations: reduced.iterations,
    max_abs_scaled_score: reduced.max_abs_scaled_score,
    max_abs_scaled_newton_step: reduced.max_abs_scaled_newton_step,
    conditional_coefficients,
    conditional_covariance,
  })
}

impl IvProbitResult {
  /// Leading block for a structural index with observed x held fixed.
  pub fn structural_covariance(&self) -> Vec<Vec<f64>> {
    let k = self.coefficients.len();
    self
      .covariance_matrix
      .iter()
      .take(k)
      .map(|row| row.iter().take(k).copied().collect())
      .collect()
  }
}
