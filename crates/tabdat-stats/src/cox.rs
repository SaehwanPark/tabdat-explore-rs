//! Cox PH with Breslow, Efron or exact conditional ties and optional delayed entry and strata.
//! No intercept: the unspecified baseline absorbs every constant design direction.
#![allow(clippy::needless_range_loop)]

use crate::binary::{BinaryOmnibusWald, omnibus_wald};
use crate::distributions::chi_square_tail;
use crate::gaussian_mle::{Evaluation, Solution};
use crate::matrix::{add_compensated, qr_decompose_with_response};
use crate::{EstimationSample, StatsError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_COX_OBSERVATIONS: usize = 10_000;
pub const MAX_COX_PARAMETERS: usize = 64;
pub const MAX_COX_WORK: usize = 20_000_000;
const NORMAL_95: f64 = 1.959963984540054;

mod strata;
use strata::Group;
pub use strata::{CoxBaseline, CoxStrata, CoxStratum};
mod efron;
mod exact;
pub use efron::CoxTies;
mod ph;
pub use ph::{CoxPhDiagnostics, CoxPhTerm, CoxPhTest, CoxTimeScale};
mod interval;
mod kp;
pub use interval::{CoxSampling, cox_predict_interval};
mod uncertainty;
pub use kp::CoxKpBaselineStep;
pub use uncertainty::{CoxBaselineCurve, CoxBaselineEstimate};

/// Unlike a location-model EstimationProblem, Cox admits zero predictors and
/// forbids an intercept. These owned values are the already retained finite sample.
#[derive(Debug, Clone, PartialEq)]
pub struct CoxProblem {
  pub time_variable: String,
  pub failure_variable: String,
  pub predictor_names: Vec<String>,
  pub time: Vec<f64>,
  pub events: Vec<f64>,
  pub design_matrix: Vec<Vec<f64>>,
  pub sample: Option<EstimationSample>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoxOptions {
  pub robust: bool,
  pub max_iterations: usize,
}
impl Default for CoxOptions {
  fn default() -> Self {
    Self {
      robust: false,
      max_iterations: 200,
    }
  }
}
pub type CoxEstimate = crate::NormalEstimate;
/// Failure-time knots only; all same-time failures AND censors are at risk.
/// Natural-scale NULL means unrepresentable, not a missing fitted log baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxBaselineStep {
  /// At an Efron tie, the effective jump for a failing row's compensator.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub log_failure_increment: Option<f64>,
  pub time: f64,
  pub risk_count: usize,
  pub event_count: usize,
  pub log_increment: f64,
  pub increment: Option<f64>,
  pub log_cumulative_hazard: f64,
  pub cumulative_hazard: Option<f64>,
  pub survival: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxResult {
  #[serde(default, skip_serializing_if = "CoxTies::is_breslow")]
  pub ties: CoxTies,
  /// When present, all reference values and baselines live on their strata.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub strata: Option<CoxStrata>,
  /// Time-interaction score summaries. Held in session state only.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ph_diagnostics: Option<CoxPhDiagnostics>,
  /// Optional slope display, omitted from retained fits and ordinary reports.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub hazard_ratios: Option<Vec<crate::HazardRatio>>,
  /// True for an stset declaration with no failure indicator.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub all_failures: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub entry_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_count: Option<usize>,
  pub time_variable: String,
  pub failure_variable: String,
  pub predictor_names: Vec<String>,
  pub robust: bool,
  pub observation_count: usize,
  pub failure_count: usize,
  pub censored_count: usize,
  pub distinct_exit_times: usize,
  pub coefficients: Vec<CoxEstimate>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub covariance_correction: f64,
  /// Baseline reference is ALL retained predictor means, including binary means.
  pub baseline_reference_values: Vec<f64>,
  pub baseline: Vec<CoxBaselineStep>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub kp_baseline: Option<Vec<CoxKpBaselineStep>>,
  pub log_likelihood: f64,
  pub null_log_likelihood: f64,
  pub likelihood_ratio: f64,
  pub likelihood_ratio_df: usize,
  pub likelihood_ratio_p_value: Option<f64>,
  pub omnibus_wald: BinaryOmnibusWald,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
  pub fitted_xb: Vec<Option<f64>>,
  pub fitted_cumulative_hazard: Vec<f64>,
  pub fitted_survival: Vec<f64>,
  pub fitted_martingale: Vec<f64>,
  pub sample: Option<EstimationSample>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoxPredictionKind {
  Xb,
  CumulativeHazard,
  Survival,
  KpSurvival,
  /// Baseline increment at this exact time, zero between failure knots.
  HazardJump,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("cox: {message}"))
}
fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("cox: {message}"))
}
fn dot(a: &[f64], b: &[f64]) -> f64 {
  let (mut value, mut correction) = (0.0, 0.0);
  for (x, y) in a.iter().zip(b) {
    add_compensated(&mut value, &mut correction, x * y);
  }
  value
}
fn finite_exp(log: f64) -> Option<f64> {
  let value = log.exp();
  value.is_finite().then_some(value)
}
fn survival(log_h: f64) -> f64 {
  if log_h > f64::MAX.ln() {
    0.0
  } else {
    (-log_h.exp()).exp()
  }
}
fn log_add(a: f64, b: f64) -> f64 {
  let m = a.max(b);
  if m == f64::NEG_INFINITY {
    return m;
  }
  m + ((a - m).exp() + (b - m).exp()).ln()
}
fn inference(name: String, value: f64, variance: f64) -> Result<CoxEstimate, StatsError> {
  if !value.is_finite() || !variance.is_finite() || variance < 0.0 {
    return Err(failed("invalid coefficient variance/units"));
  }
  let se = variance.sqrt();
  let z = value / se;
  let p = chi_square_tail(z * z, 1);
  let lo = value - NORMAL_95 * se;
  let hi = value + NORMAL_95 * se;
  let available = se > 0.0 && [z, p, lo, hi].iter().all(|v| v.is_finite());
  Ok(CoxEstimate {
    name,
    value,
    standard_error: se,
    statistic: available.then_some(z),
    p_value: available.then_some(p),
    confidence_lower: available.then_some(lo),
    confidence_upper: available.then_some(hi),
  })
}

