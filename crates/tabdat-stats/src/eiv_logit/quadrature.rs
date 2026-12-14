//! Conditional distribution of X* given W=w. A uniform prior on [0,1]
//! turns a Gaussian measurement density into a truncated Gaussian.
use super::{StatsError, failed};
use std::sync::OnceLock;

pub(super) const ORDER: usize = 64;
type Rule = Vec<(f64, f64)>;

fn legendre(x: f64, n: usize) -> (f64, f64) {
  let (mut prev, mut p) = (1., x);
  for k in 2..=n {
    let k = k as f64;
    (prev, p) = (p, ((2. * k - 1.) * x * p - (k - 1.) * prev) / k);
  }
  (p, n as f64 * (prev - x * p) / (1. - x * x))
}

fn rule(n: usize) -> Rule {
  let mut nodes = Vec::with_capacity(n);
  for j in 0..n / 2 {
    let mut x = (std::f64::consts::PI * (j as f64 + 0.75) / (n as f64 + 0.5)).cos();
    for _ in 0..16 {
      let (p, derivative) = legendre(x, n);
      let step = p / derivative;
      x -= step;
      if step.abs() < 2. * f64::EPSILON {
        break;
      }
    }
    let (_, derivative) = legendre(x, n);
    let weight = 2. / ((1. - x * x) * derivative.powi(2));
    nodes.push((-x, weight));
    nodes.push((x, weight));
  }
  nodes
}

pub(super) struct Conditional(Rule);

impl Conditional {
  pub fn new(w: f64, sd: f64, fine: bool) -> Result<Self, StatsError> {
    static BASIC: OnceLock<Rule> = OnceLock::new();
    static FINE: OnceLock<Rule> = OnceLock::new();
    let mode = w.clamp(0., 1.);
    let d = (w - mode).abs();
    if !w.is_finite() || !sd.is_finite() || sd < 0. || d > 12. * sd {
      return Err(failed(
        "proxy more than 12 measurement SDs outside [0,1] or invalid input",
      ));
    }
    if sd == 0. {
      return Ok(Self(vec![(w, 1.)]));
    }
    // Integrate to the endpoints or until log density falls by 80,
    // whichever is nearer. Rationalize the radius for a mode at an edge.
    let width = 160. * sd * sd;
    let radius = width / ((d * d + width).sqrt() + d);
    let left = (mode - radius).max(0.);
    let right = (mode + radius).min(1.);
    let nodes = if fine {
      FINE.get_or_init(|| rule(2 * ORDER))
    } else {
      BASIC.get_or_init(|| rule(ORDER))
    };
    let mut values = Vec::with_capacity(nodes.len());
    let mut mass = 0.;
    for &(z, weight) in nodes {
      let x = left + (right - left) * (1. + z) * 0.5;
      let a = (x - mode).abs();
      // Density relative to its maximum. The constant Jacobian cancels.
      let f = weight * (-0.5 * (a / sd) * ((a + 2. * d) / sd)).exp();
      mass += f;
      values.push((x, f));
    }
    if !mass.is_finite() || mass <= 0. {
      return Err(failed("could not normalize the latent density"));
    }
    for (_, weight) in &mut values {
      *weight /= mass;
    }
    Ok(Self(values))
  }

  pub fn moments(&self, b: [f64; 2]) -> Moments {
    let mut out = Moments::default();
    for &(x, prob) in &self.0 {
      let index = b[0] + b[1] * x;
      let t = (-index.abs()).exp();
      let high = 1. / (1. + t);
      let low = t * high;
      let (yes, no) = if index >= 0. {
        (high, low)
      } else {
        (low, high)
      };
      out.yes += prob * yes;
      out.no += prob * no;
      let d = prob * yes * no;
      out.grad[0] += d;
      out.grad[1] += d * x;
      let h = d * (no - yes);
      out.second[0] += h;
      out.second[1] += h * x;
      out.second[2] += h * x * x;
    }
    out
  }
}

#[derive(Default)]
pub(super) struct Moments {
  pub yes: f64,
  pub no: f64,
  pub grad: [f64; 2],
  /// Upper triangle of the Hessian of Pr(Y=1 | w), ordered 00,01,11.
  pub second: [f64; 3],
}

impl Moments {
  pub fn check(&self, other: &Self) -> Result<(), StatsError> {
    // Check both outcome tails separately, even if one rounds to one.
    for (a, b) in [(self.yes, other.yes), (self.no, other.no)] {
      if !a.is_finite() || !b.is_finite() || b <= 0. || (a - b).abs() > 1e-9 * b {
        return Err(failed("probability unresolved at doubled quadrature order"));
      }
    }
    let limit = 1e-9 * other.yes.min(other.no);
    if self
      .grad
      .iter()
      .chain(&self.second)
      .zip(other.grad.iter().chain(&other.second))
      .any(|(a, b)| !(a - b).is_finite() || (a - b).abs() > limit)
    {
      return Err(failed(
        "score or curvature unresolved at doubled quadrature order",
      ));
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn rule_integrates_moments_and_normalizes_extreme_truncation() {
    for n in [ORDER, ORDER * 2] {
      let nodes = rule(n);
      for power in 0..=20 {
        let expected = if power % 2 == 0 {
          2. / f64::from(power + 1)
        } else {
          0.
        };
        let actual = nodes.iter().map(|(x, w)| w * x.powi(power)).sum::<f64>();
        assert!((expected - actual).abs() < 4e-15);
      }
    }
    for sd in [0.0003, 0.01, 0.1, 2.8] {
      for w in [-11.9 * sd, 0., 0.5, 1., 1. + 11.9 * sd] {
        let row = Conditional::new(w, sd, false).unwrap();
        let fine = Conditional::new(w, sd, true).unwrap();
        let zero = row.moments([0., 0.]);
        assert!((zero.yes - 0.5).abs() < 1e-14);
        assert!((zero.grad[0] - 0.25).abs() < 1e-14);
        let b = [1., 2.];
        row.moments(b).check(&fine.moments(b)).unwrap();
      }
    }
  }
}
