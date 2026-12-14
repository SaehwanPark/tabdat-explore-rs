//! Condition indices of a column-scaled design, without centering.
//! Use one-sided Jacobi on the columns directly. Forming X'X first
//! squares the condition number and can hide a near dependency.
use crate::{StatsError, matrix::add_compensated};
use serde::{Deserialize, Serialize};

pub const MAX_COLUMNS: usize = 64;
pub const MAX_ROWS: usize = 100_000;
const MAX_PAIR_ROWS: usize = 200_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionDiagnostics {
  pub observation_count: usize,
  pub rank: usize,
  pub rank_tolerance: f64,
  pub singular_values: Vec<f64>,
  pub eigenvalues: Vec<f64>,
  pub condition_indices: Vec<Option<f64>>,
  pub condition_number: Option<f64>,
  /// Parameter by component. Not unique for repeated singular values,
  /// undefined for a rank-deficient design.
  pub variance_proportions: Option<Vec<Vec<f64>>>,
}

fn invalid(s: &str) -> StatsError {
  StatsError::InvalidEstimation(s.into())
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
  let mut sum = 0.0;
  let mut c = 0.0;
  for (x, y) in a.iter().zip(b) {
    add_compensated(&mut sum, &mut c, x * y);
  }
  sum
}

fn rotate(columns: &mut [Vec<f64>], i: usize, j: usize, c: f64, s: f64) {
  let (left, right) = columns.split_at_mut(j);
  for (a, b) in left[i].iter_mut().zip(&mut right[0]) {
    (*a, *b) = (c * *a - s * *b, s * *a + c * *b);
  }
}

/// One-sided Jacobi on already validated and scaled columns. Returns
/// unsorted singular values and columns of the right singular basis.
pub(crate) fn jacobi_svd(
  mut columns: Vec<Vec<f64>>,
  sweeps: usize,
) -> Result<(Vec<f64>, Vec<Vec<f64>>), StatsError> {
  let right = orthogonalize(&mut columns, sweeps)?;
  let norms = columns.iter().map(|x| dot(x, x).sqrt()).collect::<Vec<_>>();
  Ok((norms, right))
}

/// Returns columns of V and leaves X V in place, including any null axes.
/// Callers supply a nonempty, rectangular matrix with finite scaled columns.
/// Rotations skip axes whose Euclidean norm is at most N times machine epsilon.
pub(crate) fn orthogonalize(
  columns: &mut [Vec<f64>],
  sweeps: usize,
) -> Result<Vec<Vec<f64>>, StatsError> {
  let k = columns.len();
  let n = columns[0].len();
  let mut right: Vec<Vec<f64>> = (0..k)
    .map(|j| (0..k).map(|i| f64::from(i == j)).collect())
    .collect();
  // right stores the columns of V, so the same rotations apply to both
  // the scaled design and the initially identity right singular basis.
  let floor = f64::EPSILON * n as f64;
  let mut converged = false;
  for _ in 0..sweeps {
    let mut changed = false;
    for j in 1..k {
      for i in 0..j {
        let a = dot(&columns[i], &columns[i]);
        let b = dot(&columns[j], &columns[j]);
        if a.min(b) <= floor * floor {
          continue;
        }
        let cross = dot(&columns[i], &columns[j]);
        if cross.abs() <= 8.0 * f64::EPSILON * a.sqrt() * b.sqrt() {
          continue;
        }
        let tau = 0.5 * (b - a) / cross;
        let t = tau.signum() / (tau.abs() + tau.hypot(1.0));
        let c = 1.0 / t.hypot(1.0);
        rotate(columns, i, j, c, t * c);
        rotate(&mut right, i, j, c, t * c);
        changed = true;
      }
    }
    if !changed {
      converged = true;
      break;
    }
  }
  if !converged {
    return Err(StatsError::EstimationFailed(
      "column rotations did not converge within the bounded work".into(),
    ));
  }
  Ok(right)
}