struct RiskStep {
  time: f64,
  risk_count: usize,
  event_count: usize,
  log_increment: f64,
  failure: Option<efron::FailureStep>,
  mean: Vec<f64>,
}
struct ScoreStep {
  failure: Option<efron::FailureStep>,
  log_increment: f64,
  time: f64,
  mean: Vec<f64>,
  log_cumulative: f64,
  cumulative_mean: Vec<f64>,
}

// Reverse-time risk accumulation uses its OWN adaptive maximum at each risk set.
// A single global maximum would erase low-eta late risks after early exits.
#[cfg(test)]
fn evaluate(
  z: &[Vec<f64>],
  time: &[f64],
  events: &[f64],
  order: &[usize],
  theta: &[f64],
  retain: bool,
  entry: Option<&[f64]>,
) -> Result<(Evaluation, Vec<RiskStep>), StatsError> {
  let group = Group {
    key: String::new(),
    rows: Vec::new(),
    order: order.to_vec(),
    center: Vec::new(),
  };
  let (e, mut steps) = evaluate_collect(
    z,
    time,
    events,
    &[group],
    theta,
    Collection {
      ties: CoxTies::Breslow,
      retain,
      ph: None,
    },
    entry,
  )?;
  Ok((e, steps.pop().unwrap_or_default()))
}

struct Collection<'a> {
  ties: CoxTies,
  retain: bool,
  ph: Option<&'a mut ph::Accumulator>,
}

