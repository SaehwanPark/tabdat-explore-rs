//! Log likelihood, scores and negative Hessian in the count index,
//! logit index and (for NB2) log alpha. The entire joint matrix is
//! needed even when reporting a single equation.
use super::*;
use crate::nb2::{CountCache, log_ratio_remainder, softplus};

pub(super) struct Evaluation {
  pub ll: f64,
  pub gradient: Vec<f64>,
  pub information: Vec<Vec<f64>>,
  pub scores: Vec<Vec<f64>>,
}

struct Row {
  ll: f64,
  score: [f64; 3],
  info: [[f64; 3]; 3],
}

struct Distribution<'a> {
  factorial: &'a [f64],
  hurdle: bool,
  nb: Option<(f64, f64, CountCache)>,
}

impl<'a> Distribution<'a> {
  fn new(design: &'a Design, b: &[f64]) -> Option<Self> {
    let nb = if design.nb {
      let a = *b.last()?;
      if !a.is_finite() || a.abs() >= 12.0 {
        return None;
      }
      let r = (-a).exp();
      Some((a, r, CountCache::new(design.factorial.len() - 1, r)))
    } else {
      None
    };
    Some(Self {
      factorial: &design.factorial,
      hurdle: design.hurdle,
      nb,
    })
  }

  // Log mass, count score and negative curvature, dispersion score and
  // negative curvature, then the off-diagonal information.
  fn count(&self, y: usize, eta: f64, mu: f64) -> (f64, f64, f64, f64, f64, f64) {
    let count = y as f64;
    if let Some((a, r, cache)) = &self.nb {
      let total = r + mu;
      let q = mu / total;
      let ratio = softplus(eta + a);
      let remainder = log_ratio_remainder(q, ratio);
      let s = (count - mu) * (r / total);
      let cross = q * s;
      (
        cache.log_coefficient[y] - count * softplus(-a - eta) - r * ratio,
        s,
        mu * (r / total) * ((r + count) / total),
        cache.score_sum[y] + r * remainder - count * q,
        r * remainder + cross - cache.curvature_sum[y],
        cross,
      )
    } else {
      (
        count * eta - mu - self.factorial[y],
        count - mu,
        mu,
        0.0,
        0.0,
        0.0,
      )
    }
  }

  fn row(&self, y: usize, eta: f64, zeta: f64) -> Option<Row> {
    let lp = -softplus(-zeta);
    let lq = -softplus(zeta);
    let pi = lp.exp();
    let q = lq.exp();
    if !zeta.is_finite() {
      return None;
    }
    if self.hurdle && y == 0 {
      return Some(Row {
        ll: lq,
        score: [0., -pi, 0.],
        info: [[0.; 3], [0., pi * q, 0.], [0.; 3]],
      });
    }
    let mu = eta.exp();
    if !(mu > 0. && mu.is_finite()) {
      return None;
    }
    let (log_f, s, h, sa, ha, cross) = self.count(y, eta, mu);
    if self.hurdle {
      // For positive y, log f(y) - log(1-f(0)). With w=f(0)/(1-f(0))
      // the score is s_y+w*s_0 and the observed information is
      // I_y+w*I_0 - w*(1+w)*s_0*s_0'. The logit gate factors separately.
      let (lf0, s0, h0, sa0, ha0, cross0) = self.count(0, eta, mu);
      let mass = -lf0.exp_m1();
      let w = lf0.exp() / mass;
      let ll = lp + log_f - mass.ln();
      if !ll.is_finite() || !w.is_finite() {
        return None;
      }
      let ix = h + w * h0 - (w * s0) * ((1. + w) * s0);
      let ia = ha + w * ha0 - (w * sa0) * ((1. + w) * sa0);
      let xa = cross + w * cross0 - (w * s0) * ((1. + w) * sa0);
      return Some(Row {
        ll,
        score: [s + w * s0, q, sa + w * sa0],
        info: [[ix, 0., xa], [0., pi * q, 0.], [xa, 0., ia]],
      });
    }
    // For an observed zero, t and w are posterior probabilities of
    // the structural and count components. Evaluate both in log space.
    let (ll, t, w) = if y == 0 {
      let a = lq + log_f;
      let ll = lp.max(a) + (-(lp - a).abs()).exp().ln_1p();
      (ll, (lp - ll).exp(), (a - ll).exp())
    } else {
      (lq + log_f, 0.0, 1.0)
    };
    if !ll.is_finite() {
      return None;
    }
    // Conditional complete-data information minus the conditional
    // variance of the complete score. Off-diagonal blocks matter for zeros.
    let wt = t * w;
    let ix = w * h - wt * s * s;
    let iz = pi * q - wt;
    let ia = w * ha - wt * sa * sa;
    let xa = w * cross - wt * s * sa;
    Some(Row {
      ll,
      score: [w * s, t * q - w * pi, w * sa],
      info: [[ix, wt * s, xa], [wt * s, iz, wt * sa], [xa, wt * sa, ia]],
    })
  }
}

