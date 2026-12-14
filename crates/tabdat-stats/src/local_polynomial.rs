//! Epanechnikov local constant and local linear regression at a fixed bandwidth.
use crate::StatsError;
use crate::matrix::add_compensated;

pub const MAX_LOCAL_ROWS: usize = 50_000;
pub const MAX_LOCAL_PAIRS: usize = 25_000_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalPolynomialPoint {
  pub neighbors: usize,
  pub mean: Option<f64>,
  pub se: Option<f64>,
  pub slope: Option<f64>,
  pub slope_se: Option<f64>,
}

impl LocalPolynomialPoint {
  fn empty(neighbors: usize) -> Self {
    Self {
      neighbors,
      mean: None,
      se: None,
      slope: None,
      slope_se: None,
    }
  }
}

fn sum(values: impl Iterator<Item = f64>) -> f64 {
  let (mut total, mut correction) = (0., 0.);
  for x in values {
    add_compensated(&mut total, &mut correction, x);
  }
  total
}

/// Keep finite source pairs and finite evaluation locations separate. The
/// caller owns missing-value alignment. Tied grid points reuse the same fit.
pub fn local_polynomial(
  source: &[(f64, f64)],
  grid: &[f64],
  bandwidth: f64,
  degree: u8,
) -> Result<Vec<LocalPolynomialPoint>, StatsError> {
  if source.is_empty()
    || grid.is_empty()
    || degree > 1
    || !bandwidth.is_finite()
    || bandwidth <= 0.
    || source.len() > MAX_LOCAL_ROWS
    || grid.len() > MAX_LOCAL_ROWS
  {
    return Err(StatsError::InvalidEstimation(format!(
      "local regression needs 1..{MAX_LOCAL_ROWS} observations and locations, positive finite bandwidth and degree 0 or 1"
    )));
  }
  if source.iter().any(|(x, y)| !x.is_finite() || !y.is_finite())
    || grid.iter().any(|t| !t.is_finite())
  {
    return Err(StatsError::NonFiniteValue(
      "local regression requires finite values".into(),
    ));
  }
  let mut points = source.to_vec();
  points.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
  let mut index = (0..grid.len()).collect::<Vec<_>>();
  index.sort_unstable_by(|&i, &j| grid[i].total_cmp(&grid[j]));
  let groups = || index.chunk_by(|i, j| grid[*i] == grid[*j]);
  if groups().count().saturating_mul(source.len()) > MAX_LOCAL_PAIRS {
    return Err(StatsError::InvalidEstimation(format!(
      "local regression supports at most {MAX_LOCAL_PAIRS} observation and distinct-location pairs"
    )));
  }
  let mut output = vec![LocalPolynomialPoint::empty(0); grid.len()];
  let mut work = Vec::with_capacity(source.len());
  for range in groups() {
    let target = grid[range[0]];
    work.clear();
    for &(x, y) in &points {
      let distance = x - target;
      if distance.abs() < bandwidth {
        // This factorization retains a positive weight next to a boundary.
        // The common kernel constant cancels from the fit and HC1 variance.
        let u = distance.abs() / bandwidth;
        let weight = ((bandwidth - distance.abs()) / bandwidth) * (1. + u);
        work.push((distance, y, weight));
      }
    }
    let value = fit_window(&mut work, degree)?;
    for &i in range {
      output[i] = value;
    }
  }
  Ok(output)
}

// Convert from the window's normalized outcome and predictor units. A wide
// response range can overflow a product even if the slope is representable.
fn rescale_slope(coef: f64, scale: f64, width: f64) -> f64 {
  let product = coef * scale;
  if product.is_normal() || coef == 0. {
    product / width
  } else {
    let ratio = scale / width;
    if ratio.is_normal() {
      coef * ratio
    } else {
      coef / width * scale
    }
  }
}

fn fit_window(
  work: &mut [(f64, f64, f64)],
  degree: u8,
) -> Result<LocalPolynomialPoint, StatsError> {
  let n = work.len();
  let mut result = LocalPolynomialPoint::empty(n);
  let p = usize::from(degree) + 1;
  if n < p {
    return Ok(result);
  }
  let max_x = work.iter().map(|r| r.0.abs()).fold(0., f64::max);
  let max_y = work.iter().map(|r| r.1.abs()).fold(0., f64::max);
  if degree == 1 && max_x == 0. {
    return Ok(result);
  }
  let scale = if max_y == 0. { 1. } else { max_y };
  for (x, y, _) in work.iter_mut() {
    *x = if degree == 1 { *x / max_x } else { 0. };
    *y /= scale;
  }
  let sw = sum(work.iter().map(|r| r.2));
  let mx = sum(work.iter().map(|(x, _, w)| w * x)) / sw;
  let my = sum(work.iter().map(|(_, y, w)| w * y)) / sw;
  let sxx = sum(work.iter().map(|(x, _, w)| w * (x - mx).powi(2)));
  let slope = if degree == 1 {
    // The centered, scaled design needs two numerically distinct columns.
    if sxx <= 64. * f64::EPSILON * sw {
      return Ok(result);
    }
    sum(work.iter().map(|(x, y, w)| w * (x - mx) * (y - my))) / sxx
  } else {
    0.
  };
  result.mean = Some((my - slope * mx) * scale);
  if degree == 1 {
    result.slope = Some(rescale_slope(slope, scale, max_x));
  }
  if n > p {
    // Equivalent-kernel row for the intercept and, for degree one, the
    // derivative. Use the same window's residuals for both HC1 estimates.
    let mut v0 = 0_f64;
    let mut v1 = 0_f64;
    for &(x, y, w) in work.iter() {
      let residual = (y - my) - slope * (x - mx);
      let l1 = if degree == 1 { w * (x - mx) / sxx } else { 0. };
      let l0 = w / sw - mx * l1;
      v0 = v0.hypot(l0 * residual);
      v1 = v1.hypot(l1 * residual);
    }
    let adjustment = (n as f64 / (n - p) as f64).sqrt();
    result.se = Some(v0 * adjustment * scale);
    if degree == 1 {
      result.slope_se = Some(rescale_slope(v1 * adjustment, scale, max_x));
    }
  }
  if [result.mean, result.se, result.slope, result.slope_se]
    .into_iter()
    .flatten()
    .any(|v| !v.is_finite())
  {
    return Err(StatsError::EstimationFailed(
      "unrepresentable local polynomial estimate or uncertainty".into(),
    ));
  }
  Ok(result)
}