fn evaluate_collect(
  z: &[Vec<f64>],
  time: &[f64],
  events: &[f64],
  groups: &[Group],
  theta: &[f64],
  mut out: Collection<'_>,
  entry: Option<&[f64]>,
) -> Result<(Evaluation, Vec<Vec<RiskStep>>), StatsError> {
  let k = theta.len();
  let eta: Vec<f64> = z.iter().map(|r| dot(r, theta)).collect();
  if theta.iter().chain(&eta).any(|v| !v.is_finite()) {
    return Err(failed("non-finite working index"));
  }
  let (mut ll, mut llc) = (0.0, 0.0);
  let mut score = vec![0.0; k];
  let mut sc = vec![0.0; k];
  let mut information = vec![vec![0.0; k]; k];
  let mut ic = information.clone();
  let mut all_steps = Vec::new();
  let conditional = out.ties == CoxTies::Exactp;
  let uniform = theta.iter().all(|&b| b == 0.);
  let mut work = 0;
  for group in groups {
    let order = &group.order;
    let mut subsets = if conditional && entry.is_none() {
      exact::table(
        exact::degree(order, time, events),
        order.len(),
        k,
        uniform,
        &mut work,
      )?
    } else {
      None
    };
    let (mut s0, mut s0c, mut maximum) = (0.0, 0.0, f64::NEG_INFINITY);
    let mut s1 = vec![0.0; k];
    let mut s1c = s1.clone();
    let mut s2 = vec![vec![0.; k]; k];
    let mut s2c = s2.clone();
    let mut steps = Vec::new();
    let mut end = order.len();
    let mut risk_count = 0;
    while end > 0 {
      let t = time[order[end - 1]];
      let mut start = end - 1;
      while start > 0 && time[order[start - 1]] == t {
        start -= 1;
      }
      let d = order[start..end]
        .iter()
        .filter(|&&i| events[i] == 1.0)
        .count();
      let risk_end = if let Some(start_times) = entry {
        if d == 0 {
          end = start;
          continue;
        }
        // A later entrant can leave the reverse sweep. Recompute a bounded
        // risk set so removing a dominant weight cannot erase smaller ones.
        s0 = 0.;
        s0c = 0.;
        maximum = f64::NEG_INFINITY;
        risk_count = 0;
        s1.fill(0.);
        s1c.fill(0.);
        for row in s2.iter_mut().chain(&mut s2c) {
          row.fill(0.);
        }
        if conditional {
          // Rebuild on the active interval sample. No subset can contain
          // an observation whose entry is exactly this failure time.
          let n = order[start..]
            .iter()
            .filter(|&&i| start_times[i] < t)
            .count();
          subsets = exact::table(if d == n { 0 } else { d }, n, k, uniform, &mut work)?;
        }
        order.len()
      } else {
        end
      };
      for &i in &order[start..risk_end] {
        if entry.is_some_and(|start| start[i] >= t) {
          continue;
        }
        if let Some(table) = &mut subsets {
          table.push(&z[i], eta[i], 1., false);
        }
        if eta[i] > maximum {
          let factor = (maximum - eta[i]).exp();
          s0 *= factor;
          s0c *= factor;
          for j in 0..k {
            s1[j] *= factor;
            s1c[j] *= factor;
            for l in 0..=j {
              s2[j][l] *= factor;
              s2c[j][l] *= factor;
            }
          }
          maximum = eta[i];
        }
        let w = (eta[i] - maximum).exp();
        add_compensated(&mut s0, &mut s0c, w);
        for j in 0..k {
          add_compensated(&mut s1[j], &mut s1c[j], w * z[i][j]);
          for l in 0..=j {
            add_compensated(&mut s2[j][l], &mut s2c[j][l], w * z[i][j] * z[i][l]);
          }
        }
        risk_count += 1;
      }
      if d > 0 {
        if let Some(ph) = &mut out.ph {
          ph.begin(t);
        }
        let failures = || {
          order[start..end]
            .iter()
            .copied()
            .filter(|&i| events[i] == 1.)
        };
        if conditional && d > 1 {
          let mean = s1.iter().map(|s| s / s0).collect::<Vec<_>>();
          // Complete depletion identifies no contrast. It still contributes
          // a prediction knot, even for a stratum with no informative ties.
          if d < risk_count {
            let m = subsets.as_ref().map(|table| table.get(d));
            debug_assert_eq!(m.is_none(), uniform);
            let log_denominator =
              m.map_or_else(|| exact::log_choose(risk_count, d), |v| v.log_denominator);
            add_compensated(&mut ll, &mut llc, -log_denominator);
            for j in 0..k {
              for l in 0..=j {
                // At beta=0 sample d rows without replacement. Otherwise
                // use the covariance of the weighted subset sum directly.
                let contribution = m.map_or_else(
                  || {
                    d as f64 * (risk_count - d) as f64 / (risk_count - 1) as f64
                      * (s2[j][l] / s0 - mean[j] * mean[l])
                  },
                  |v| v.covariance(j, l),
                );
                add_compensated(&mut information[j][l], &mut ic[j][l], contribution);
                if let Some(ph) = &mut out.ph {
                  ph.information(j, l, contribution);
                }
              }
            }
            for i in failures() {
              add_compensated(&mut ll, &mut llc, eta[i]);
              for j in 0..k {
                let expected = m.map_or(mean[j], |v| v.gradient[j] / d as f64);
                let residual = z[i][j] - expected;
                add_compensated(&mut score[j], &mut sc[j], residual);
                if let Some(ph) = &mut out.ph {
                  ph.score(j, residual);
                }
              }
            }
          }
          if out.retain {
            steps.push(RiskStep {
              time: t,
              risk_count,
              event_count: d,
              log_increment: (d as f64).ln() - (maximum + s0.ln()),
              mean,
              failure: None,
            });
          }
          end = start;
          continue;
        }
        let mut tied = (out.ties == CoxTies::Efron && d > 1)
          .then(|| efron::Tied::new(z, &eta, failures(), maximum));
        let repeats = if tied.is_some() { d } else { 1 };
        let weight = (d / repeats) as f64;
        let mut mean = vec![0.; k];
        for r in 0..repeats {
          // Each Efron substep removes the same fraction of every failing
          // row. Censors at this time stay in the denominator throughout.
          let fraction = r as f64 / repeats as f64;
          let mass = s0 - tied.as_ref().map_or(0., |b| fraction * b.mass);
          add_compensated(&mut ll, &mut llc, -weight * mass.ln());
          for j in 0..k {
            mean[j] = (s1[j] - tied.as_ref().map_or(0., |b| fraction * b.first[j])) / mass;
            for l in 0..=j {
              let second = s2[j][l] - tied.as_ref().map_or(0., |b| fraction * b.second[j][l]);
              let contribution = weight * (second / mass - mean[j] * mean[l]);
              add_compensated(&mut information[j][l], &mut ic[j][l], contribution);
              if let Some(ph) = &mut out.ph {
                ph.information(j, l, contribution);
              }
            }
          }
          if let Some(b) = &mut tied {
            b.record(&mean, mass, fraction, d);
          }
        }
        let observed = tied.as_ref().map_or(&mean, |b| &b.observed_mean);
        for i in failures() {
          add_compensated(&mut ll, &mut llc, eta[i] - maximum);
          for j in 0..k {
            let residual = z[i][j] - observed[j];
            add_compensated(&mut score[j], &mut sc[j], residual);
            if let Some(ph) = &mut out.ph {
              ph.score(j, residual);
            }
          }
        }
        if out.retain {
          let (log_increment, mean, failure) = match tied {
            Some(b) => b.finish(maximum),
            None => ((d as f64).ln() - (maximum + s0.ln()), mean, None),
          };
          steps.push(RiskStep {
            time: t,
            risk_count,
            event_count: d,
            log_increment,
            mean,
            failure,
          });
        }
      }
      end = start;
    }
    if out.retain {
      steps.reverse();
      all_steps.push(steps);
    }
  }
  for j in 0..k {
    for l in 0..j {
      information[l][j] = information[j][l];
    }
  }
  if !ll.is_finite()
    || score
      .iter()
      .chain(information.iter().flatten())
      .any(|v| !v.is_finite())
  {
    return Err(failed("non-finite partial likelihood/derivatives"));
  }
  Ok((
    Evaluation {
      log_likelihood: ll,
      score,
      information,
    },
    all_steps,
  ))
}

