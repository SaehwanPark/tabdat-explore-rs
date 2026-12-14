//! Cyclic coordinate descent for Lasso and elastic net.
//! Center and normalize within training rows only. Adjust penalty weights
//! to keep the objective defined in the supplied covariate units.
use crate::{StatsError, matrix::add_compensated, panel_means::average};

pub(crate) const MAX_ROWS: usize = 100_000;
pub(crate) const MAX_COLUMNS: usize = 128;
const MAX_ITERATIONS: usize = 10_000;
const TOLERANCE: f64 = 1e-12;

pub(crate) fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

pub(crate) fn sum(values: impl Iterator<Item = f64>) -> f64 {
  let (mut s, mut c) = (0., 0.);
  for v in values {
    add_compensated(&mut s, &mut c, v);
  }
  s
}

pub(crate) fn dot(x: &[f64], y: &[f64]) -> f64 {
  sum(x.iter().zip(y).map(|(a, b)| a * b))
}

pub(crate) struct LassoFit {
  pub slopes: Vec<f64>,
  pub center: f64,
  pub sweeps: usize,
  pub kkt_error: f64,
}

/// Training-only Gram matrix shared by nuisance responses. Indices refer
/// to complete observations in original order.
pub(crate) struct TrainingDesign {
  rows: Vec<usize>,
  constant: bool,
  means: Vec<f64>,
  scales: Vec<f64>,
  columns: Vec<Vec<f64>>,
  gram: Vec<Vec<f64>>,
}

/// Training response projected onto the same normalized design. Reused
/// only for penalties on this response and these rows.
pub(crate) struct TrainingResponse {
  center: f64,
  xy: Vec<f64>,
}

impl TrainingDesign {
  pub fn new(x: &[Vec<f64>], rows: Vec<usize>, constant: bool) -> Result<Self, StatsError> {
    let n = rows.len();
    let p = x[0].len();
    if n == 0 {
      return Err(StatsError::EmptySample);
    }
    let mut means = vec![0.; p];
    let mut scales = vec![0.; p];
    let mut columns = Vec::with_capacity(p);
    let mut gram = vec![vec![0.; p]; p];
    for j in 0..p {
      if constant {
        means[j] = average(rows.iter().map(|&i| x[i][j]))?;
      }
      let mut col = rows.iter().map(|&i| x[i][j] - means[j]).collect::<Vec<_>>();
      let scale = col.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);
      if !scale.is_finite() {
        return Err(invalid("nonfinite training column scale"));
      }
      // A constant centered column has the unique penalized solution zero.
      scales[j] = if scale > 0. { scale } else { 1. };
      for v in &mut col {
        *v /= scales[j];
      }
      columns.push(col);
      for i in 0..=j {
        let entry = dot(&columns[i], &columns[j]) / n as f64;
        gram[j][i] = entry;
        gram[i][j] = entry;
      }
    }
    Ok(Self {
      rows,
      constant,
      means,
      scales,
      columns,
      gram,
    })
  }

  pub fn predict(&self, fit: &LassoFit, x: &[f64]) -> f64 {
    fit.center
      + sum(
        fit
          .slopes
          .iter()
          .zip(x)
          .zip(&self.means)
          .map(|((&b, &v), &m)| b * (v - m)),
      )
  }

  pub fn lasso(&self, y: &[f64], alpha: f64, work: &mut usize) -> Result<LassoFit, StatsError> {
    self.elastic_net(y, alpha, 0., work)
  }

  /// Minimize RSS/(2n) + l1 * |b|_1 + l2 * |b|²/2 in input units.
  /// Positive l1 is required. Pure ridge uses the shared spectral solver.
  pub fn elastic_net(
    &self,
    y: &[f64],
    l1: f64,
    l2: f64,
    work: &mut usize,
  ) -> Result<LassoFit, StatsError> {
    self.solve(&self.response(y)?, l1, l2, work)
  }

  pub fn response(&self, y: &[f64]) -> Result<TrainingResponse, StatsError> {
    let n = self.rows.len() as f64;
    let center = if self.constant {
      average(self.rows.iter().map(|&i| y[i]))?
    } else {
      0.
    };
    let response = self.rows.iter().map(|&i| y[i] - center).collect::<Vec<_>>();
    let xy = self
      .columns
      .iter()
      .map(|c| dot(c, &response) / n)
      .collect::<Vec<_>>();
    Ok(TrainingResponse { center, xy })
  }

  pub fn solve(
    &self,
    response: &TrainingResponse,
    l1: f64,
    l2: f64,
    work: &mut usize,
  ) -> Result<LassoFit, StatsError> {
    let p = self.columns.len();
    let xy = &response.xy;
    let center = response.center;
    let penalty = self.scales.iter().map(|s| l1 / s).collect::<Vec<_>>();
    let quadratic = self.scales.iter().map(|s| (l2 / s) / s).collect::<Vec<_>>();
    if quadratic
      .iter()
      .any(|v| !v.is_finite() || (l2 > 0. && *v <= 0.))
    {
      return Err(invalid("quadratic penalty out of range"));
    }
    if !xy.iter().all(|v| v.is_finite()) || penalty.iter().any(|v| !v.is_finite() || *v <= 0.) {
      return Err(invalid("penalty or cross-product out of range"));
    }
    let mut beta = vec![0.; p];
    let size = xy
      .iter()
      .map(|v| v.abs())
      .fold(0.0_f64, f64::max)
      .max(f64::MIN_POSITIVE);
    for sweeps in 1..=MAX_ITERATIONS {
      *work = work
        .checked_sub(p * p)
        .ok_or_else(|| invalid("coordinate descent work limit exceeded"))?;
      for j in 0..p {
        let norm = self.gram[j][j];
        if norm == 0. {
          continue;
        }
        let score = xy[j] - dot(&self.gram[j], &beta) + norm * beta[j];
        beta[j] = score.signum() * (score.abs() - penalty[j]).max(0.) / (norm + quadratic[j]);
        if !score.is_finite() || !beta[j].is_finite() {
          return Err(invalid("nonfinite Lasso step"));
        }
      }
      // Check every active and inactive coordinate after a full sweep,
      // including any changes induced by later correlated columns.
      let mut kkt_error = 0.0_f64;
      for j in 0..p {
        let gradient = dot(&self.gram[j], &beta) - xy[j] + quadratic[j] * beta[j];
        if !gradient.is_finite() {
          return Err(invalid("nonfinite Lasso gradient"));
        }
        let violation = if beta[j] == 0. {
          (gradient.abs() - penalty[j]).max(0.)
        } else {
          (gradient + penalty[j] * beta[j].signum()).abs()
        };
        kkt_error = kkt_error.max(violation / size);
      }
      if kkt_error <= TOLERANCE {
        let slopes = beta
          .iter()
          .zip(&self.scales)
          .map(|(v, s)| v / s)
          .collect::<Vec<_>>();
        if !slopes.iter().all(|v| v.is_finite()) {
          return Err(invalid("nonfinite Lasso coefficient"));
        }
        return Ok(LassoFit {
          slopes,
          center,
          sweeps,
          kkt_error,
        });
      }
    }
    Err(StatsError::EstimationFailed(
      "Lasso did not satisfy coordinate optimality within 10000 sweeps".into(),
    ))
  }
}
