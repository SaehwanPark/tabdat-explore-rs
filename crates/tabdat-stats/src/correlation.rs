//! Listwise Pearson correlations and sample covariances. The caller
//! filters rows as a whole before adding a complete numeric observation.
use crate::{StatsError, matrix::add_compensated};

pub const MAX_CORRELATE_COLUMNS: usize = 64;
const MAX_PRODUCTS: usize = 200_000_000;

/// Shift by the first row and rescale each column as its range grows.
/// Welford's symmetric cross-product update uses O(k²) memory.
pub struct Scatter {
  count: usize,
  origin: Vec<f64>,
  scale: Vec<f64>,
  mean: Vec<f64>,
  delta: Vec<f64>,
  factor: Vec<f64>,
  cross: Vec<Vec<f64>>,
  correction: Vec<Vec<f64>>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

impl Scatter {
  pub fn new(columns: usize) -> Result<Self, StatsError> {
    if !(2..=MAX_CORRELATE_COLUMNS).contains(&columns) {
      return Err(invalid("expected 2 to 64 numeric variables"));
    }
    Ok(Self {
      count: 0,
      origin: vec![0.0; columns],
      scale: vec![0.0; columns],
      mean: vec![0.0; columns],
      delta: vec![0.0; columns],
      factor: vec![1.0; columns],
      cross: (1..=columns).map(|size| vec![0.0; size]).collect(),
      correction: (1..=columns).map(|size| vec![0.0; size]).collect(),
    })
  }

  pub fn count(&self) -> usize {
    self.count
  }

  pub fn push(&mut self, row: &[f64]) -> Result<(), StatsError> {
    let k = self.scale.len();
    if row.len() != k || row.iter().any(|x| !x.is_finite()) {
      return Err(invalid("one complete finite observation is required"));
    }
    if self.count >= MAX_PRODUCTS / (k * k) {
      return Err(invalid(
        "complete rows times squared variables exceeds 200000000",
      ));
    }
    self.count += 1;
    if self.count == 1 {
      self.origin.copy_from_slice(row);
      return Ok(());
    }

    let n = self.count as f64;
    for (i, &value) in row.iter().enumerate() {
      let difference = value - self.origin[i];
      // For opposite-sign extreme floats, scale before subtraction.
      let magnitude = if difference.is_finite() {
        difference.abs()
      } else {
        f64::MAX
      };
      let old = self.scale[i];
      let scale = old.max(magnitude);
      self.factor[i] = if scale == old { 1.0 } else { old / scale };
      self.scale[i] = scale;
      let x = if scale == 0.0 {
        0.0
      } else if difference.is_finite() {
        difference / scale
      } else {
        value / scale - self.origin[i] / scale
      };
      self.mean[i] *= self.factor[i];
      self.delta[i] = x - self.mean[i];
      self.mean[i] += self.delta[i] / n;
    }

    for i in 0..k {
      for j in 0..=i {
        let factor = self.factor[i] * self.factor[j];
        let sum = &mut self.cross[i][j];
        let correction = &mut self.correction[i][j];
        *sum *= factor;
        *correction *= factor;
        add_compensated(
          sum,
          correction,
          ((n - 1.0) / n) * self.delta[i] * self.delta[j],
        );
      }
    }
    Ok(())
  }

