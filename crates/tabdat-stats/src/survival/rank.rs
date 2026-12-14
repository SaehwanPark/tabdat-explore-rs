//! Conditional rank tests at the pooled failure times within each stratum.
//! Histories are validated by the caller before splitting them by fixed keys.
use super::{ExitKind, SurvivalInterval, invalid};
use crate::distributions::chi_square_tail;
use crate::matrix::{add_compensated, scaled_cholesky};
use crate::{MAX_COX_OBSERVATIONS, StatsError};
use serde::{Deserialize, Serialize};

pub const MAX_SURVIVAL_TEST_GROUPS: usize = 32;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurvivalTestMethod {
  Logrank,
  Wilcoxon,
  Tware,
  Peto,
}

impl SurvivalTestMethod {
  pub fn label(self) -> &'static str {
    match self {
      Self::Logrank => "Log-rank",
      Self::Wilcoxon => "Wilcoxon-Breslow-Gehan",
      Self::Tware => "Tarone-Ware",
      Self::Peto => "Peto-Peto-Prentice",
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RankInterval {
  pub interval: SurvivalInterval,
  pub group: usize,
  pub stratum: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurvivalTest {
  pub method: SurvivalTestMethod,
  pub strata_count: usize,
  pub failure_times: usize,
  pub informative_times: usize,
  pub observed: Vec<usize>,
  pub expected: Vec<f64>,
  pub score: Vec<f64>,
  pub covariance: Vec<Vec<f64>>,
  pub chi_square: f64,
  pub df: usize,
  pub p_value: f64,
}

#[derive(Default, Clone, Copy)]
struct Sum {
  value: f64,
  correction: f64,
}

impl Sum {
  fn add(&mut self, v: f64) {
    add_compensated(&mut self.value, &mut self.correction, v);
  }
}

struct Counts {
  method: SurvivalTestMethod,
  times: usize,
  informative: usize,
  observed: Vec<usize>,
  expected: Vec<Sum>,
  scores: Vec<Sum>,
  pairs: Vec<Vec<Sum>>,
}

impl Counts {
  fn stratum(&mut self, rows: &[RankInterval]) -> Result<(), StatsError> {
    let mut entries = rows.to_vec();
    entries.sort_unstable_by(|x, y| x.interval.entry.total_cmp(&y.interval.entry));
    let groups = self.observed.len();
    let mut risk = vec![0usize; groups];
    let mut events = vec![0; groups];
    let (mut start, mut enter) = (0, 0);
    let mut weight = 1.;
    while start < rows.len() {
      let t = rows[start].interval.exit;
      while enter < rows.len() && entries[enter].interval.entry < t {
        risk[entries[enter].group] += 1;
        enter += 1;
      }
      let mut end = start;
      events.fill(0);
      while end < rows.len() && rows[end].interval.exit == t {
        let r = rows[end];
        if r.interval.kind == ExitKind::Failure {
          events[r.group] += 1;
        }
        end += 1;
      }
      let d = events.iter().sum::<usize>();
      if d != 0 {
        self.times += 1;
        let n = (enter - start) as f64;
        let d = d as f64;
        weight = match self.method {
          SurvivalTestMethod::Logrank => 1.,
          SurvivalTestMethod::Wilcoxon => n,
          SurvivalTestMethod::Tware => n.sqrt(),
          // Modified pooled survivor THROUGH this failure time.
          SurvivalTestMethod::Peto => weight * (n + 1. - d) / (n + 1.),
        };
        if weight * weight < f64::MIN_POSITIVE {
          return Err(invalid("rank weight underflow"));
        }
        for i in 0..groups {
          self.observed[i] += events[i];
          self.expected[i].add(d * risk[i] as f64 / n);
          // Keep integer products exact until division, including d = n.
          let residual = n * events[i] as f64 - d * risk[i] as f64;
          self.scores[i].add((weight / n) * residual);
        }
        if d < n && risk.iter().filter(|&&v| v != 0).count() > 1 {
          self.informative += 1;
          // Pair contributions to the multivariate hypergeometric covariance.
          // Form the diagonal later from the same off-diagonal magnitudes.
          let factor = weight * weight * d * (n - d) / ((n - 1.) * n * n);
          for i in 1..groups {
            if risk[i] == 0 {
              continue;
            }
            for (j, &r) in risk[..i].iter().enumerate() {
              self.pairs[i][j].add(factor * risk[i] as f64 * r as f64);
            }
          }
        }
      }
      // Censorings and split records tied at t leave only after this test.
      for row in &rows[start..end] {
        risk[row.group] -= 1;
      }
      start = end;
    }
    Ok(())
  }
}

fn quadratic(score: &[f64], cov: &[Vec<f64>]) -> Result<f64, StatsError> {
  const SINGULAR: &str = "groups need connected, informative risk sets within strata";
  let scale = (0..score.len())
    .map(|i| cov[i][i].sqrt())
    .collect::<Vec<_>>();
  if scale.iter().any(|v| !v.is_finite() || *v <= 0.) {
    return Err(invalid(SINGULAR));
  }
  // Scores sum to zero. Omit the largest-variance component, scale the
  // remaining covariance to correlation, and evaluate ||L^-1 z||^2.
  let omit = (0..score.len())
    .max_by(|&i, &j| scale[i].total_cmp(&scale[j]))
    .unwrap();
  let keep = (0..score.len()).filter(|&i| i != omit).collect::<Vec<_>>();
  let corr = keep
    .iter()
    .map(|&i| {
      keep
        .iter()
        .map(|&j| cov[i][j] / scale[i] / scale[j])
        .collect()
    })
    .collect::<Vec<Vec<_>>>();
  let l = scaled_cholesky(&corr, "survival rank covariance").map_err(|_| invalid(SINGULAR))?;
  let mut z: Vec<f64> = Vec::with_capacity(keep.len());
  for (k, &i) in keep.iter().enumerate() {
    let fit = l[k].iter().zip(&z).map(|(v, x)| v * x).sum::<f64>();
    z.push((score[i] / scale[i] - fit) / l[k][k]);
  }
  Ok(z.iter().map(|x| x * x).sum())
}

/// Within a subject, group and stratum must be fixed and risk intervals
/// disjoint. The group index is zero-based. Stratum numbers may be sparse.
pub fn survival_test(
  rows: &[RankInterval],
  groups: usize,
  method: SurvivalTestMethod,
) -> Result<SurvivalTest, StatsError> {
  if !(2..=MAX_SURVIVAL_TEST_GROUPS).contains(&groups) {
    return Err(invalid("need 2 to 32 distinct comparison groups"));
  }
  if rows.is_empty() || rows.len() > MAX_COX_OBSERVATIONS {
    return Err(invalid("need 1 to 10000 risk intervals"));
  }
  for &r in rows {
    let x = r.interval;
    if r.group >= groups
      || !x.entry.is_finite()
      || !x.exit.is_finite()
      || x.entry < 0.
      || x.exit <= x.entry
    {
      return Err(invalid(
        "need valid group indices and finite 0 <= entry < exit",
      ));
    }
  }
  let mut sorted = rows.to_vec();
  sorted.sort_unstable_by(|a, b| {
    a.stratum
      .cmp(&b.stratum)
      .then_with(|| a.interval.exit.total_cmp(&b.interval.exit))
  });
  let mut v = Counts {
    method,
    times: 0,
    informative: 0,
    observed: vec![0; groups],
    expected: vec![Sum::default(); groups],
    scores: vec![Sum::default(); groups],
    pairs: vec![vec![Sum::default(); groups]; groups],
  };
  let mut strata_count = 0;
  for stratum in sorted.chunk_by(|a, b| a.stratum == b.stratum) {
    v.stratum(stratum)?;
    strata_count += 1;
  }
  if v.times == 0 {
    return Err(invalid("at least one failure is required"));
  }
  let mut covariance = vec![vec![0.; groups]; groups];
  for (i, row) in covariance.iter_mut().enumerate() {
    let mut diagonal = Sum::default();
    for (j, cell) in row.iter_mut().enumerate() {
      if i != j {
        let magnitude = v.pairs[i.max(j)][i.min(j)].value;
        *cell = -magnitude;
        diagonal.add(magnitude);
      }
    }
    row[i] = diagonal.value;
  }
  let score = v.scores.iter().map(|x| x.value).collect::<Vec<_>>();
  let chi_square = quadratic(&score, &covariance)?;
  let df = groups - 1;
  let p_value = chi_square_tail(chi_square, df);
  if !chi_square.is_finite() || !p_value.is_finite() {
    return Err(invalid("survival rank statistic unavailable"));
  }
  Ok(SurvivalTest {
    method,
    strata_count,
    failure_times: v.times,
    informative_times: v.informative,
    observed: v.observed,
    expected: v.expected.into_iter().map(|v| v.value).collect(),
    score,
    covariance,
    chi_square,
    df,
    p_value,
  })
}
