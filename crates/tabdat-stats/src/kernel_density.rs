//! Unweighted Epanechnikov density for a histogram's exact finite sample.
use crate::error::StatsError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KernelDensityPoint {
  pub x: f64,
  pub density: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KernelDensityResult {
  pub kernel: String,
  pub bandwidth: f64,
  pub points: Vec<KernelDensityPoint>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("kdensity {message}"))
}

// Type 7 interpolation on the expanded, ordered observations. The caller
// validates positive frequencies and the total before computing either rank.
fn quartile(sample: &[(f64, usize)], n: usize, numerator: usize) -> f64 {
  let rank = (n - 1) * numerator;
  let i = rank / 4;
  let mut start = 0;
  for (index, &(x, count)) in sample.iter().enumerate() {
    let end = start + count;
    if i < end {
      return if i + 1 == end && !rank.is_multiple_of(4) {
        x + (sample[index + 1].0 - x) * ((rank % 4) as f64 / 4.0)
      } else {
        x
      };
    }
    start = end;
  }
  unreachable!("quartile rank is inside the validated sample")
}

/// Evaluate a unit-variance Epanechnikov kernel over the shown histogram
/// range. Frequencies compress identical observations, never bin midpoints.
/// Use one alignment unit for continuous data or one per discrete bin so
/// every displayed integer is a vertex. No boundary correction or rescaling.
pub fn epanechnikov_density(
  sample: &[(f64, usize)],
  lower: f64,
  upper: f64,
  alignment: usize,
) -> Result<KernelDensityResult, StatsError> {
  let span = upper - lower;
  if !span.is_finite() || span <= 0.0 || !(1..=512).contains(&alignment) {
    return Err(invalid(
      "requires a finite increasing plotting range and 1 to 512 units",
    ));
  }
  if sample.len() < 2 {
    return Err(invalid(
      "requires at least two distinct finite observations",
    ));
  }
  let mut n = 0usize;
  let mut previous = f64::NEG_INFINITY;
  for &(value, count) in sample {
    if !(lower..=upper).contains(&value) || value <= previous || count == 0 {
      return Err(invalid(
        "requires ordered distinct values in range with positive counts",
      ));
    }
    n = n
      .checked_add(count)
      .filter(|total| *total <= usize::MAX / 4)
      .ok_or_else(|| invalid("sample size is unrepresentable"))?;
    previous = value;
  }

  // Scale before squaring to keep large offsets out of the sample variance.
  let scaled = |x: f64| (x - lower) / span;
  let mean = sample
    .iter()
    .map(|&(x, count)| scaled(x) * count as f64)
    .sum::<f64>()
    / n as f64;
  let variance = sample
    .iter()
    .map(|&(x, count)| (scaled(x) - mean).powi(2) * count as f64)
    .sum::<f64>()
    / (n - 1) as f64;
  let sd = variance.sqrt() * span;
  let iqr = quartile(sample, n, 3) - quartile(sample, n, 1);
  let scale = if iqr > 0.0 { sd.min(iqr / 1.349) } else { sd };
  let bandwidth = 0.9 * scale * (n as f64).powf(-0.2);
  let radius = 5.0_f64.sqrt() * bandwidth;
  if !radius.is_finite() || radius <= 0.0 || !(0.75 / radius).is_finite() {
    return Err(invalid("bandwidth is unrepresentable"));
  }

  // At least six intervals per kernel radius avoid missing narrow modes.
  // Use an even number per unit to include each discrete centre exactly.
  let multiple = 2 * alignment;
  let needed = (span / radius * 6.0).ceil().max(512.0);
  if needed > 16384.0 {
    return Err(invalid("bandwidth is too small for the displayed range"));
  }
  let intervals = (needed as usize).div_ceil(multiple) * multiple;
  let mut points: Vec<KernelDensityPoint> = Vec::with_capacity(intervals + 1);
  for i in 0..=intervals {
    let x = if i == intervals {
      upper
    } else if span == alignment as f64 {
      lower + i as f64 / (intervals / alignment) as f64
    } else {
      lower + span * (i as f64 / intervals as f64)
    };
    if !x.is_finite() || (i > 0 && x <= points[i - 1].x) {
      return Err(invalid(
        "grid points are indistinguishable at this precision",
      ));
    }
    points.push(KernelDensityPoint { x, density: 0.0 });
  }
  for &(value, count) in sample {
    let weight = (count as f64 / n as f64) * (0.75 / radius);
    let start = points.partition_point(|p| p.x - value <= -radius);
    for p in &mut points[start..] {
      let delta = p.x - value;
      if delta >= radius {
        break;
      }
      p.density += weight * (1.0 - (delta / radius).powi(2));
    }
  }
  if points.iter().any(|p| !p.density.is_finite()) {
    return Err(invalid("density is unrepresentable"));
  }
  Ok(KernelDensityResult {
    kernel: "epanechnikov".to_owned(),
    bandwidth,
    points,
  })
}
