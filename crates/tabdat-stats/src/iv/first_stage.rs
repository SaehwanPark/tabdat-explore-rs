//! Postestimation for the retained 2SLS design.
use super::{InstrumentalVariablesProblem, add_intercept, project};
use crate::{
  CovarianceType, EstimationSample, LeastSquaresResult, StatsError,
  binary::omnibus_wald,
  condition::jacobi_svd,
  matrix::{f_distribution_survival_probability, qr_decompose_with_response},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FirstStageRow {
  pub endogenous: String,
  pub r_squared: Option<f64>,
  pub adjusted_r_squared: Option<f64>,
  pub partial_r_squared: Option<f64>,
  pub shea_partial_r_squared: Option<f64>,
  pub adjusted_shea_partial_r_squared: Option<f64>,
  pub f_statistic: Option<f64>,
  pub p_value: Option<f64>,
  pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FirstStageReport {
  pub outcome: String,
  pub include_intercept: bool,
  pub exogenous: Vec<String>,
  pub excluded_instruments: Vec<String>,
  pub sample: EstimationSample,
  pub observation_count: usize,
  pub auxiliary_parameter_count: usize,
  pub residual_df: usize,
  pub numerator_df: usize,
  pub denominator_df: usize,
  pub covariance: String,
  pub covariance_correction: f64,
  pub cluster_variable: Option<String>,
  pub cluster_group_count: Option<usize>,
  pub rows: Vec<FirstStageRow>,
  pub minimum_eigenvalue: Option<f64>,
  pub minimum_eigenvalue_unavailable_reason: Option<String>,
}

fn excluded_wald(fit: &LeastSquaresResult, q: usize, groups: Option<usize>) -> Result<f64, String> {
  let start = fit.coefficients.len() - q;
  let beta = fit.coefficients[start..]
    .iter()
    .map(|b| b.value)
    .collect::<Vec<_>>();
  let v = fit.covariance.matrix[start..]
    .iter()
    .map(|r| r[start..].to_vec())
    .collect::<Vec<_>>();
  let test = omnibus_wald(&beta, &v, false, groups);
  test.statistic.map(|x| x / q as f64).ok_or_else(|| {
    test
      .unavailable_reason
      .unwrap_or_else(|| "undefined_wald".into())
  })
}

// QR of [controls, excluded instruments, endogenous variables] gives
// adjacent blocks A (q x m) and B (m x m upper triangular) in the last
// m columns of R. A'A is the explained SSCP net of the controls and
// B'B is the residual SSCP. Their generalized eigenvalues are the
// squared singular values of A B^-1. Neither cross-product is formed.
fn cragg_donald(p: &InstrumentalVariablesProblem, df: usize) -> Result<f64, &'static str> {
  let m = p.endogenous_names.len();
  let q = p.instrument_names.len();
  let k = p.response.len() - df;
  if df < m {
    return Err("insufficient_residual_rank");
  }
  let mut augmented = add_intercept(&p.exogenous, p.include_intercept);
  for ((row, z), y) in augmented.iter_mut().zip(&p.instruments).zip(&p.endogenous) {
    row.extend_from_slice(z);
    row.extend_from_slice(y);
  }
  // Independent column rescaling before QR leaves the roots unchanged.
  for j in 0..k + m {
    let max = augmented.iter().map(|r| r[j].abs()).fold(0., f64::max);
    if max == 0. {
      return Err("singular_first_stage_residuals");
    }
    for row in &mut augmented {
      row[j] /= max;
    }
  }
  let r = qr_decompose_with_response(&augmented, &vec![0.; p.response.len()])
    .map_err(|_| "singular_first_stage_residuals")?
    .r;
  let smallest = minimum_ratio(partial_ratio_columns(&r, k, q)?)?;
  let f = smallest * (df as f64 / q as f64);
  f.is_finite()
    .then_some(f)
    .ok_or("nonfinite_minimum_eigenvalue")
}

// Given QR of [controls, excluded Z, W], remove the control block
// and return the columns of R_ZW (R_WW)^(-1) by triangular solves.
// k counts the constant, controls and q excluded instruments.
pub(crate) fn partial_ratio_columns(
  r: &[Vec<f64>],
  k: usize,
  q: usize,
) -> Result<Vec<Vec<f64>>, &'static str> {
  let m = r.len() - k;
  let mut columns = vec![vec![0.; q]; m];
  for (i, row) in r[k - q..k].iter().enumerate() {
    for j in 0..m {
      let rhs = row[k + j] - (0..j).map(|l| columns[l][i] * r[k + l][k + j]).sum::<f64>();
      let x = rhs / r[k + j][k + j];
      if !x.is_finite() {
        return Err("nonfinite_minimum_eigenvalue");
      }
      columns[j][i] = x;
    }
  }
  Ok(columns)
}