fn baseline(steps: Vec<RiskStep>) -> Result<(Vec<CoxBaselineStep>, Vec<ScoreStep>), StatsError> {
  let mut cumulative = f64::NEG_INFINITY;
  let mut cumulative_mean = Vec::<f64>::new();
  let mut reported = Vec::new();
  let mut scoring = Vec::new();
  for step in steps {
    let increment = step.log_increment;
    let next = if reported.is_empty() {
      increment
    } else {
      log_add(cumulative, increment)
    };
    if !next.is_finite() {
      return Err(failed("unrepresentable log baseline"));
    }
    if cumulative_mean.is_empty() {
      cumulative_mean = vec![0.0; step.mean.len()];
    }
    let old_weight = (cumulative - next).exp();
    let new_weight = (increment - next).exp();
    for j in 0..step.mean.len() {
      cumulative_mean[j] = old_weight * cumulative_mean[j] + new_weight * step.mean[j];
    }
    cumulative = next;
    reported.push(CoxBaselineStep {
      log_failure_increment: step.failure.as_ref().map(|f| f.log_increment),
      time: step.time,
      risk_count: step.risk_count,
      event_count: step.event_count,
      log_increment: increment,
      increment: finite_exp(increment),
      log_cumulative_hazard: next,
      cumulative_hazard: finite_exp(next),
      survival: survival(next),
    });
    scoring.push(ScoreStep {
      failure: step.failure,
      log_increment: increment,
      time: step.time,
      mean: step.mean,
      log_cumulative: next,
      cumulative_mean: cumulative_mean.clone(),
    });
  }
  Ok((reported, scoring))
}

