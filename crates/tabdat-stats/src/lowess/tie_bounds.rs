//! Pointwise sensitivity of centered-rank fits to permutations at equal X.
use super::{LowessSmoothing, StatsError, smooth_lowess, stable_order, window_fit};
use std::ops::Range;

/// At each X, extrema over all its fitted ranks and all tie permutations.
/// Values are repeated for each row at that X in original order. Different
/// extrema can require different permutations. There is no sampling model.
#[derive(Debug, Clone, PartialEq)]
pub struct LowessTieBounds {
  pub lower: Vec<f64>,
  pub upper: Vec<f64>,
}

/// Keep the ordinary stable-order fit. Also find the pointwise range over
/// every possible ordering within each group of equal finite predictors.
pub fn smooth_lowess_with_tie_bounds(
  predictor: &[f64],
  outcome: &[f64],
  bandwidth: f64,
) -> Result<(LowessSmoothing, LowessTieBounds), StatsError> {
  let fit = smooth_lowess(predictor, outcome, bandwidth)?;
  let order = stable_order(predictor);
  let n = order.len();
  let k = fit.half_window;
  let mut sorted = order.clone();
  let mut groups = vec![0..0; n];
  let mut start = 0;
  while start < n {
    let mut end = start + 1;
    while end < n && predictor[order[start]] == predictor[order[end]] {
      end += 1;
    }
    if end > start + 1 {
      sorted[start..end].sort_unstable_by(|&i, &j| outcome[i].total_cmp(&outcome[j]));
    }
    groups[start..end].fill(start..end);
    start = end;
  }

  let mut lower = vec![0.; n];
  let mut upper = vec![0.; n];
  let mut window = Vec::with_capacity(n.min(2 * k + 1));
  for (i, &row) in order.iter().enumerate() {
    let mut lo = fit.values[row];
    let mut hi = lo;
    let left = i.saturating_sub(k);
    let end = n.min(i + k + 1);
    let first = &groups[left];
    let last = &groups[end - 1];
    // Equal X gives equal local-linear weights, even when an equivalent
    // weight is negative. Only a group cut by a window boundary can change
    // its contribution. Its selected sum is extremal at the smallest or
    // largest subset of the required size. Check at most four combinations,
    // treating a window inside one tie as a single subset choice.
    if k > 0 && (first.start < left || last.end > end) {
      let x = predictor[row];
      let radius = (predictor[order[left]] - x)
        .abs()
        .max((predictor[order[end - 1]] - x).abs());
      window.clear();
      window.extend_from_slice(&order[left..end]);
      let a = choices(&sorted, first, first.end.min(end) - left);
      let b = if first == last {
        vec![&sorted[0..0]]
      } else {
        choices(&sorted, last, end - last.start)
      };
      for prefix in a {
        window[..prefix.len()].copy_from_slice(prefix);
        for suffix in &b {
          let offset = window.len() - suffix.len();
          window[offset..].copy_from_slice(suffix);
          let v = window_fit(predictor, outcome, x, radius, &window)?;
          lo = lo.min(v);
          hi = hi.max(v);
        }
      }
    }
    let origin = order[groups[i].start];
    if row == origin {
      lower[origin] = lo;
      upper[origin] = hi;
    } else {
      lower[origin] = lower[origin].min(lo);
      upper[origin] = upper[origin].max(hi);
    }
  }
  for (i, &row) in order.iter().enumerate() {
    let origin = order[groups[i].start];
    lower[row] = lower[origin];
    upper[row] = upper[origin];
  }
  Ok((fit, LowessTieBounds { lower, upper }))
}

fn choices<'a>(sorted: &'a [usize], group: &Range<usize>, n: usize) -> Vec<&'a [usize]> {
  let items = &sorted[group.clone()];
  if n == items.len() {
    // The whole group already appears in the stable window.
    vec![&items[..0]]
  } else {
    vec![&items[..n], &items[items.len() - n..]]
  }
}