/// Columns are in parameter order, including the intercept when requested.
/// For WLS and diagonal GLS these weights are the effective precisions.
pub fn design_condition(
  mut columns: Vec<Vec<f64>>,
  weights: Option<&[f64]>,
) -> Result<ConditionDiagnostics, StatsError> {
  let k = columns.len();
  if !(2..=MAX_COLUMNS).contains(&k) {
    return Err(invalid("expected 2 to 64 columns including any intercept"));
  }
  let n = columns[0].len();
  if n < k || n > MAX_ROWS {
    return Err(invalid(
      "requires at least as many rows as columns and at most 100000 complete rows",
    ));
  }
  let sweeps = (MAX_PAIR_ROWS / (n * k * (k - 1) / 2)).min(60);
  if sweeps == 0 {
    return Err(invalid("design exceeds the column-pair work bound"));
  }
  let precision = if let Some(w) = weights {
    if w.len() != n || w.iter().any(|x| !x.is_finite() || *x <= 0.0) {
      return Err(invalid(
        "weights must be positive finite precisions aligned to the retained sample",
      ));
    }
    Some(w.iter().map(|x| x.sqrt()).collect::<Vec<_>>())
  } else {
    None
  };
  for column in &mut columns {
    if column.len() != n || column.iter().any(|x| !x.is_finite()) {
      return Err(invalid("expected aligned finite design columns"));
    }
    let max = column.iter().map(|x| x.abs()).fold(0., f64::max);
    if max == 0.0 {
      return Err(invalid("a zero column cannot be normalized"));
    }
    for (i, x) in column.iter_mut().enumerate() {
      let scaled = *x / max;
      // sqrt(w) cannot overflow after scaling to [-1,1]. If the ratio
      // itself underflows, apply a large weight before the division.
      *x = if let Some(w) = &precision {
        if scaled.abs() < f64::MIN_POSITIVE && w[i] > 1.0 {
          (*x * w[i]) / max
        } else {
          scaled * w[i]
        }
      } else {
        scaled
      };
    }
    let norm = column.iter().fold(0.0_f64, |b, a| b.hypot(*a));
    if !norm.is_finite() || norm == 0.0 {
      return Err(invalid("a weighted column cannot be normalized"));
    }
    for x in column {
      *x /= norm;
    }
  }
  let floor = f64::EPSILON * n as f64;
  let (norms, right) = jacobi_svd(columns, sweeps)?;
  let mut order = (0..k).collect::<Vec<_>>();
  order.sort_by(|&a, &b| norms[b].total_cmp(&norms[a]));
  let singular_values = order.iter().map(|&i| norms[i]).collect::<Vec<_>>();
  let largest = singular_values[0];
  let rank_tolerance = floor * largest;
  let rank = singular_values
    .iter()
    .take_while(|&&x| x > rank_tolerance)
    .count();
  let condition_indices = singular_values
    .iter()
    .map(|&x| {
      if x > rank_tolerance {
        Some(largest / x)
      } else {
        None
      }
    })
    .collect::<Vec<_>>();
  let condition_number = condition_indices[k - 1];
  let eigenvalues = singular_values.iter().map(|x| x * x).collect();
  let distinct = singular_values
    .windows(2)
    .all(|p| p[0] - p[1] > rank_tolerance);
  let variance_proportions = if rank == k && distinct {
    let mut fractions = vec![vec![0.0; k]; k];
    for (component, &j) in order.iter().enumerate() {
      for (row, &loading) in fractions.iter_mut().zip(&right[j]) {
        row[component] = (loading / norms[j]).powi(2);
      }
    }
    for row in &mut fractions {
      let sum = row.iter().sum::<f64>();
      for value in row {
        *value /= sum;
      }
    }
    Some(fractions)
  } else {
    None
  };
  Ok(ConditionDiagnostics {
    observation_count: n,
    rank,
    rank_tolerance,
    singular_values,
    eigenvalues,
    condition_indices,
    condition_number,
    variance_proportions,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  fn design() -> Vec<Vec<f64>> {
    vec![
      vec![1.; 5],
      vec![-2., 0., 3., 1., 2.],
      vec![3., 5., 9., 4., 1.],
    ]
  }
  fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 4e-14, "{a} != {b}");
  }

  #[test]
  fn condition_spectrum_and_variance_match_base_r_svd() {
    // svd(sweep(X,2,sqrt(colSums(X^2)),"/")), with X already weighted.
    // Separated, well-conditioned spectrum. Allow rounding of the reference
    // and different rotations in Jacobi and LAPACK.
    for (w, s, index, shares) in [
      (
        None,
        [1.4970175816056275, 0.7937104394624751, 0.3591129330056556],
        4.168654047282812,
        [
          [0.04248304987591033, 0.08775969850669989, 0.8697572516173898],
          [0.07224448128629829, 0.8008067369782055, 0.1269487817354963],
          [0.03956276924594378, 0.01779339124177004, 0.9426438395122861],
        ],
      ),
      (
        Some([1., 2., 4., 3., 9.]),
        [1.586333873105555, 0.5437378286103053, 0.4334674345046927],
        3.659637949314924,
        [
          [0.03873505052526876, 0.02043453421268313, 0.9408304152620481],
          [0.04447453287299787, 0.42973439977141376, 0.5257910673555883],
          [0.04954857666637084, 0.7915798270490808, 0.1588715962845483],
        ],
      ),
    ] {
      let r = design_condition(design(), w.as_ref().map(|x| x.as_slice())).unwrap();
      assert_eq!((r.observation_count, r.rank), (5, 3));
      close(r.condition_number.unwrap(), index);
      let p = r.variance_proportions.unwrap();
      for (i, v) in s.iter().enumerate() {
        close(r.singular_values[i], *v);
        close(r.eigenvalues[i], v * v);
        close(r.condition_indices[i].unwrap(), s[0] / v);
        for (row, reference) in p.iter().zip(shares) {
          close(row[i], reference[i]);
        }
      }
    }
  }

  #[test]
  fn condition_is_invariant_to_permuted_rows_and_extreme_units() {
    let w = [1., 2., 4., 3., 9.];
    let r = design_condition(design(), Some(&w)).unwrap();
    let mut columns = design();
    for (xs, scale) in columns.iter_mut().zip([-1e-307, 1e307, -1e-200]) {
      xs.reverse();
      for x in xs {
        *x *= scale;
      }
    }
    let mut weights = w.map(|x| x * 1e307);
    weights.reverse();
    let t = design_condition(columns, Some(&weights)).unwrap();
    for (a, b) in r.singular_values.iter().zip(t.singular_values) {
      close(*a, b);
    }
    close(r.condition_number.unwrap(), t.condition_number.unwrap());
  }

  #[test]
  fn condition_reports_rank_loss_and_suppresses_ambiguous_proportions() {
    let x = vec![1., 2., 3.];
    let r = design_condition(vec![x.clone(), x, vec![1.; 3]], None).unwrap();
    assert_eq!(r.rank, 2);
    assert!(r.condition_indices[1].is_some());
    assert_eq!(r.condition_indices[2], None);
    assert_eq!(r.condition_number, None);
    assert_eq!(r.variance_proportions, None);
    let r = design_condition(vec![vec![1., 0.], vec![0., -1.]], None).unwrap();
    assert_eq!(r.condition_number, Some(1.0));
    assert_eq!(r.variance_proportions, None);
  }

  #[test]
  fn condition_recovers_near_dependency_lost_by_cross_product() {
    // Angle arctan(h). kappa = cot(angle/2).
    let h = 1e-10;
    let r = design_condition(vec![vec![1., 0.], vec![1., h]], None).unwrap();
    assert_eq!(r.rank, 2);
    close(r.condition_number.unwrap() * h, 2.);
  }

  #[test]
  fn condition_validates_inputs_and_bounds_before_iteration() {
    for columns in [
      vec![],
      vec![vec![1.; 5]],
      vec![vec![1.]; 2],
      vec![vec![1.; 65]; 65],
      vec![vec![0.; 5]; 2],
      vec![vec![1.; 3], vec![1.; 4]],
      vec![vec![f64::INFINITY; 3]; 2],
      vec![vec![1.; MAX_ROWS + 1], vec![]],
      {
        let mut v = vec![vec![]; 64];
        v[0] = vec![1.; MAX_ROWS];
        v
      },
    ] {
      assert!(design_condition(columns, None).is_err());
    }
    for weights in [vec![1.; 4], vec![0.; 5], vec![-1.; 5], vec![f64::NAN; 5]] {
      assert!(design_condition(design(), Some(&weights)).is_err());
    }
  }
}
