//! Overlapping Poisson comparison for the two specifications in Chapter 8.

use crate::{
  EstimationProblem, PoissonResult, StatsError, fit_poisson,
  gaussian_imputation::cholesky,
  matrix::{add_compensated, qr_decompose_with_response},
};

pub const MAX_POISSON_VUONG_ROWS: usize = 10_000;

#[derive(Debug)]
pub struct PoissonVuongRow {
  pub mean_f: f64,
  pub mean_g: f64,
  pub log_ratio: f64,
  /// Scores in intercept, x2, intercept, x3, x3sq order.
  pub scores: [f64; 5],
}

#[derive(Debug)]
pub struct PoissonVuongComparison {
  pub models: [PoissonResult; 2],
  pub rows: Vec<PoissonVuongRow>,
  pub lr: f64,
  /// Population-denominator variance of the per-row log likelihood ratio.
  pub omega_squared: f64,
  /// Eigenvalues of the signed information/score product.
  pub signed_eigenvalues: [f64; 5],
  /// Unsigned eigenvalues used by the companion program.
  pub author_weights: [f64; 5],
}

fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("Poisson Vuong comparison: {message}"))
}

fn fit(
  source: &[[f64; 5]],
  names: &[&str],
  columns: &[usize],
) -> Result<PoissonResult, StatsError> {
  let problem = EstimationProblem::new(
    "y",
    names.iter().map(|name| (*name).into()).collect(),
    source.iter().map(|r| r[0]).collect(),
    source
      .iter()
      .map(|r| columns.iter().map(|&i| r[i]).collect())
      .collect(),
  )?;
  fit_poisson(&problem, false)
}

type ScoreMatrix = [[f64; 5]; 5];

fn symmetric_eigen(mut matrix: ScoreMatrix) -> Result<([f64; 5], ScoreMatrix), StatsError> {
  let mut vectors = std::array::from_fn(|i| std::array::from_fn(|j| f64::from(i == j)));
  let scale = matrix.iter().flatten().map(|x| x.abs()).fold(0.0, f64::max);
  if !matrix.iter().flatten().all(|x| x.is_finite()) {
    return Err(failed("score spectrum is nonfinite"));
  }
  if scale == 0.0 {
    return Ok(([0.0; 5], vectors));
  }
  for value in matrix.iter_mut().flatten() {
    *value /= scale;
  }
  let tolerance = 16.0 * f64::EPSILON;
  for _ in 0..160 {
    let mut pair = (0, 1);
    for (i, row) in matrix.iter().enumerate() {
      for (j, value) in row.iter().enumerate().skip(i + 1) {
        if value.abs() > matrix[pair.0][pair.1].abs() {
          pair = (i, j);
        }
      }
    }
    let (i, j) = pair;
    let off_diag = matrix[i][j];
    if off_diag.abs() <= tolerance {
      let mut order = [0, 1, 2, 3, 4];
      order.sort_by(|&a, &b| matrix[a][a].total_cmp(&matrix[b][b]));
      let values = order.map(|k| scale * matrix[k][k]);
      let sorted_vectors = vectors.map(|row| order.map(|k| row[k]));
      return Ok((values, sorted_vectors));
    }
    let tau = ((matrix[j][j] - matrix[i][i]) / 2.0) / off_diag;
    let t = tau.signum() / (tau.abs() + tau.hypot(1.0));
    let c = 1.0 / t.hypot(1.0);
    let s = c * t;
    matrix[i][i] -= t * off_diag;
    matrix[j][j] += t * off_diag;
    matrix[i][j] = 0.0;
    matrix[j][i] = 0.0;
    for k in (0..5).filter(|&k| k != i && k != j) {
      let (left, right) = (matrix[k][i], matrix[k][j]);
      matrix[k][i] = c * left - s * right;
      matrix[k][j] = s * left + c * right;
      matrix[i][k] = matrix[k][i];
      matrix[j][k] = matrix[k][j];
    }
    for row in &mut vectors {
      let (left, right) = (row[i], row[j]);
      row[i] = c * left - s * right;
      row[j] = s * left + c * right;
    }
  }
  Err(failed("symmetric score eigensolver did not converge"))
}

fn whiten<const N: usize>(score: [f64; N], lower: &[[f64; N]; N]) -> [f64; N] {
  std::array::from_fn(|i| (i..N).map(|j| score[j] * lower[j][i]).sum())
}

