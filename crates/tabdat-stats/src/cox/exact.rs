//! Conditional probability of the actual failing subset given its size.
//! Tied censors participate in the same risk set. Only the coefficient
//! likelihood changes. The ordinary Peto–Breslow curve uses those slopes.
use super::{StatsError, add_compensated, invalid};
use crate::conditional_subsets::Subsets;

/// With entry at zero every earlier risk set contains every later one.
/// Size the reusable table for the largest informative tie in this stratum.
pub(super) fn degree(order: &[usize], time: &[f64], events: &[f64]) -> usize {
  let mut risk = order.len();
  let mut max = 0;
  for knot in order.chunk_by(|&i, &j| time[i] == time[j]) {
    let d = knot.iter().filter(|&&i| events[i] == 1.).count();
    if d < risk {
      max = max.max(d);
    }
    risk -= knot.len();
  }
  max
}

/// Bound both scalar state updates and work on their packed derivatives
/// across all strata. Charge the zero-slope pass too, before allocating
/// any nonuniform table or starting Newton iterations.
pub(super) fn table(
  degree: usize,
  rows: usize,
  k: usize,
  uniform: bool,
  work: &mut usize,
) -> Result<Option<Subsets>, StatsError> {
  if degree < 2 || k == 0 {
    return Ok(None);
  }
  *work = work.saturating_add(rows.saturating_mul(degree));
  let width = 1 + k + k * (k + 1) / 2;
  if *work > 5_000_000 || work.saturating_mul(width) > 1_000_000_000 {
    return Err(invalid(
      "exactp exceeds 5000000 subset updates or 1000000000 packed moment updates per evaluation",
    ));
  }
  Ok((!uniform).then(|| Subsets::new(degree, k)))
}

/// At zero slopes each d-subset has the same probability. Neither the
/// binomial coefficient nor a product of exp(xb) need be representable.
pub(super) fn log_choose(n: usize, d: usize) -> f64 {
  let m = d.min(n - d);
  let (mut sum, mut c) = (0., 0.);
  for j in 1..=m {
    add_compensated(&mut sum, &mut c, ((n - m + j) as f64 / j as f64).ln());
  }
  sum
}
