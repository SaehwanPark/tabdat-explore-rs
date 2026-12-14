//! Restricted cubic spline basis with explicit fixed knots.
//!
//! The first column is x. The other columns are the restricted truncated
//! cubic powers divided by the square of the full knot span. Use the raw x
//! scale so linear effects remain directly interpretable below the first knot.
use crate::StatsError;

pub const MAX_SPLINE_KNOTS: usize = 32;

#[derive(Debug, Clone)]
pub struct RestrictedCubicSpline {
  knots: Vec<f64>,
  span: f64,
}

// Multiply by a normalized distance (0 < length <= span). A tiny ratio can
// round to zero even when the final value of a long tail is representable.
fn scale(z: f64, length: f64, span: f64) -> f64 {
  let ratio = length / span;
  if ratio >= f64::MIN_POSITIVE || z.abs() <= 1. {
    z * ratio
  } else if span >= 1. {
    z / span * length
  } else {
    z * length / span
  }
}

impl RestrictedCubicSpline {
  pub fn new(knots: Vec<f64>) -> Result<Self, StatsError> {
    if !(3..=MAX_SPLINE_KNOTS).contains(&knots.len())
      || knots.iter().any(|x| !x.is_finite())
      || knots.windows(2).any(|pair| pair[0] >= pair[1])
    {
      return Err(StatsError::InvalidEstimation(format!(
        "a restricted cubic spline requires 3..{MAX_SPLINE_KNOTS} strictly increasing finite knots"
      )));
    }
    let span = knots[knots.len() - 1] - knots[0];
    if !span.is_finite() {
      return Err(StatsError::InvalidEstimation(
        "the knot span must be representable".into(),
      ));
    }
    Ok(Self { knots, span })
  }

  pub fn knots(&self) -> &[f64] {
    &self.knots
  }

  /// Evaluate one finite x without cubing large distances, subtracting nearly
  /// equal powers above the last knot or dividing by a squared span.
  pub fn evaluate(&self, x: f64) -> Result<Vec<f64>, StatsError> {
    if !x.is_finite() {
      return Err(StatsError::NonFiniteValue(
        "spline source must be finite".into(),
      ));
    }
    let n = self.knots.len();
    let a = self.knots[n - 2];
    let b = self.knots[n - 1];
    let width = b - a;
    let mut columns = Vec::with_capacity(n - 1);
    columns.push(x);
    for &c in &self.knots[..n - 2] {
      let delta = a - c;
      let u = delta / self.span;
      let value = if x <= c {
        0.
      } else if x <= a {
        let h = x - c;
        let normalized = h / self.span;
        h * normalized * normalized
      } else if x < b {
        // d^3 + 3d^2 w + 3d w^2 - d w^3/(b-a), d=a-c, w=x-a.
        let w = x - a;
        let v = w / self.span;
        (delta * u) * u + 3. * ((delta * u) * v) + (3. - w / width) * ((delta * v) * v)
      } else {
        // The restricted cubic is exactly affine beyond b. Multiply each
        // distance by the normalized slope factor before adding large terms.
        let span = b - c;
        let scaled = |z| scale(scale(z, span, self.span), delta, self.span);
        let tail = if (x - b).is_finite() {
          scaled(x - b)
        } else {
          scaled(x) - scaled(b)
        };
        scaled(span) + scaled(width) + 3. * tail
      };
      if !value.is_finite() {
        return Err(StatsError::EstimationFailed(
          "unrepresentable restricted cubic basis value".into(),
        ));
      }
      columns.push(value);
    }
    Ok(columns)
  }
}
