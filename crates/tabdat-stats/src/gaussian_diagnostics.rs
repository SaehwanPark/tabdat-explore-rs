use serde::{Deserialize, Serialize};

use crate::normal_quantile;

pub const GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT: usize = 4;
pub const GAUSSIAN_DIAGNOSTIC_PARAMETERS: [&str; 9] = [
  "mean_y",
  "mean_x1",
  "mean_x2",
  "sd_y",
  "sd_x1",
  "sd_x2",
  "cor_y_x1",
  "cor_y_x2",
  "cor_x1_x2",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianDiagnosticMetrics {
  pub r_hat: Option<f64>,
  pub ess_bulk: Option<f64>,
  pub ess_tail: Option<f64>,
}

#[derive(Debug)]
pub struct GaussianImputationDiagnostics {
  pub traces: Vec<Vec<[f64; 9]>>,
  pub metrics: [GaussianDiagnosticMetrics; 9],
}

pub(crate) fn split(chains: &[Vec<f64>]) -> Vec<Vec<f64>> {
  let half = chains[0].len() / 2;
  chains
    .iter()
    .flat_map(|chain| [&chain[..half], &chain[chain.len() - half..]])
    .map(<[f64]>::to_vec)
    .collect()
}

fn rank_normalize(chains: &[Vec<f64>]) -> Vec<Vec<f64>> {
  let values = chains.iter().flatten().copied().collect::<Vec<_>>();
  let mut order = (0..values.len()).collect::<Vec<_>>();
  order.sort_unstable_by(|&left, &right| values[left].total_cmp(&values[right]));
  let mut scores = vec![0.0; values.len()];
  let mut start = 0;
  while start < order.len() {
    let end =
      start + order[start..].partition_point(|&index| values[index] == values[order[start]]);
    let average_rank = (start + 1 + end) as f64 / 2.0;
    let score = normal_quantile((average_rank - 0.375) / (values.len() as f64 + 0.25));
    for &index in &order[start..end] {
      scores[index] = score;
    }
    start = end;
  }
  scores
    .chunks_exact(chains[0].len())
    .map(<[f64]>::to_vec)
    .collect()
}

pub(crate) fn mean(xs: &[f64]) -> f64 {
  let anchor = xs[0];
  anchor + xs.iter().map(|x| x - anchor).sum::<f64>() / xs.len() as f64
}

pub(crate) fn sample_variance(xs: &[f64], center: f64) -> f64 {
  xs.iter().map(|x| (x - center).powi(2)).sum::<f64>() / (xs.len() - 1) as f64
}

fn chain_variance(chains: &[Vec<f64>]) -> (Vec<f64>, f64, f64) {
  let size = chains[0].len() as f64;
  let centers = chains.iter().map(|chain| mean(chain)).collect::<Vec<_>>();
  let within = chains
    .iter()
    .zip(&centers)
    .map(|(chain, center)| sample_variance(chain, *center))
    .sum::<f64>()
    / chains.len() as f64;
  let total = (size - 1.0) / size * within + sample_variance(&centers, mean(&centers));
  (centers, within, total)
}

fn split_rhat(chains: &[Vec<f64>]) -> Option<f64> {
  let (_, within, total) = chain_variance(chains);
  (within > 0.0).then(|| (total / within).sqrt())
}

// Direct biased within-chain autocovariances usually need only a few lags.
// Long, poorly mixing traces can otherwise demand quadratic work. Return an
// unavailable ESS instead of reporting a truncated, potentially optimistic one.
pub(crate) fn effective_size(chains: &[Vec<f64>]) -> Option<f64> {
  effective_size_bounded(chains, 200_000_000)
}

fn effective_size_bounded(chains: &[Vec<f64>], max_products: usize) -> Option<f64> {
  let size = chains[0].len();
  let samples = size * chains.len();
  let (centers, within, total) = chain_variance(chains);
  if total <= 0.0 {
    return None;
  }
  let centered = chains
    .iter()
    .zip(centers)
    .map(|(chain, center)| chain.iter().map(|x| x - center).collect::<Vec<_>>())
    .collect::<Vec<_>>();
  let autocorrelation = |lag: usize| {
    let covariance = centered
      .iter()
      .map(|chain| {
        chain
          .iter()
          .zip(&chain[lag..])
          .map(|(a, b)| a * b)
          .sum::<f64>()
      })
      .sum::<f64>()
      / samples as f64;
    1.0 - (within - covariance) / total
  };

  // Geyer's initial-positive and initial-monotone sequences, with the
  // antithetic end correction and cap used by posterior::ess_bulk/ess_tail.
  let mut rho = vec![0.0; size];
  let mut even = 1.0;
  let max_lag = max_products / samples;
  if max_lag < 1 {
    return None;
  }
  let mut odd = autocorrelation(1);
  rho[0] = even;
  rho[1] = odd;
  let mut lag = 0;
  while lag + 5 < size && even + odd > 0.0 {
    lag += 2;
    if lag + 1 > max_lag {
      return None;
    }
    even = autocorrelation(lag);
    odd = autocorrelation(lag + 1);
    if even + odd >= 0.0 {
      rho[lag] = even;
      rho[lag + 1] = odd;
    }
  }
  if even > 0.0 {
    rho[lag] = even;
  }
  for pair in (2..lag).step_by(2) {
    let previous = rho[pair - 2] + rho[pair - 1];
    if rho[pair] + rho[pair + 1] > previous {
      rho[pair] = previous / 2.0;
      rho[pair + 1] = previous / 2.0;
    }
  }
  let tau = -1.0 + 2.0 * rho[..lag.max(1)].iter().sum::<f64>() + rho[lag];
  Some(samples as f64 / tau.max(1.0 / (samples as f64).log10()))
}

pub(crate) fn quantile(ordered: &[f64], fraction: f64) -> f64 {
  let position = (ordered.len() - 1) as f64 * fraction;
  let lower = position.floor() as usize;
  let weight = position.fract();
  ordered[lower] * (1.0 - weight) + ordered[position.ceil() as usize] * weight
}

pub(crate) fn diagnostic(chains: &[Vec<f64>]) -> GaussianDiagnosticMetrics {
  let mut ordered = chains.iter().flatten().copied().collect::<Vec<_>>();
  ordered.sort_unstable_by(f64::total_cmp);
  let median = quantile(&ordered, 0.5);
  let map = |f: &dyn Fn(f64) -> f64| -> Vec<Vec<f64>> {
    chains
      .iter()
      .map(|chain| chain.iter().copied().map(f).collect())
      .collect()
  };
  let bulk = rank_normalize(&split(chains));
  let folded = rank_normalize(&split(&map(&|value| (value - median).abs())));
  let r_hat = split_rhat(&bulk)
    .zip(split_rhat(&folded))
    .map(|(location, scale)| location.max(scale));
  let lower = quantile(&ordered, 0.05);
  let upper = quantile(&ordered, 0.95);
  let lower_ess = effective_size(&split(&map(&|value| f64::from(u8::from(value <= lower)))));
  let upper_ess = effective_size(&split(&map(&|value| f64::from(u8::from(value >= upper)))));
  GaussianDiagnosticMetrics {
    r_hat,
    ess_bulk: effective_size(&bulk),
    ess_tail: lower_ess
      .zip(upper_ess)
      .map(|(lower, upper)| lower.min(upper)),
  }
}

pub(super) fn summarize_traces(traces: &[Vec<[f64; 9]>]) -> [GaussianDiagnosticMetrics; 9] {
  std::array::from_fn(|index| {
    let chains = traces
      .iter()
      .map(|chain| chain.iter().map(|draw| draw[index]).collect::<Vec<_>>())
      .collect::<Vec<_>>();
    diagnostic(&chains)
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_work_bound_never_truncates_a_positive_ess_sequence() {
    let chains = vec![(0..100).map(|i| i as f64).collect::<Vec<_>>(); 2];
    assert_eq!(effective_size_bounded(&chains, 100), None);
    assert_eq!(effective_size_bounded(&chains, 200 * 4), None);
    let result = effective_size(&chains);
    assert!(result.is_some());
    assert_eq!(effective_size_bounded(&chains, 200 * 100), result);
  }

  #[test]
  fn split_rank_diagnostics_match_r_posterior() {
    // R posterior 1.8.1 on these same four 101-draw columns. The odd middle
    // draw is excluded from split chains, with folds and tails set before splitting.
    let expected = [
      [0.9959046622452293, 323.1260013704945, 301.2310544811676],
      [1.767366972410935, 6.536326360802051, 38.06322529011602],
      [1.387437337322661, 268.4533003592207, 43.89546062852838],
      [1.047598803219026, 57.60655829609804, 58.25773033913147],
      [1.018855638091936, 602.0859279684297, 215.0844253628529],
    ];
    for (case, expected) in expected.into_iter().enumerate() {
      let chains = (1..=4)
        .map(|chain| {
          let mut previous = 0.0;
          (1..=101)
            .map(|i| {
              let base = ((i * i * (7 + 2 * chain) + i * (17 + 3 * chain) + 31 * chain) % 199)
                as f64
                / 199.0
                - 0.5;
              match case {
                0 => base,
                1 => base + chain as f64 * 0.35,
                2 => {
                  if chain == 4 {
                    base * 6.0
                  } else {
                    base
                  }
                }
                3 => {
                  previous = base + 0.85 * previous;
                  previous
                }
                _ => ((i * i + chain * i) % 7) as f64,
              }
            })
            .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
      let metrics = diagnostic(&chains);
      let actual = [metrics.r_hat, metrics.ess_bulk, metrics.ess_tail];
      for (actual, expected) in actual.into_iter().zip(expected) {
        let actual = actual.unwrap();
        assert!(
          (actual - expected).abs() < 2e-10 * expected,
          "case {case}: {actual} vs {expected}"
        );
      }
    }
    assert_eq!(
      diagnostic(&vec![vec![25.0; 101]; 4]),
      GaussianDiagnosticMetrics {
        r_hat: None,
        ess_bulk: None,
        ess_tail: None,
      }
    );
  }
}