  /// A constant variable has zero covariance and undefined correlation,
  /// including its own diagonal. Other matrix entries remain available.
  pub fn finish(self, covariance: bool) -> Result<Vec<Vec<Option<f64>>>, StatsError> {
    if self.count < 2 {
      return Err(invalid("at least two complete rows are required"));
    }
    let k = self.scale.len();
    let mut matrix = vec![vec![None; k]; k];
    for (i, row) in self.cross.iter().enumerate() {
      for (j, &cross) in row.iter().enumerate() {
        let value = if covariance {
          let larger = self.scale[i].max(self.scale[j]);
          let smaller = self.scale[i].min(self.scale[j]);
          let value = (cross / (self.count - 1) as f64) * larger * smaller;
          if !value.is_finite() || (cross != 0.0 && value == 0.0) {
            return Err(invalid(
              "sample covariance is outside the represented range",
            ));
          }
          value
        } else if self.scale[i] == 0.0 || self.scale[j] == 0.0 {
          continue;
        } else if i == j {
          1.0
        } else {
          let correlation = cross / (self.cross[i][i].sqrt() * self.cross[j][j].sqrt());
          if !correlation.is_finite() || correlation.abs() > 1.0 + 1e-12 {
            return Err(invalid(
              "Pearson correlation is outside its numerical range",
            ));
          }
          correlation.clamp(-1.0, 1.0)
        };
        matrix[i][j] = Some(value);
        matrix[j][i] = Some(value);
      }
    }
    Ok(matrix)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn matrix(rows: &[[f64; 3]], covariance: bool) -> Vec<Vec<Option<f64>>> {
    let mut s = Scatter::new(3).unwrap();
    for row in rows {
      s.push(row).unwrap();
    }
    s.finish(covariance).unwrap()
  }

  #[test]
  fn centered_products_follow_base_r_and_column_order() {
    // R: x <- c(4,-2,7,3,8), y <- c(0,1,4,8,13), z <- c(7,7,9,1,-2)
    let rows = [
      [4., 0., 7.],
      [-2., 1., 7.],
      [7., 4., 9.],
      [3., 8., 1.],
      [8., 13., -2.],
    ];
    for (cov, expected) in [
      (
        false,
        [
          [1., 0.5926567233083496, -0.3264052643065544],
          [0.5926567233083496, 1., -0.8935283415206602],
          [-0.3264052643065544, -0.8935283415206602, 1.],
        ],
      ),
      (
        true,
        [[15.5, 12.5, -6.], [12.5, 28.7, -22.35], [-6., -22.35, 21.8]],
      ),
    ] {
      let actual = matrix(&rows, cov);
      for i in 0..3 {
        for j in 0..3 {
          assert_eq!(actual[i][j], actual[j][i]);
          assert!((actual[i][j].unwrap() - expected[i][j]).abs() < 2e-14);
        }
      }
    }
  }

  #[test]
  fn opposite_extremes_offsets_and_constant_columns_keep_defined_entries() {
    let m = f64::MAX;
    let rows = [[-m, 1e-260, 1.0], [0., 0., 1.0], [m, -1e-260, 1.0]];
    let a = matrix(&rows, false);
    assert!((a[0][1].unwrap() + 1.).abs() < 1e-14);
    assert_eq!(a[2], [None; 3]);
    let big = 1e16;
    let rows = [[big, 1., 2.], [big + 2., 2., 2.], [big + 4., 3., 2.]];
    let b = matrix(&rows, true);
    assert_eq!(b[0], [Some(4.), Some(2.), Some(0.)]);
    assert_eq!(b[2], [Some(0.); 3]);
    for scale in [m, 1e-260] {
      let mut s = Scatter::new(2).unwrap();
      for x in [-scale, 0., scale] {
        s.push(&[x, 1.]).unwrap();
      }
      assert!(s.finish(true).is_err());
    }
  }

  #[test]
  fn bad_width_nonfinite_short_and_excessive_samples_fail_closed() {
    for k in [0, 1, 65] {
      assert!(Scatter::new(k).is_err());
    }
    let mut s = Scatter::new(2).unwrap();
    for row in [vec![1.], vec![f64::NAN, 1.], vec![1., f64::INFINITY]] {
      assert!(s.push(&row).is_err());
    }
    assert_eq!(s.count(), 0);
    s.push(&[0., 1.]).unwrap();
    assert!(s.finish(false).is_err());
    let mut s = Scatter::new(64).unwrap();
    s.count = MAX_PRODUCTS / (64 * 64);
    assert!(s.push(&[1.; 64]).is_err());
  }
}
