//! Observed information in the scaled BFGS coordinates. Accumulate one
//! triangle in observation order and mirror it before the SPD solve.
use super::{ProbitTerms, StatsError, failed};
use crate::matrix::add_compensated;

pub(super) struct Information {
  values: Vec<Vec<f64>>,
  corrections: Vec<Vec<f64>>,
  // Reusable derivatives for one row, already multiplied by the scales.
  residual: Vec<f64>,
  index: Vec<f64>,
}

impl Information {
  pub(super) fn new(dim: usize) -> Self {
    Self {
      values: vec![vec![0.0; dim]; dim],
      corrections: vec![vec![0.0; dim]; dim],
      residual: vec![0.0; dim],
      index: vec![0.0; dim],
    }
  }

  fn add(&mut self, i: usize, j: usize, value: f64) {
    add_compensated(&mut self.values[i][j], &mut self.corrections[i][j], value);
  }

  pub(super) fn unselected(&mut self, z: &[f64], p: usize, scales: &[f64], tail: &ProbitTerms) {
    for (j, &x) in z.iter().enumerate() {
      self.index[p + j] = x * scales[p + j];
      for k in 0..=j {
        self.add(
          p + j,
          p + k,
          tail.curvature * self.index[p + j] * self.index[p + k],
        );
      }
    }
  }

  pub(super) fn selected(&mut self, row: SelectedRow<'_>, scales: &[f64]) {
    let SelectedRow {
      x,
      z,
      e,
      sigma,
      rho,
      complement,
      a,
      g,
      tail,
    } = row;
    let p = x.len();
    let l = p + z.len();
    let t = l + 1;
    let c = 1.0 / complement;
    let s = rho * c;
    // e = (y - X beta)/sigma, l = log sigma, t = atanh rho.
    // The CDF argument a = cosh(t) Z gamma + sinh(t) e has da/dt = g.
    // residual stores de, index stores da, and delta = -d Mills(a)/da.
    for j in 0..p {
      self.residual[j] = -x[j] * scales[j] / sigma;
      self.index[j] = s * self.residual[j];
    }
    for (j, &value) in z.iter().enumerate() {
      self.index[p + j] = c * value * scales[p + j];
    }
    self.residual[l] = -e * scales[l];
    self.index[l] = s * self.residual[l];
    self.index[t] = g * scales[t];

    // -d² log L = de de' + delta da da' + e d²e - Mills(a) d²a.
    for i in 0..=t {
      for j in 0..=i {
        self.add(
          i,
          j,
          self.residual[i] * self.residual[j] + tail.curvature * self.index[i] * self.index[j],
        );
      }
    }
    // d²e is nonzero only in the log-scale row/column. This includes
    // the log-scale diagonal once. Away from t, d²a = sinh(t) d²e.
    let weight = (e - tail.mills * s) * scales[l];
    for j in (0..p).chain([l]) {
      self.add(l, j, -weight * self.residual[j]);
    }
    // Mixed t derivatives of a are cosh(t) de + sinh(t) d(Z gamma).
    // The second t derivative is a itself.
    let weight = -tail.mills * scales[t];
    for j in (0..p).chain([l]) {
      self.add(t, j, weight * c * self.residual[j]);
    }
    for j in p..l {
      self.add(t, j, weight * rho * self.index[j]);
    }
    self.add(t, t, weight * a * scales[t]);
  }

  pub(super) fn finish(mut self) -> Result<Vec<Vec<f64>>, StatsError> {
    for i in 0..self.values.len() {
      for j in 0..=i {
        if !self.values[i][j].is_finite() {
          return Err(failed("joint observed information is not finite"));
        }
        self.values[j][i] = self.values[i][j];
      }
    }
    Ok(self.values)
  }
}

pub(super) struct SelectedRow<'a> {
  pub x: &'a [f64],
  pub z: &'a [f64],
  pub e: f64,
  pub sigma: f64,
  pub rho: f64,
  pub complement: f64,
  pub a: f64,
  pub g: f64,
  pub tail: &'a ProbitTerms,
}