impl Design {
  pub(super) fn evaluate(&self, b: &[f64], keep_scores: bool) -> Option<Evaluation> {
    let dist = Distribution::new(self, b)?;
    let p = b.len();
    let mut output = Evaluation {
      ll: 0.0,
      gradient: vec![0.0; p],
      information: vec![vec![0.0; p]; p],
      scores: Vec::new(),
    };
    let mut err_ll = 0.0;
    let mut err_grad = vec![0.0; p];
    let mut err_info = vec![vec![0.0; p]; p];
    let mut score = vec![0.0; p];
    for (x, &y) in self.rows.iter().zip(&self.y) {
      let (eta, zeta) = self.indexes(x, b);
      let r = dist.row(y, eta, zeta)?;
      add_compensated(&mut output.ll, &mut err_ll, r.ll);
      for (i, &v) in x.iter().enumerate() {
        let a = self.axes[i];
        score[i] = v * r.score[a];
        add_compensated(&mut output.gradient[i], &mut err_grad[i], score[i]);
        for (j, &u) in x[..=i].iter().enumerate() {
          add_compensated(
            &mut output.information[i][j],
            &mut err_info[i][j],
            v * u * r.info[a][self.axes[j]],
          );
        }
      }
      if keep_scores {
        output.scores.push(score.clone());
      }
    }
    for i in 1..p {
      let (upper, rest) = output.information.split_at_mut(i);
      for (row, &v) in upper.iter_mut().zip(&rest[0]) {
        row[i] = v;
      }
    }
    (output.ll.is_finite()
      && output.gradient.iter().all(|x| x.is_finite())
      && output.information.iter().flatten().all(|x| x.is_finite()))
    .then_some(output)
  }

  pub(super) fn likelihood(&self, b: &[f64]) -> Option<f64> {
    let dist = Distribution::new(self, b)?;
    let mut ll = 0.0;
    let mut correction = 0.0;
    for (x, &y) in self.rows.iter().zip(&self.y) {
      let (eta, zeta) = self.indexes(x, b);
      add_compensated(&mut ll, &mut correction, dist.row(y, eta, zeta)?.ll);
    }
    ll.is_finite().then_some(ll)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn analytic_cross_blocks_and_zero_scores_match_off_optimum_differences() {
    let p = EstimationProblem::new(
      "y",
      vec!["x".into(), "z".into()],
      vec![0., 1., 2., 0., 0., 4., 1., 7., 0., 2.],
      (0..10).map(|i| vec![i as f64, (i % 3) as f64]).collect(),
    )
    .unwrap();
    for hurdle in [false, true] {
      for law in [ZeroInflatedLaw::Poisson, ZeroInflatedLaw::Nb2] {
        let d = Design::new(&p, 1, law, hurdle).unwrap();
        let mut b = vec![0.13, -0.51, 0.24, 0.41];
        if d.nb {
          b.push(-0.53);
        }
        let current = d.evaluate(&b, true).unwrap();
        let h = 1e-5;
        for j in 0..b.len() {
          let mut plus = b.clone();
          let mut minus = b.clone();
          plus[j] += h;
          minus[j] -= h;
          let a = d.evaluate(&plus, false).unwrap();
          let c = d.evaluate(&minus, false).unwrap();
          assert!(((a.ll - c.ll) / (2.0 * h) - current.gradient[j]).abs() < 1e-8);
          for i in 0..b.len() {
            let observed = (c.gradient[i] - a.gradient[i]) / (2.0 * h);
            assert!(
              (observed - current.information[i][j]).abs() < 1e-8,
              "{law:?} ({i},{j})"
            );
          }
        }
      }
    }
  }
}
