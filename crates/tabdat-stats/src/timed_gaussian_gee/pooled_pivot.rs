//! Explicit pooled-denominator sensitivity analysis for balanced Gaussian GEE.
//! An indefinite moment matrix is never treated as a valid correlation.
use super::{WorkingWeights, failed, residual_moments};
use crate::StatsError;
use serde::{Deserialize, Serialize};

const PIVOT_TOLERANCE: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PooledPivotDiagnostics {
  /// All periods contribute to this matrix, scale and marginal predictions.
  /// It may be indefinite. Only its selected principal block is used for GLS.
  pub candidate_matrix: Vec<Vec<f64>>,
  pub score_time_values: Vec<f64>,
  pub zero_weight_time_values: Vec<f64>,
  pub score_observation_count: usize,
  pub pivot_tolerance: f64,
  pub relative_changes: Vec<f64>,
}

/// Choose the largest remaining Schur diagonal at each step. The grid is
/// ascending and exact ties keep the earliest period. Stop before a
/// nonpositive or numerically negligible pivot. This is a principal-block
/// inverse with zero score weights elsewhere, not a spectral pseudoinverse.
fn positive_periods(candidate: &[Vec<f64>]) -> Result<Vec<usize>, StatsError> {
  let n = candidate.len();
  let mut schur = candidate.to_vec();
  let mut kept = vec![false; n];
  for _ in 0..n {
    let mut largest = PIVOT_TOLERANCE;
    let mut pivot = None;
    for i in 0..n {
      if !kept[i] && schur[i][i] > largest {
        largest = schur[i][i];
        pivot = Some(i);
      }
    }
    let Some(p) = pivot else {
      break;
    };
    kept[p] = true;
    for i in 0..n {
      if kept[i] {
        continue;
      }
      for j in i..n {
        if !kept[j] {
          let v = schur[i][j] - schur[i][p] * schur[j][p] / largest;
          if !v.is_finite() {
            return Err(failed("nonfinite pooled correlation pivot update"));
          }
          schur[i][j] = v;
          schur[j][i] = v;
        }
      }
    }
  }
  let periods = (0..n).filter(|&i| kept[i]).collect::<Vec<_>>();
  if periods.len() < 2 {
    return Err(failed(
      "pooled correlation needs at least two positive pivots",
    ));
  }
  Ok(periods)
}

pub(super) fn estimate(
  residual: &[f64],
  groups: &[&[usize]],
  period_count: usize,
) -> Result<WorkingWeights, StatsError> {
  let mut candidate = residual_moments(residual, groups, period_count)?;
  let mean = (0..period_count).map(|j| candidate[j][j]).sum::<f64>() / period_count as f64;
  if !mean.is_finite() || mean <= f64::MIN_POSITIVE {
    return Err(failed("nonfinite or numerically zero pooled Pearson scale"));
  }
  for (i, row) in candidate.iter_mut().enumerate() {
    for (j, v) in row.iter_mut().enumerate() {
      *v = if i == j { 1.0 } else { *v / mean };
      if !v.is_finite() {
        return Err(failed("nonfinite pooled Pearson moment"));
      }
    }
  }
  let periods = positive_periods(&candidate)?;
  let matrix = periods
    .iter()
    .map(|&i| periods.iter().map(|&j| candidate[i][j]).collect())
    .collect();
  Ok(WorkingWeights {
    matrix,
    periods,
    candidate: Some(candidate),
  })
}

pub(super) fn diagnostics(
  weights: &mut WorkingWeights,
  times: &[f64],
  group_count: usize,
  relative_changes: Vec<f64>,
) -> Option<PooledPivotDiagnostics> {
  let candidate_matrix = weights.candidate.take()?;
  let score_time_values = weights.periods.iter().map(|&i| times[i]).collect();
  let zero_weight_time_values = (0..times.len())
    .filter(|i| !weights.periods.contains(i))
    .map(|i| times[i])
    .collect();
  Some(PooledPivotDiagnostics {
    candidate_matrix,
    score_time_values,
    zero_weight_time_values,
    score_observation_count: group_count * weights.periods.len(),
    pivot_tolerance: PIVOT_TOLERANCE,
    relative_changes,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn positive_block_breaks_ties_by_time_and_rejects_collapsed_scores() {
    let tied = [vec![1., 1., 0.], vec![1., 1., 0.], vec![0., 0., 1.]];
    assert_eq!(positive_periods(&tied).unwrap(), [0, 2]);
    let indefinite = [vec![1., 0.9, 0.2], vec![0.9, 1., -0.9], vec![0.2, -0.9, 1.]];
    assert_eq!(positive_periods(&indefinite).unwrap(), [0, 2]);
    assert!(positive_periods(&[vec![1., 1.], vec![1., 1.]]).is_err());
    assert!(positive_periods(&[vec![1., 1. - 1e-14], vec![1. - 1e-14, 1.]]).is_err());
  }
}
