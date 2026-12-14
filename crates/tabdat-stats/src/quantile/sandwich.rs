//! Uniform-kernel quantile sandwich. Parente & Santos Silva, Quantile
//! Regression with Clustered Data, sec. 2.2 (Essex DP 728). A singleton
//! cluster per row gives the heteroskedasticity-robust estimator.
use super::*;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantileSandwichDetails {
  pub median_absolute_deviation: f64,
  pub residual_bandwidth: f64,
  pub zero_residual_tolerance: f64,
  pub zero_residual_count: usize,
  pub cluster_variable: Option<String>,
  pub cluster_count: Option<usize>,
  pub min_cluster_size: Option<usize>,
  pub max_cluster_size: Option<usize>,
}

fn median(mut values: Vec<f64>) -> f64 {
  values.sort_unstable_by(f64::total_cmp);
  f64::midpoint(values[(values.len() - 1) / 2], values[values.len() / 2])
}

fn score_units(
  problem: &EstimationProblem,
  mode: QuantileCovariance<'_>,
  details: &mut QuantileSandwichDetails,
) -> Result<Vec<Vec<usize>>, StatsError> {
  let n = problem.observation_count();
  let QuantileCovariance::Cluster(variable) = mode else {
    return Ok((0..n).map(|i| vec![i]).collect());
  };
  if variable.trim().is_empty() {
    return Err(invalid(
      "cluster covariance requires a named cluster variable",
    ));
  }
  let groups = problem
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_ref())
    .filter(|g| g.len() == n)
    .ok_or_else(|| {
      invalid("cluster covariance requires one identifier per retained observation")
    })?;
  // Accumulate in deterministic first-appearance order, including disjoint runs.
  let mut lookup = HashMap::new();
  let mut units: Vec<Vec<usize>> = Vec::new();
  for (i, label) in groups.iter().enumerate() {
    let index = *lookup.entry(label.as_str()).or_insert_with(|| {
      units.push(Vec::new());
      units.len() - 1
    });
    units[index].push(i);
  }
  if units.len() < 2 {
    return Err(invalid(
      "cluster covariance requires at least two retained clusters",
    ));
  }
  details.cluster_variable = Some(variable.to_owned());
  details.cluster_count = Some(units.len());
  details.min_cluster_size = units.iter().map(Vec::len).min();
  details.max_cluster_size = units.iter().map(Vec::len).max();
  Ok(units)
}

pub(super) fn estimate(
  problem: &EstimationProblem,
  design: &[Vec<f64>],
  residuals: &[f64],
  tau: f64,
  h: f64,
  mode: QuantileCovariance<'_>,
) -> Result<Inference, StatsError> {
  if !(h > 0.0 && tau - h > 0.0 && tau + h < 1.0) {
    return Err(invalid(
      "sandwich bandwidth requires both tau ± h strictly inside (0,1)",
    ));
  }
  if residuals.iter().any(|u| !u.is_finite()) {
    return Err(invalid("sandwich residuals must be finite"));
  }
  let center = median(residuals.to_vec());
  let mad = median(residuals.iter().map(|r| (r - center).abs()).collect());
  // Raw MAD, without the Gaussian consistency multiplier.
  let band = mad * (normal_quantile(tau + h) - normal_quantile(tau - h));
  if !band.is_finite() || band <= 0.0 {
    return Err(invalid(
      "sandwich covariance requires positive finite residual MAD and bandwidth",
    ));
  }
  // A polished LP basic residual can straddle zero by a few ulps. Use the
  // same score tau for numerical ties on both sides, in response units.
  let tolerance = mad * f64::EPSILON.sqrt();
  let mut details = QuantileSandwichDetails {
    median_absolute_deviation: mad,
    residual_bandwidth: band,
    zero_residual_tolerance: tolerance,
    zero_residual_count: residuals.iter().filter(|r| r.abs() <= tolerance).count(),
    cluster_variable: None,
    cluster_count: None,
    min_cluster_size: None,
    max_cluster_size: None,
  };
  let units = score_units(problem, mode, &mut details)?;
  let scaled = scale_design(design, problem.include_intercept)?;
  let k = problem.parameter_count();
  let transform = basis_transform(&scaled.centers, &scaled.scales, problem.include_intercept);
  let window: Vec<_> = scaled
    .rows
    .iter()
    .zip(residuals)
    .filter(|(_, r)| r.abs() <= band)
    .map(|(row, _)| row.clone())
    .collect();
  let count = window.len();
  let inv = qr_decompose_with_response(&window, &vec![0.0; count])
    .and_then(|qr| xtx_inverse_from_r(&qr.r))
    .map_err(|_| invalid("sandwich residual window requires a full-rank design"))?;
  // B = X_window'X_window / (2*band). Map each B^{-1} score into
  // original units before summing outer products, with no N or G correction.
  let mut covariance = vec![vec![0.0; k]; k];
  let mut corrections = vec![vec![0.0; k]; k];
  let mut score = vec![0.0; k];
  let mut scaled_effect = vec![0.0; k];
  let mut effect = vec![0.0; k];
  for rows in units {
    for (j, value) in score.iter_mut().enumerate() {
      *value = sum(rows.iter().map(|&i| {
        let sign = if residuals[i] < -tolerance {
          tau - 1.0
        } else {
          tau
        };
        sign * scaled.rows[i][j]
      }));
    }
    for (j, value) in scaled_effect.iter_mut().enumerate() {
      *value = (2.0 * band) * sum((0..k).map(|l| inv[j][l] * score[l]));
    }
    for i in 0..k {
      effect[i] = sum((0..k).map(|l| transform[i][l] * scaled_effect[l]));
      for j in 0..=i {
        add_compensated(
          &mut covariance[i][j],
          &mut corrections[i][j],
          effect[i] * effect[j],
        );
      }
    }
  }
  for i in 1..k {
    let (previous, rest) = covariance.split_at_mut(i);
    for (row, &value) in previous.iter_mut().zip(&rest[0]) {
      row[i] = value;
    }
  }
  // Marginal reciprocal density is descriptive only. Inference uses the
  // full local design cross-product, not a scalar multiple of inv(X'X).
  let sparsity = 2.0 * band * (residuals.len() as f64 / count as f64);
  if !sparsity.is_finite() || sparsity <= 0.0 {
    return Err(invalid(
      "sandwich marginal sparsity must be positive and finite",
    ));
  }
  Ok(Inference {
    covariance,
    sparsity,
    sparsity_observation_count: count,
    sandwich: Some(details),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn invalid_bandwidth_zero_mad_and_singular_local_design_fail_explicitly() {
    let x: Vec<Vec<f64>> = (0..20)
      .map(|i| vec![if i < 6 { 0.0 } else { i as f64 }])
      .collect();
    let p = EstimationProblem::new("y", vec!["x".into()], vec![1.0; 20], x).unwrap();
    let design = quantile_design(&p, 0.5, false).unwrap();
    let failure = |u: &[f64], h| {
      estimate(&p, &design, u, 0.5, h, QuantileCovariance::Robust)
        .err()
        .unwrap()
        .to_string()
    };
    assert!(failure(&[0.0; 20], 0.5).contains("strictly inside"));
    assert!(failure(&[0.0; 20], 0.1).contains("positive finite residual MAD"));
    let mut u = vec![0.0; 6];
    u.extend((0..14).map(|i| if i % 2 == 0 { -10.0 } else { 10.0 }));
    assert!(failure(&u, 0.1).contains("full-rank design"));
    u[6] = f64::INFINITY;
    assert!(failure(&u, 0.1).contains("must be finite"));
  }
}
