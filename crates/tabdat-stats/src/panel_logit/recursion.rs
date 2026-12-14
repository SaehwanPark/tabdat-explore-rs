//! Exact conditional likelihood without enumerating subsets. State j sums
//! paths selecting j events among the rows processed so far.

use super::{StatsError, failed};

/// The two probabilities are computed separately, preserving small tails.
fn combine(skip: f64, take: f64) -> (f64, f64, f64) {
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
pub(super) struct Moment {
  pub log_denominator: f64,
  pub gradient: Vec<f64>,
  pub covariance: Vec<f64>,
}

/// Subtract the observed path from each row contribution. The selected
/// path then has log weight and gradient zero, even near separation.
/// Select failures with negated features when successes are the majority.
pub(super) fn moment(
  rows: &[usize],
  successes: usize,
  x: &[Vec<f64>],
  y: &[f64],
  beta: &[f64],
) -> Result<Moment, StatsError> {
  let p = beta.len();
  let count = successes.min(rows.len() - successes);
  let sign = if successes == count { 1.0 } else { -1.0 };
  let mut state = vec![
    Moment {
      log_denominator: 0.0,
      gradient: vec![0.0; p],
      covariance: vec![0.0; p * p]
    };
    count + 1
  ];
  let mut difference = vec![0.0; p];
  for (t, &index) in rows.iter().enumerate() {
    let row = &x[index];
    let eta = sign * super::dot(row, beta);
    let observed = (y[index] == 1.0) == (sign > 0.0);
    let skip = if observed { -1.0 } else { 0.0 };
    let take = if observed { 0.0 } else { 1.0 };
    for j in (1..=count.min(t + 1)).rev() {
      let (lower, upper) = state.split_at_mut(j);
      let previous = &lower[j - 1];
      let current = &mut upper[0];
      if j == t + 1 {
        current.clone_from(previous);
        current.log_denominator += take * eta;
        for (value, x) in current.gradient.iter_mut().zip(row) {
          *value += take * sign * x;
        }
        continue;
      }
      let (total, a, b) = combine(
        current.log_denominator + skip * eta,
        previous.log_denominator + take * eta,
      );
      current.log_denominator = total;
      for i in 0..p {
        let left = current.gradient[i] + skip * sign * row[i];
        let right = previous.gradient[i] + take * sign * row[i];
        difference[i] = left - right;
        current.gradient[i] = a * left + b * right;
      }
      // Law of total covariance, conditional on taking or skipping the row.
      for (i, di) in difference.iter().enumerate() {
        for (k, dk) in difference.iter().enumerate() {
          let pos = i * p + k;
          current.covariance[pos] =
            a * current.covariance[pos] + b * previous.covariance[pos] + a * b * di * dk;
        }
      }
    }
    state[0].log_denominator += skip * eta;
    for (value, x) in state[0].gradient.iter_mut().zip(row) {
      *value += skip * sign * x;
    }
  }
  let result = state.pop().expect("zero-event state always exists");
  if !result.log_denominator.is_finite()
    || result
      .gradient
      .iter()
      .chain(&result.covariance)
      .any(|v| !v.is_finite())
  {
    return Err(failed("nonfinite conditional moments"));
  }
  Ok(result)
}

/// Backward path probabilities give P(Y_it=1 | total successes, X_i).
/// The caller enforces the work bound on the number of prefix states.
pub(super) fn inclusion(indices: &[f64], successes: usize) -> Result<Vec<f64>, StatsError> {
  let n = indices.len();
  let m = successes.min(n - successes);
  let flip = successes != m;
  if m == 0 {
    return Ok(vec![f64::from(flip); n]);
  }
  let mut transitions = Vec::with_capacity(n);
  let mut total = vec![0.0; m + 1];
  for (t, &index) in indices.iter().enumerate() {
    let mut transition = vec![(1.0, 0.0); (t + 1).min(m) + 1];
    let eta = if flip { -index } else { index };
    for j in (1..transition.len()).rev() {
      // Subtract max(0, eta) from both paths. This keeps the modal path
      // at zero after centering and avoids losing small log-weight ratios.
      let take = total[j - 1] + eta.min(0.);
      let (value, a, b) = if j == t + 1 {
        (take, 0.0, 1.0)
      } else {
        combine(total[j] - eta.max(0.), take)
      };
      if !value.is_finite() {
        return Err(failed("nonfinite conditional probability recursion"));
      }
      total[j] = value;
      transition[j] = (a, b);
    }
    total[0] -= eta.max(0.);
    transitions.push(transition);
  }
  let mut probabilities = vec![0.0; n];
  let mut mass = vec![0.0; m + 1];
  mass[m] = 1.0;
  for (i, transition) in transitions.into_iter().enumerate().rev() {
    let mut previous = vec![0.0; m + 1];
    for (j, (a, b)) in transition.into_iter().enumerate() {
      let skip = a * mass[j];
      let take = b * mass[j];
      previous[j] += skip;
      if j > 0 {
        previous[j - 1] += take;
      }
      probabilities[i] += if flip { skip } else { take };
    }
    probabilities[i] = probabilities[i].clamp(0.0, 1.0);
    mass = previous;
  }
  let sum = probabilities.iter().sum::<f64>();
  if !sum.is_finite() || (sum - successes as f64).abs() > 1e-10 * n as f64 {
    return Err(failed(
      "conditional probabilities did not reproduce the event count",
    ));
  }
  Ok(probabilities)
}