fn efficient_score(
  row: &[f64],
  eta: f64,
  time: f64,
  event: f64,
  steps: &[ScoreStep],
) -> Result<(Vec<f64>, f64), StatsError> {
  let end = steps.partition_point(|step| step.time <= time);
  if end == 0 {
    return Ok((vec![0.0; row.len()], 0.0));
  }
  let step = &steps[end - 1];
  let h = finite_exp(eta + step.log_cumulative)
    .ok_or_else(|| failed("unrepresentable fitted integrated hazard"))?;
  let score: Vec<f64> = row
    .iter()
    .enumerate()
    .map(|(j, x)| event * (x - step.mean[j]) - h * (x - step.cumulative_mean[j]))
    .collect();
  if score.iter().any(|v| !v.is_finite()) {
    return Err(failed("unrepresentable full efficient row score"));
  }
  Ok((score, h))
}

/// Fit Cox/Breslow with an unspecified baseline and no intercept. Missingness is
/// resolved by the caller before this explicit retained-sample support validation.
pub fn fit_cox(problem: &CoxProblem, options: &CoxOptions) -> Result<CoxResult, StatsError> {
  fit_cox_intervals(problem, options, false, CoxSampling::default())
}

/// Fit the same Cox/Breslow model and also retain the product-limit survivor.
pub fn fit_cox_with_kp(
  problem: &CoxProblem,
  options: &CoxOptions,
) -> Result<CoxResult, StatsError> {
  fit_cox_intervals(problem, options, true, CoxSampling::default())
}

/// Fit a Cox model for optional start-stop intervals or one-way clusters.
/// Grouping affects inference only. Each retained row is a risk interval.
pub fn fit_cox_intervals(
  problem: &CoxProblem,
  options: &CoxOptions,
  product_limit: bool,
  sampling: CoxSampling<'_>,
) -> Result<CoxResult, StatsError> {
  fit_cox_stratified(problem, options, product_limit, sampling, None)
}

/// Maximize the sum of stratum-specific partial log likelihoods. Keys are
/// supplied in retained row order. One subject can contribute to several
/// strata and all its score contributions enter the same cluster.
pub fn fit_cox_stratified(
  problem: &CoxProblem,
  options: &CoxOptions,
  product_limit: bool,
  sampling: CoxSampling<'_>,
  strata: Option<(&str, &[String])>,
) -> Result<CoxResult, StatsError> {
  fit_cox_with_ties(
    problem,
    options,
    product_limit,
    sampling,
    strata,
    CoxTies::Breslow,
  )
}