/// Compare models with intercepts and x2 versus x3 and x3sq on a common
/// independent sample. Source rows are `[y, x2, x3, x2sq, x3sq]`.
pub fn fit_poisson_vuong(source: &[[f64; 5]]) -> Result<PoissonVuongComparison, StatsError> {
  if !(6..=MAX_POISSON_VUONG_ROWS).contains(&source.len()) {
    return Err(StatsError::InvalidEstimation(
      "Poisson Vuong comparison requires 6 through 10000 complete rows".into(),
    ));
  }
  if source.iter().flatten().any(|x| !x.is_finite()) {
    return Err(StatsError::NonFiniteValue("Poisson Vuong input".into()));
  }
  let zero = vec![0.0; source.len()];
  let joint_design = source
    .iter()
    .map(|r| vec![1.0, r[1], r[2], r[4]])
    .collect::<Vec<_>>();
  qr_decompose_with_response(&joint_design, &zero)
    .map_err(|_| failed("the combined regressor design is rank deficient"))?;

  let f = fit(source, &["x2"], &[1])?;
  let g = fit(source, &["x3", "x3sq"], &[2, 4])?;
  let cov_f: [[f64; 2]; 2] = std::array::from_fn(|i| std::array::from_fn(|j| f.covariance[i][j]));
  let cov_g: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| g.covariance[i][j]));
  let lower_f = cholesky(&cov_f).map_err(|_| failed("first information inverse is unresolved"))?;
  let lower_g = cholesky(&cov_g).map_err(|_| failed("second information inverse is unresolved"))?;
  let bf = [f.coefficients[0].value, f.coefficients[1].value];
  let bg = [
    g.coefficients[0].value,
    g.coefficients[1].value,
    g.coefficients[2].value,
  ];

  let mut rows = Vec::with_capacity(source.len());
  let mut whitened = Vec::with_capacity(source.len());
  let (mut lr, mut correction) = (0.0, 0.0);
  for (i, &[y, x2, x3, _, x3sq]) in source.iter().enumerate() {
    let mean_f = f.fitted_means[i];
    let mean_g = g.fitted_means[i];
    let eta_f = bf[0] + bf[1] * x2;
    let eta_g = bg[0] + bg[1] * x3 + bg[2] * x3sq;
    let log_ratio = y * (eta_f - eta_g) - (mean_f - mean_g);
    let f_scores = [y - mean_f, (y - mean_f) * x2];
    let g_scores = [y - mean_g, (y - mean_g) * x3, (y - mean_g) * x3sq];
    let [sf0, sf1] = f_scores;
    let [sg0, sg1, sg2] = g_scores;
    let scores = [sf0, sf1, sg0, sg1, sg2];
    let mut scaled = whiten(f_scores, &lower_f).to_vec();
    scaled.extend(whiten(g_scores, &lower_g));
    if !log_ratio.is_finite() || scaled.iter().any(|value| !value.is_finite()) {
      return Err(failed("row log ratio or score is nonfinite"));
    }
    whitened.push(scaled);
    add_compensated(&mut lr, &mut correction, log_ratio);
    rows.push(PoissonVuongRow {
      mean_f,
      mean_g,
      log_ratio,
      scores,
    });
  }
  let n = source.len() as f64;
  let omega_squared = rows
    .iter()
    .map(|row| (row.log_ratio - lr / n).powi(2))
    .sum::<f64>()
    / n;
  if !omega_squared.is_finite() {
    return Err(failed("log likelihood ratio variance is nonfinite"));
  }

  let covariance = std::array::from_fn(|i| {
    std::array::from_fn(|j| whitened.iter().map(|row| row[i] * row[j]).sum())
  });
  let (mut author_weights, vectors) = symmetric_eigen(covariance)?;
  let residual_tolerance = 64.0 * f64::EPSILON * author_weights[4];
  if author_weights[0] < -residual_tolerance {
    return Err(failed(
      "whitened score covariance is numerically indefinite",
    ));
  }
  author_weights = author_weights.map(|value| value.max(0.0));

  // In the eigenbasis of the whitened score covariance C, form
  // sqrt(C) J sqrt(C). AB and BA share their spectrum even when C is singular.
  let roots = author_weights.map(f64::sqrt);
  let signs = [1.0, 1.0, -1.0, -1.0, -1.0];
  let signed = std::array::from_fn(|i| {
    std::array::from_fn(|j| {
      let inner = (0..5)
        .map(|k| vectors[k][i] * signs[k] * vectors[k][j])
        .sum::<f64>();
      roots[i] * roots[j] * inner
    })
  });
  let (signed_eigenvalues, _) = symmetric_eigen(signed)?;
  if author_weights[0] < 0.0
    || signed_eigenvalues
      .iter()
      .any(|value| !value.powi(2).is_finite())
  {
    return Err(failed("score spectrum lies outside the numerical range"));
  }
  Ok(PoissonVuongComparison {
    models: [f, g],
    rows,
    lr,
    omega_squared,
    signed_eigenvalues,
    author_weights,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn poisson_vuong_eigenvalues_preserve_sign_and_multiplicity() {
    let mut matrix = [[0.0; 5]; 5];
    matrix[0][0] = 1.0;
    matrix[1][1] = 1.0;
    matrix[0][1] = 2.0;
    matrix[1][0] = 2.0;
    matrix[2][2] = -2.0;
    matrix[3][3] = -2.0;
    matrix[4][4] = 4.0;
    assert_eq!(
      symmetric_eigen(matrix).unwrap().0,
      [-2.0, -2.0, -1.0, 3.0, 4.0]
    );
  }

  #[test]
  fn poisson_vuong_allows_coincident_fits_with_a_zero_score_eigenvalue() {
    let source: Vec<_> = (0..16)
      .map(|i| {
        let x2 = f64::from((i / 2) % 2);
        let x3 = f64::from((i / 2) % 3);
        [f64::from(2 * (i % 2)), x2, x3, x2 * x2, x3 * x3]
      })
      .collect();
    let comparison = fit_poisson_vuong(&source).unwrap();
    assert!(comparison.omega_squared < 1e-24);
    assert!(comparison.author_weights[0] < 1e-12);
  }

  #[test]
  fn poisson_vuong_rejects_a_nested_design() {
    let source: Vec<_> = (0..8)
      .map(|i| {
        let x = f64::from(i);
        [f64::from(i + 1), x, x, x * x, x * x]
      })
      .collect();
    assert!(
      fit_poisson_vuong(&source)
        .unwrap_err()
        .to_string()
        .contains("combined regressor")
    );
  }
}
