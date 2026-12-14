//! Exact conditional likelihood without enumerating subsets. State j sums
//! paths selecting j events among the rows processed so far.

use super::{StatsError, failed};
use crate::conditional_subsets::{Moment, Subsets, combine};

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
  let mut state = Subsets::new(count, p);
  for &index in rows {
    let row = &x[index];
    let observed = (y[index] == 1.0) == (sign > 0.0);
    state.push(row, super::dot(row, beta), sign, observed);
  }
  let result = state.into_last();
  if !result.is_finite() {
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