/// Fit a Cox model with explicit tie handling, including all risk, score
/// and prediction calculations that depend on that choice.
pub fn fit_cox_with_ties(
  problem: &CoxProblem,
  options: &CoxOptions,
  product_limit: bool,
  sampling: CoxSampling<'_>,
  strata: Option<(&str, &[String])>,
  ties: CoxTies,
) -> Result<CoxResult, StatsError> {
  let n = problem.time.len();
  let k = problem.predictor_names.len();
  if n == 0
    || n > MAX_COX_OBSERVATIONS
    || k > MAX_COX_PARAMETERS
    || n <= k
    || n.checked_mul(k * k).is_none_or(|w| w > MAX_COX_WORK)
    || (options.robust && n < 2)
  {
    return Err(invalid(
      "requires N<=10000, K<=64, N>K, N*K^2<=20000000 and robust N>=2",
    ));
  }
  if options.max_iterations == 0
    || problem.time_variable.trim().is_empty()
    || problem.failure_variable.trim().is_empty()
    || problem.predictor_names.iter().any(|s| s.trim().is_empty())
    || problem
      .predictor_names
      .iter()
      .collect::<BTreeSet<_>>()
      .len()
      != k
  {
    return Err(invalid(
      "nonempty unique names and a positive iteration limit are required",
    ));
  }
  if problem.events.len() != n
    || problem.design_matrix.len() != n
    || problem
      .design_matrix
      .iter()
      .any(|r| r.len() != k || r.iter().any(|v| !v.is_finite()))
    || problem.time.iter().any(|t| !t.is_finite() || *t <= 0.0)
    || problem.events.iter().any(|d| *d != 0.0 && *d != 1.0)
  {
    return Err(invalid(
      "retained finite X, positive times and same-sample exact binary events required",
    ));
  }
  let failures = problem.events.iter().filter(|d| **d == 1.0).count();
  if failures == 0 {
    return Err(invalid("requires at least one observed failure"));
  }
  let cluster_count = sampling.validate(problem, options)?;
  let entry = sampling
    .entry
    .map(|(_, v)| v)
    .filter(|v| v.iter().any(|&t| t > 0.));
  let use_sandwich = options.robust || cluster_count.is_some();
  if ties == CoxTies::Exactp && use_sandwich {
    return Err(invalid(
      "exactp requires model-based inference without robust or cluster()",
    ));
  }
  if let Some(s) = &problem.sample {
    if s.weights.is_some() {
      return Err(invalid("only unweighted Cox fits are implemented"));
    }
    if s.retained_indices.len() != n
      || s.retained_indices.iter().collect::<BTreeSet<_>>().len() != n
      || s.total_observations < n
      || s.dropped_observations != s.total_observations - n
      || s
        .retained_indices
        .iter()
        .any(|i| *i >= s.total_observations)
    {
      return Err(invalid("inconsistent retained original sample identities"));
    }
  }
  let groups = strata::groups(problem, sampling, strata)?;
  let mut z = problem.design_matrix.clone();
  for group in &groups {
    for &i in &group.rows {
      for (x, m) in z[i].iter_mut().zip(&group.center) {
        *x -= m;
      }
    }
  }
  let root_n = (n as f64).sqrt();
  let scales = (0..k)
    .map(|j| z.iter().fold(0_f64, |s, r| s.hypot(r[j] / root_n)))
    .collect::<Vec<_>>();
  if scales.iter().any(|v| !v.is_finite() || *v <= 0.0) {
    return Err(invalid(
      "constant or unrepresentable centered predictor scale; no Cox intercept",
    ));
  }
  for r in &mut z {
    for (x, s) in r.iter_mut().zip(&scales) {
      *x /= s;
    }
  }
  if k > 0 {
    qr_decompose_with_response(&z, &vec![0.0; n])?;
  }
  let evaluate = |theta: &[f64]| {
    evaluate_collect(
      &z,
      &problem.time,
      &problem.events,
      &groups,
      theta,
      Collection {
        ties,
        retain: false,
        ph: None,
      },
      entry,
    )
    .map(|v| v.0)
  };
  let zero = vec![0.; k];
  let initial = evaluate(&zero)?;
  let null = initial.log_likelihood;
  let solution = if k == 0 {
    Solution {
      theta: Vec::new(),
      evaluation: initial,
      inverse: Vec::new(),
      iterations: 0,
      score_bound: 0.,
      step_bound: 0.,
    }
  } else {
    crate::gaussian_mle::maximize(zero, n, options.max_iterations, "cox", evaluate)?
  };
  let mut diagnostics = (k > 0 && !use_sandwich).then(|| {
    let mut order = (0..n).collect::<Vec<_>>();
    order.sort_by(|&i, &j| problem.time[i].total_cmp(&problem.time[j]));
    ph::Accumulator::new(problem, &order, entry)
  });
  let (_, risk_steps) = evaluate_collect(
    &z,
    &problem.time,
    &problem.events,
    &groups,
    &solution.theta,
    Collection {
      ties,
      retain: true,
      ph: diagnostics.as_mut(),
    },
    entry,
  )?;
  let ph_diagnostics =
    diagnostics.map(|a| a.finish(&solution.evaluation.information, problem, ties));
  let beta: Vec<f64> = solution
    .theta
    .iter()
    .zip(&scales)
    .map(|(b, s)| b / s)
    .collect();
  let eta: Vec<f64> = z.iter().map(|r| dot(r, &solution.theta)).collect();
  let units = cluster_count.unwrap_or(n);
  let correction = if use_sandwich {
    units as f64 / (units - 1) as f64
  } else {
    1.
  };
  let mut fitted_h = vec![0.; n];
  let mut fitted_martingale = vec![0.; n];
  let mut scores = if use_sandwich {
    vec![Vec::new(); n]
  } else {
    Vec::new()
  };
  let mut levels = Vec::new();
  let (mut center, mut reported, mut kp_baseline) = (Vec::new(), Vec::new(), None);
  for (group, steps) in groups.into_iter().zip(risk_steps) {
    let (curve, scoring) = baseline(steps)?;
    let kp = product_limit
      .then(|| {
        kp::baseline(
          &problem.time,
          &problem.events,
          &eta,
          &group.order,
          sampling.entry.map(|(_, v)| v),
        )
      })
      .transpose()?;
    for &i in &group.rows {
      let (score, h, martingale) = interval::score(
        &z[i],
        eta[i],
        entry.map_or(0., |s| s[i]),
        problem.time[i],
        problem.events[i],
        &scoring,
      )?;
      fitted_h[i] = h;
      fitted_martingale[i] = martingale;
      if use_sandwich {
        scores[i] = score;
      }
    }
    if strata.is_some() {
      levels.push(CoxStratum {
        key: group.key,
        observation_count: group.rows.len(),
        failure_count: curve.iter().map(|s| s.event_count).sum(),
        retained_indices: group
          .rows
          .iter()
          .map(|&i| problem.sample.as_ref().map_or(i, |s| s.retained_indices[i]))
          .collect(),
        baseline_reference_values: group.center,
        baseline: curve,
        kp_baseline: kp,
      });
    } else {
      (center, reported, kp_baseline) = (group.center, curve, kp);
    }
  }
  let mut covariance = if use_sandwich {
    interval::sandwich(
      scores,
      problem
        .sample
        .as_ref()
        .and_then(|s| s.cluster_groups.as_deref()),
      &solution.inverse,
      correction,
    )
  } else {
    solution.inverse
  };
  for j in 0..k {
    for l in 0..=j {
      let value = covariance[j][l] / scales[j] / scales[l];
      covariance[j][l] = value;
      covariance[l][j] = value;
    }
  }
  if covariance.iter().flatten().any(|v| !v.is_finite()) {
    return Err(failed("unrepresentable coefficient covariance"));
  }
  let coefficients = problem
    .predictor_names
    .iter()
    .enumerate()
    .map(|(j, name)| inference(name.clone(), beta[j], covariance[j][j]))
    .collect::<Result<Vec<_>, _>>()?;
  let ll = solution.evaluation.log_likelihood;
  if ll < null - 64.0 * f64::EPSILON * (1.0 + null.abs()) {
    return Err(failed("converged likelihood below zero-beta null"));
  }
  let lr = 2.0 * (ll - null).max(0.0);
  let lr_p = (!use_sandwich && k > 0).then(|| chi_square_tail(lr, k));
  let mut exits = problem.time.clone();
  exits.sort_by(f64::total_cmp);
  exits.dedup();
  Ok(CoxResult {
    ties,
    strata: strata.map(|(name, _)| CoxStrata {
      variable: name.into(),
      key_type: None,
      levels,
    }),
    ph_diagnostics,
    all_failures: false,
    hazard_ratios: None,
    time_variable: problem.time_variable.clone(),
    failure_variable: problem.failure_variable.clone(),
    predictor_names: problem.predictor_names.clone(),
    robust: use_sandwich,
    entry_variable: sampling.entry.map(|(name, _)| name.to_string()),
    cluster_variable: sampling.cluster_variable.map(str::to_owned),
    cluster_count,
    observation_count: n,
    failure_count: failures,
    censored_count: n - failures,
    distinct_exit_times: exits.len(),
    coefficients,
    omnibus_wald: omnibus_wald(&beta, &covariance, false, cluster_count),
    covariance_matrix: covariance,
    covariance_correction: correction,
    baseline_reference_values: center,
    baseline: reported,
    kp_baseline,
    log_likelihood: ll,
    null_log_likelihood: null,
    likelihood_ratio: lr,
    likelihood_ratio_df: k,
    likelihood_ratio_p_value: lr_p,
    iterations: solution.iterations,
    max_abs_scaled_score: solution.score_bound,
    max_abs_scaled_newton_step: solution.step_bound,
    fitted_xb: problem
      .design_matrix
      .iter()
      .map(|r| {
        let v = dot(r, &beta);
        v.is_finite().then_some(v)
      })
      .collect(),
    fitted_survival: fitted_h.iter().map(|h| (-h).exp()).collect(),
    fitted_martingale,
    fitted_cumulative_hazard: fitted_h,
    sample: problem.sample.clone(),
  })
}