pub(crate) fn minimum_ratio(mut columns: Vec<Vec<f64>>) -> Result<f64, &'static str> {
  let scale = columns.iter().flatten().fold(0_f64, |s, x| s.max(x.abs()));
  if scale == 0. {
    return Ok(0.);
  }
  // Scale the whole matrix once. Unit-norm columns would change the roots.
  for x in columns.iter_mut().flatten() {
    *x /= scale;
  }
  let (values, _) = jacobi_svd(columns, 60).map_err(|_| "singular_values_did_not_converge")?;
  let smallest = scale * values.into_iter().fold(f64::INFINITY, f64::min);
  let ratio = smallest * smallest;
  ratio
    .is_finite()
    .then_some(ratio)
    .ok_or("nonfinite_minimum_eigenvalue")
}

/// Summarize first stages using the retained model's complete sample and
/// covariance choice. These F references test exclusion, not the structural
/// coefficient null. No minimum-eigenvalue critical values are inferred.
pub fn first_stage_report(
  p: &InstrumentalVariablesProblem,
  covariance: &CovarianceType,
) -> Result<FirstStageReport, StatsError> {
  p.validate()?;
  let n = p.response.len();
  let q = p.instrument_names.len();
  let k = q + p.exogenous_names.len() + usize::from(p.include_intercept);
  if n <= k {
    return Err(StatsError::ZeroDegreesOfFreedom {
      observations: n,
      parameters: k,
    });
  }
  let df = n - k;
  let sample = p
    .sample
    .clone()
    .unwrap_or_else(|| EstimationSample::all_retained(n));
  let (name, cluster_variable, groups, correction) = match covariance {
    CovarianceType::NonRobust => ("nonrobust", None, None, 1.),
    CovarianceType::RobustHc1 => ("robust", None, None, n as f64 / df as f64),
    CovarianceType::Cluster(var) => {
      let g = sample
        .cluster_groups
        .as_ref()
        .map_or(0, |v| v.iter().collect::<BTreeSet<_>>().len());
      if g < 2 {
        return Err(StatsError::InsufficientObservations(
          "first-stage cluster covariance requires at least two groups".into(),
        ));
      }
      (
        "cluster",
        Some(var.clone()),
        Some(g),
        (g as f64 / (g - 1) as f64) * ((n - 1) as f64 / df as f64),
      )
    }
  };
  let denom = groups.map_or(df, |g| g - 1);
  let classical = *covariance == CovarianceType::NonRobust;
  let mut rows = Vec::with_capacity(p.endogenous_names.len());
  let projection = project(p, covariance, |fit, diag| {
    let stats = &fit.fit_statistics;
    // Avoid reporting huge finite F from roundoff on an exact first stage.
    let norm = p
      .endogenous
      .iter()
      .map(|x| x[rows.len()].abs())
      .fold(0., f64::max);
    let threshold = norm * f64::EPSILON * n as f64;
    let perfect = fit.residuals.iter().all(|x| x.abs() <= threshold);
    let test = if perfect {
      Err("zero_first_stage_residual_variance".into())
    } else if classical {
      diag
        .f_statistic
        .filter(|x| x.is_finite())
        .ok_or_else(|| "undefined_partial_f".to_string())
    } else {
      excluded_wald(fit, q, groups)
    }
    .and_then(|f| {
      let probability = f_distribution_survival_probability(f, q as f64, denom as f64);
      probability
        .is_finite()
        .then_some((f, probability))
        .ok_or_else(|| "nonfinite_f_inference".to_string())
    });
    rows.push(FirstStageRow {
      endogenous: diag.endogenous.clone(),
      r_squared: stats.r_squared,
      adjusted_r_squared: stats.adjusted_r_squared,
      partial_r_squared: if perfect {
        Some(1.)
      } else {
        diag.partial_r_squared
      },
      shea_partial_r_squared: None,
      adjusted_shea_partial_r_squared: None,
      f_statistic: test.as_ref().ok().map(|x| x.0),
      p_value: test.as_ref().ok().map(|x| x.1),
      unavailable_reason: test.err(),
    });
  })?;
  for (row, diag) in rows.iter_mut().zip(&projection.first_stage) {
    row.shea_partial_r_squared = diag.shea_partial_r_squared;
    row.adjusted_shea_partial_r_squared = diag
      .shea_partial_r_squared
      .map(|r| 1. - (1. - r) * (n - 1) as f64 / (df + usize::from(p.include_intercept)) as f64);
  }
  let root = if !classical {
    Err("requires_homoskedastic_covariance")
  } else if rows.iter().any(|row| row.unavailable_reason.is_some()) {
    Err("undefined_first_stage")
  } else if rows.len() == 1 {
    rows[0].f_statistic.ok_or("undefined_partial_f")
  } else {
    cragg_donald(p, df)
  };
  Ok(FirstStageReport {
    outcome: p.outcome.clone(),
    include_intercept: p.include_intercept,
    exogenous: p.exogenous_names.clone(),
    excluded_instruments: p.instrument_names.clone(),
    sample,
    observation_count: n,
    auxiliary_parameter_count: k,
    residual_df: df,
    numerator_df: q,
    denominator_df: denom,
    covariance: name.into(),
    covariance_correction: correction,
    cluster_variable,
    cluster_group_count: groups,
    rows,
    minimum_eigenvalue: root.ok(),
    minimum_eigenvalue_unavailable_reason: root.err().map(str::to_owned),
  })
}
