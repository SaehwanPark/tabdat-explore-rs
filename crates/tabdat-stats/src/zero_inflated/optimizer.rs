use super::*;
use crate::nb2::positive_inverse;

pub(super) struct Optimum {
  pub b: Vec<f64>,
  pub bread: Vec<Vec<f64>>,
  pub iterations: usize,
  pub score: f64,
  pub step: f64,
  pub ll: f64,
  pub converged_starts: usize,
}

fn max_abs(x: &[f64]) -> f64 {
  x.iter().map(|x| x.abs()).fold(0.0, f64::max)
}

impl Design {
  fn start(&self, second: bool) -> Vec<f64> {
    let n = self.y.len() as f64;
    let mut b = vec![0.0; self.axes.len()];
    if self.intercept {
      let zero_fraction = self.y.iter().filter(|&&y| y == 0).count() as f64 / n;
      let mean = self.y.iter().map(|&v| v as f64).sum::<f64>() / n;
      let pi = if self.hurdle {
        1. - zero_fraction
      } else {
        zero_fraction * if second { 0.12 } else { 0.75 }
      };
      b[0] = if self.hurdle {
        let positive_mean = mean / pi;
        (positive_mean - if second { 0.2 } else { 0.9 }).ln()
      } else {
        (mean / (1. - pi)).ln()
      };
      b[self.k] = pi.ln() - (-pi).ln_1p();
    } else if second {
      b[self.k] = -0.5;
      b[0] = 0.25;
    }
    if self.nb {
      b[self.end] = if second { 0.0 } else { -1.5 };
    }
    b
  }

  fn solve_from(&self, mut b: Vec<f64>, best_seen: &mut f64) -> Option<Optimum> {
    let n = self.y.len() as f64;
    for iterations in 1..=100 {
      let mut eval = self.evaluate(&b, false)?;
      *best_seen = best_seen.max(eval.ll);
      for value in &mut eval.gradient {
        *value /= n;
      }
      for v in eval.information.iter_mut().flatten() {
        *v /= n;
      }
      // An indefinite negative Hessian away from the solution is routine
      // for a mixture. Damping is allowed only for the search direction.
      let mut ridge = 0.0;
      let mut candidate = None;
      for _ in 0..18 {
        let mut h = eval.information.clone();
        for (i, row) in h.iter_mut().enumerate() {
          row[i] += ridge;
        }
        if let Some(mut inv) = positive_inverse(&h) {
          let step = multiply_vector(&inv, &eval.gradient).ok()?;
          let size = max_abs(&step);
          let score = max_abs(&eval.gradient);
          if !step.iter().all(|v| v.is_finite()) {
            return None;
          }
          // A tiny score alone can signify separation. Also require the
          // unpenalized Newton step, information and an interior dispersion.
          if ridge == 0.0 && score <= 1e-10 && size <= 1e-9 {
            if (self.nb && b[self.end].abs() >= 12.0 - 1e-6)
              || inv.iter().enumerate().any(|(j, row)| row[j] > 1e10)
            {
              return None;
            }
            for v in inv.iter_mut().flatten() {
              *v /= n;
            }
            return Some(Optimum {
              b,
              bread: inv,
              iterations,
              score,
              step: size,
              ll: eval.ll,
              converged_starts: 1,
            });
          }
          let improvement = dot(&eval.gradient, &step) * n;
          if improvement.is_finite() && improvement > 0.0 {
            let mut length = (4.0 / size).min(1.0);
            for _ in 0..32 {
              let trial = b
                .iter()
                .zip(&step)
                .map(|(b, s)| b + length * s)
                .collect::<Vec<_>>();
              if let Some(ll) = self.likelihood(&trial)
                && ll + 8.0 * f64::EPSILON * (1.0 + eval.ll.abs())
                  >= eval.ll + 1e-4 * length * improvement
              {
                candidate = Some(trial);
                break;
              }
              length *= 0.5;
            }
          }
          // A well-scaled direction that cannot improve the objective
          // cannot certify convergence by taking a tiny damped step.
          if candidate.is_some() || ridge == 0.0 {
            break;
          }
        }
        ridge = if ridge == 0.0 { 1e-8 } else { ridge * 10.0 };
      }
      b = candidate?;
    }
    None
  }

  pub(super) fn maximize(&self) -> Option<Optimum> {
    let mut best_seen = f64::NEG_INFINITY;
    let mut converged = 0;
    let mut best: Option<Optimum> = None;
    for second in [false, true] {
      if let Some(fit) = self.solve_from(self.start(second), &mut best_seen) {
        converged += 1;
        if best.as_ref().is_none_or(|prior| fit.ll > prior.ll) {
          best = Some(fit);
        }
      }
    }
    let mut best = best?;
    // A failed path can reveal a better boundary solution. Do not report
    // a worse interior optimum in that case.
    if best_seen - best.ll > 1e-10 * (1.0 + best.ll.abs()) {
      return None;
    }
    best.converged_starts = converged;
    Some(best)
  }
}
