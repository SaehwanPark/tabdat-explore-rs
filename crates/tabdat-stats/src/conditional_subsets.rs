//! Conditional logit normalizers and their first two derivatives.
//! State j represents all j-subsets of the prefix seen so far. A single
//! pass can serve many nested Cox risk sets with different failure counts.

/// The two probabilities are computed separately, preserving small tails.
pub(crate) fn combine(skip: f64, take: f64) -> (f64, f64, f64) {
  if skip >= take {
    let ratio = (take - skip).exp();
    (
      skip + ratio.ln_1p(),
      1.0 / (1.0 + ratio),
      ratio / (1.0 + ratio),
    )
  } else {
    let ratio = (skip - take).exp();
    (
      take + ratio.ln_1p(),
      ratio / (1.0 + ratio),
      1.0 / (1.0 + ratio),
    )
  }
}

#[derive(Clone)]
pub(crate) struct Moment {
  pub log_denominator: f64,
  pub gradient: Vec<f64>,
  // Lower triangle of the covariance of the selected covariate sum.
  covariance: Vec<f64>,
}

impl Moment {
  pub fn covariance(&self, i: usize, j: usize) -> f64 {
    let row = i.max(j);
    self.covariance[row * (row + 1) / 2 + i.min(j)]
  }

  pub fn is_finite(&self) -> bool {
    self.log_denominator.is_finite()
      && self
        .gradient
        .iter()
        .chain(&self.covariance)
        .all(|x| x.is_finite())
  }
}

pub(crate) struct Subsets {
  states: Vec<Moment>,
  difference: Vec<f64>,
  seen: usize,
}

impl Subsets {
  pub fn new(degree: usize, p: usize) -> Self {
    let zero = Moment {
      log_denominator: 0.,
      gradient: vec![0.; p],
      covariance: vec![0.; p * (p + 1) / 2],
    };
    Self {
      states: vec![zero; degree + 1],
      difference: vec![0.; p],
      seen: 0,
    }
  }

  pub fn get(&self, count: usize) -> &Moment {
    debug_assert!(count <= self.seen);
    &self.states[count]
  }

  pub fn into_last(mut self) -> Moment {
    self.states.pop().expect("zero-event state always exists")
  }

  /// A negative sign selects the complementary outcome. Subtracting an
  /// observed path from both branches is optional and common to all subsets.
  pub fn push(&mut self, row: &[f64], eta: f64, sign: f64, observed: bool) {
    let skip = if observed { -sign } else { 0. };
    let take = if observed { 0. } else { sign };
    let diff = &mut self.difference;
    self.seen += 1;
    // Descend so that both branches still describe the preceding prefix.
    for j in (1..=self.seen.min(self.states.len() - 1)).rev() {
      let (lower, upper) = self.states.split_at_mut(j);
      let previous = &lower[j - 1];
      let current = &mut upper[0];
      if j == self.seen {
        // Only the all-selected path can reach this cell. Its covariance is zero.
        current.log_denominator = previous.log_denominator + take * eta;
        for ((out, &x), &old) in current.gradient.iter_mut().zip(row).zip(&previous.gradient) {
          *out = old + take * x;
        }
        continue;
      }
      let (total, a, b) = combine(
        current.log_denominator + skip * eta,
        previous.log_denominator + take * eta,
      );
      current.log_denominator = total;
      for i in 0..row.len() {
        let left = current.gradient[i] + skip * row[i];
        let right = previous.gradient[i] + take * row[i];
        diff[i] = left - right;
        current.gradient[i] = a * left + b * right;
      }
      // Total covariance conditional on taking or skipping the new row.
      let mut start = 0;
      for (i, &di) in diff.iter().enumerate() {
        let end = start + i + 1;
        let between = a * b * di;
        let current_row = &mut current.covariance[start..end];
        let previous_row = &previous.covariance[start..end];
        for ((c, &old), &dk) in current_row.iter_mut().zip(previous_row).zip(&diff[..=i]) {
          *c = a * *c + b * old + between * dk;
        }
        start = end;
      }
    }
    if observed {
      self.states[0].log_denominator += skip * eta;
      for (value, x) in self.states[0].gradient.iter_mut().zip(row) {
        *value += skip * x;
      }
    }
  }
}