/// Evaluate CURRENT raw predictors and time against the immutable reference step
/// baseline. Step holds after the last failure are estimates, not tail validation.
pub fn cox_predict_row(
  result: &CoxResult,
  predictors: &[f64],
  time: Option<f64>,
  kind: CoxPredictionKind,
) -> Result<f64, StatsError> {
  if kind == CoxPredictionKind::Xb {
    validate_predictors(result, predictors)?;
    let beta = result
      .coefficients
      .iter()
      .map(|c| c.value)
      .collect::<Vec<_>>();
    let eta = dot(predictors, &beta);
    return if eta.is_finite() {
      Ok(eta)
    } else {
      Err(failed("unrepresentable current PH index"))
    };
  }
  result
    .baseline_for(None)?
    .predict_row(predictors, time, kind)
}

fn validate_predictors(fit: &CoxResult, predictors: &[f64]) -> Result<(), StatsError> {
  if predictors.len() != fit.coefficients.len() || predictors.iter().any(|v| !v.is_finite()) {
    return Err(invalid(
      "prediction requires every finite current predictor",
    ));
  }
  Ok(())
}

impl CoxBaseline<'_> {
  pub fn predict_row(
    self,
    predictors: &[f64],
    time: Option<f64>,
    kind: CoxPredictionKind,
  ) -> Result<f64, StatsError> {
    if kind == CoxPredictionKind::Xb {
      return cox_predict_row(self.fit, predictors, time, kind);
    }
    validate_predictors(self.fit, predictors)?;
    let t = time
      .filter(|t| t.is_finite() && *t >= 0.0)
      .ok_or_else(|| invalid("current prediction time must be finite and nonnegative"))?;
    if self.fit.entry_variable.is_some() && kind != CoxPredictionKind::HazardJump {
      return Err(invalid(
        "use cox_predict_interval with the current entry and exit times",
      ));
    }
    let baseline_log_h = if kind == CoxPredictionKind::KpSurvival {
      let steps = self.product_limit.ok_or_else(|| {
        invalid("Kalbfleisch–Prentice prediction requires a retained product-limit baseline")
      })?;
      let end = steps.partition_point(|b| b.time <= t);
      if end == 0 {
        return Ok(1.0);
      }
      let Some(log_h) = steps[end - 1].log_negative_log_survival else {
        return Ok(0.0);
      };
      log_h
    } else {
      let end = self.steps.partition_point(|b| b.time <= t);
      if end == 0 {
        return Ok(if kind == CoxPredictionKind::Survival {
          1.0
        } else {
          0.0
        });
      }
      let step = &self.steps[end - 1];
      if kind == CoxPredictionKind::HazardJump {
        if step.time != t {
          return Ok(0.0);
        }
        step.log_increment
      } else {
        step.log_cumulative_hazard
      }
    };
    self.scaled_prediction(predictors, kind, baseline_log_h)
  }

  fn scaled_prediction(
    self,
    predictors: &[f64],

    kind: CoxPredictionKind,
    baseline_log_h: f64,
  ) -> Result<f64, StatsError> {
    let beta = self
      .fit
      .coefficients
      .iter()
      .map(|c| c.value)
      .collect::<Vec<_>>();
    let centered: Vec<f64> = predictors
      .iter()
      .zip(self.reference)
      .map(|(x, m)| x - m)
      .collect();
    let eta = dot(&centered, &beta);
    let log_h = baseline_log_h + eta;
    if !eta.is_finite() || !log_h.is_finite() {
      return Err(failed(
        "unrepresentable current centered PH index/log hazard",
      ));
    }
    if matches!(
      kind,
      CoxPredictionKind::Survival | CoxPredictionKind::KpSurvival
    ) {
      Ok(survival(log_h))
    } else {
      finite_exp(log_h).ok_or_else(|| failed("unrepresentable current cumulative hazard"))
    }
  }
}

#[cfg(test)]
mod tests;
