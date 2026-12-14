//! Grambsch–Therneau tests for one time interaction per Cox covariate.
//! Reuse the final partial-likelihood sweep. Only compact test summaries are retained,
//! without a second fit or a matrix of observations by failure times.
use super::*;
use crate::matrix::scaled_cholesky;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoxTimeScale {
  Identity,
  Log,
  Rank,
  Km,
}

const SCALES: [CoxTimeScale; 4] = [
  CoxTimeScale::Identity,
  CoxTimeScale::Log,
  CoxTimeScale::Rank,
  CoxTimeScale::Km,
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxPhTerm {
  pub name: String,
  pub statistic: f64,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxPhTest {
  #[serde(default, skip_serializing_if = "CoxTies::is_breslow")]
  pub ties: CoxTies,
  pub time_scale: CoxTimeScale,
  pub observation_count: usize,
  pub failure_count: usize,
  pub distinct_failure_times: usize,
  pub statistic: f64,
  pub degrees_of_freedom: usize,
  pub p_value: f64,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub terms: Vec<CoxPhTerm>,
}

/// A singular time interaction must not prevent use of the fitted model
/// or a diagnostic with a different time transform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxPhDiagnostics {
  reports: Vec<(CoxTimeScale, Result<CoxPhTest, String>)>,
}

impl CoxResult {
  pub fn ph_test(&self, scale: CoxTimeScale, detail: bool) -> Result<CoxPhTest, StatsError> {
    if self.robust || self.cluster_variable.is_some() {
      return Err(invalid(
        "PH score tests require model-based information, without robust or cluster()",
      ));
    }
    if self.predictor_names.is_empty() {
      return Err(invalid("PH score tests require at least one predictor"));
    }
    let multiple = if let Some(s) = &self.strata {
      let mut times = s
        .levels
        .iter()
        .flat_map(|l| l.baseline.iter().map(|b| b.time));
      times.next().is_some_and(|first| times.any(|t| t != first))
    } else {
      self.baseline.len() >= 2
    };
    if !multiple {
      return Err(invalid(
        "PH score tests require at least two distinct failure times",
      ));
    }
    let result = self
      .ph_diagnostics
      .as_ref()
      .and_then(|d| d.reports.iter().find(|(key, _)| *key == scale))
      .ok_or_else(|| invalid("the retained fit lacks PH diagnostics"))?;
    let mut report = result.1.as_ref().map_err(|reason| failed(reason))?.clone();
    if !detail {
      report.terms.clear();
    }
    Ok(report)
  }
}

struct Moments {
  score: Vec<f64>,
  score_c: Vec<f64>,
  cross: Vec<Vec<f64>>,
  cross_c: Vec<Vec<f64>>,
  time: Vec<Vec<f64>>,
  time_c: Vec<Vec<f64>>,
}

impl Moments {
  fn new(p: usize) -> Self {
    let matrix = vec![vec![0.; p]; p];
    Self {
      score: vec![0.; p],
      score_c: vec![0.; p],
      cross: matrix.clone(),
      cross_c: matrix.clone(),
      time: matrix.clone(),
      time_c: matrix,
    }
  }

  fn report(
    &self,
    info: &[Vec<f64>],
    p: &CoxProblem,
    scale: CoxTimeScale,
    knots: usize,
    ties: CoxTies,
  ) -> Result<CoxPhTest, StatsError> {
    let k = self.score.len();
    let mut a = vec![vec![0.; 2 * k]; 2 * k];
    for i in 0..k {
      for j in 0..=i {
        a[i][j] = info[i][j];
        a[k + i][j] = self.cross[i][j];
        a[k + j][i] = self.cross[i][j];
        a[k + i][k + j] = self.time[i][j];
      }
    }
    // Standardize both blocks before the pivot guard. Only the lower
    // triangle is used. The first k nuisance scores vanish under H0.
    let sd = (0..2 * k).map(|i| a[i][i].sqrt()).collect::<Vec<_>>();
    if sd.iter().any(|v| !v.is_finite() || *v == 0.) {
      return Err(failed("no variation for a PH time interaction"));
    }
    for i in 0..2 * k {
      for j in 0..=i {
        a[i][j] = a[i][j] / sd[i] / sd[j];
        a[j][i] = a[i][j];
      }
    }
    let l = scaled_cholesky(&a, "PH time interactions")
      .map_err(|_| failed("time interactions are not jointly identifiable"))?;
    let mut white = vec![0.; k];
    let mut terms = Vec::with_capacity(k);
    for i in 0..k {
      let row = &l[k + i];
      let u = self.score[i] / sd[k + i];
      // The bottom-right Cholesky block factors the Schur complement.
      // A single interaction conditions on the k base slopes alone.
      let variance = row[k..=k + i].iter().map(|x| x * x).sum::<f64>();
      let statistic = u * u / variance;
      let p_value = chi_square_tail(statistic, 1);
      if !statistic.is_finite() || !p_value.is_finite() {
        return Err(failed("unrepresentable PH score test"));
      }
      terms.push(CoxPhTerm {
        name: p.predictor_names[i].clone(),
        statistic,
        p_value,
      });
      let previous = (0..i).map(|j| white[j] * row[k + j]).sum::<f64>();
      white[i] = (u - previous) / row[k + i];
    }
    let statistic = white.iter().map(|x| x * x).sum::<f64>();
    let p_value = chi_square_tail(statistic, k);
    if !statistic.is_finite() || !p_value.is_finite() {
      return Err(failed("unrepresentable global PH score test"));
    }
    Ok(CoxPhTest {
      ties,
      time_scale: scale,
      observation_count: p.time.len(),
      failure_count: p.events.iter().filter(|&&d| d == 1.).count(),
      distinct_failure_times: knots,
      statistic,
      degrees_of_freedom: k,
      p_value,
      terms,
    })
  }
}

pub(super) struct Accumulator {
  // All groups use the same pooled time transform, with separate risk sets.
  times: Vec<f64>,
  weights: Vec<[f64; 4]>,
  index: usize,
  moments: [Moments; 4],
}

impl Accumulator {
  pub(super) fn new(p: &CoxProblem, order: &[usize], entry: Option<&[f64]>) -> Self {
    let mut times = Vec::new();
    let mut weights = Vec::new();
    let mut counts = Vec::new();
    let mut log_survival = 0.0f64;
    let mut starts = entry.unwrap_or_default().to_vec();
    starts.sort_by(f64::total_cmp);
    let mut i = 0;
    let mut first = None;
    while i < order.len() {
      let t = p.time[order[i]];
      let mut end = i;
      let mut d = 0;
      while end < order.len() && p.time[order[end]] == t {
        d += usize::from(p.events[order[end]] == 1.);
        end += 1;
      }
      if d > 0 {
        times.push(t);
        let first = *first.get_or_insert(t);
        let relative = (t - first) / first;
        let log = if relative.is_finite() {
          relative.ln_1p()
        } else {
          t.ln() - first.ln()
        };
        // Average ranks include censored rows. KM uses F(t-) before
        // failures and censors at t, with strict entry < t.
        weights.push([
          t - first,
          log,
          (i + 1 + end) as f64 / 2.,
          -log_survival.exp_m1(),
        ]);
        counts.push(d as f64);
        let entered = if entry.is_some() {
          starts.partition_point(|&x| x < t)
        } else {
          order.len()
        };
        let risk = entered - i;
        log_survival += (-(d as f64) / (risk as f64)).ln_1p();
      }
      i = end;
    }
    // Affine rescaling leaves the score tests invariant. Normalize
    // before centering to avoid overflow on large time units.
    let last = weights.len() - 1;
    for j in 0..4 {
      let start = weights[0][j];
      let range = weights[last][j] - start;
      for row in &mut weights {
        row[j] = if range > 0. {
          (row[j] - start) / range
        } else {
          0.
        };
      }
      let center = weights
        .iter()
        .zip(&counts)
        .map(|(g, d)| g[j] * d)
        .sum::<f64>()
        / counts.iter().sum::<f64>();
      for row in &mut weights {
        row[j] -= center;
      }
    }
    Self {
      times,
      index: 0,
      weights,
      moments: std::array::from_fn(|_| Moments::new(p.predictor_names.len())),
    }
  }

  pub(super) fn begin(&mut self, time: f64) {
    self.index = self.times.partition_point(|&t| t < time);
    debug_assert_eq!(self.times[self.index], time);
  }

  pub(super) fn score(&mut self, j: usize, residual: f64) {
    for (m, g) in self.moments.iter_mut().zip(self.weights[self.index]) {
      add_compensated(&mut m.score[j], &mut m.score_c[j], g * residual);
    }
  }

  pub(super) fn information(&mut self, i: usize, j: usize, value: f64) {
    for (m, g) in self.moments.iter_mut().zip(self.weights[self.index]) {
      add_compensated(&mut m.cross[i][j], &mut m.cross_c[i][j], g * value);
      add_compensated(&mut m.time[i][j], &mut m.time_c[i][j], g * g * value);
    }
  }

  pub(super) fn finish(self, info: &[Vec<f64>], p: &CoxProblem, ties: CoxTies) -> CoxPhDiagnostics {
    let reports = SCALES
      .into_iter()
      .zip(self.moments)
      .map(|(scale, m)| {
        (
          scale,
          m.report(info, p, scale, self.weights.len(), ties)
            .map_err(|e| e.to_string()),
        )
      })
      .collect();
    CoxPhDiagnostics { reports }
  }
}
