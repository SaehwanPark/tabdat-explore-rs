//! Bernoulli logit conditional on a noisy observation of one uniform regressor.
//! The marginal proxy distribution is fixed and drops out of this likelihood.
mod boundary;
mod quadrature;

use crate::{
  BinaryProbabilityPrediction, EstimationProblem, EstimationSample, LogitEstimate, StatsError,
  matrix::{add_compensated, choice_information_inverse, joint_score_sandwich},
  normal_cdf, normal_quantile,
};
use boundary::threshold_limit;
use quadrature::{Conditional, ORDER};
use serde::{Deserialize, Serialize};

const MAX_ROWS: usize = 20_000;
const MAX_STEPS: usize = 60;
const MAX_ENDPOINT: f64 = 32.;
const SCORE_TOL: f64 = 1e-11;
const STEP_TOL: f64 = 1e-9;

fn failed(reason: &str) -> StatsError {
  StatsError::EstimationFailed(reason.to_owned())
}

fn noise_sd(ratio: f64) -> Result<f64, StatsError> {
  if ratio != 0. && !(1e-6..=100.).contains(&ratio) {
    return Err(failed("ratio must be zero or in [0.000001,100]"));
  }
  Ok((ratio / 12.).sqrt())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EivLogitResult {
  pub outcome: String,
  pub proxy: String,
  pub ratio: f64,
  pub measurement_sd: f64,
  pub observation_count: usize,
  pub event_count: usize,
  pub sample: Option<EstimationSample>,
  pub coefficients: Vec<LogitEstimate>,
  pub covariance: Vec<Vec<f64>>,
  pub robust: bool,
  pub log_likelihood: f64,
  pub null_log_likelihood: f64,
  pub threshold_log_likelihood: Option<f64>,
  pub brier_score: f64,
  pub iterations: usize,
  pub max_mean_score: f64,
  pub quadrature_nodes: usize,
  pub check_nodes: usize,
}

struct Evaluation {
  ll: f64,
  score: [f64; 2],
  info: [f64; 3],
  fisher: [f64; 3],
  brier: f64,
  scores: Vec<Vec<f64>>,
}

fn evaluate(rows: &[Conditional], y: &[f64], b: [f64; 2], retain: bool) -> Evaluation {
  let mut e = Evaluation {
    ll: 0.,
    score: [0.; 2],
    info: [0.; 3],
    fisher: [0.; 3],
    brier: 0.,
    scores: Vec::new(),
  };
  let mut ll_err = 0.;
  let mut score_err = [0.; 2];
  for (row, &event) in rows.iter().zip(y) {
    let f = row.moments(b);
    let (sign, p, other) = if event == 1. {
      (1., f.yes, f.no)
    } else {
      (-1., f.no, f.yes)
    };
    let value = if p > 0.5 { (-other).ln_1p() } else { p.ln() };
    add_compensated(&mut e.ll, &mut ll_err, value);
    e.brier += other.powi(2);
    let s = f.grad.map(|v| sign * v / p);
    if retain {
      e.scores.push(s.to_vec());
    }
    for j in 0..2 {
      add_compensated(&mut e.score[j], &mut score_err[j], s[j]);
    }
    for (i, (j, k)) in [(0, 0), (0, 1), (1, 1)].into_iter().enumerate() {
      // Differentiate log of the integrated probability. The second term
      // accounts for curvature of that probability, conditional on w.
      e.info[i] += s[j] * s[k] - sign * f.second[i] / p;
      e.fisher[i] += f.grad[j] * f.grad[k] / (f.yes * f.no);
    }
  }
  e.brier /= y.len() as f64;
  e
}

fn size(v: [f64; 2]) -> f64 {
  v[0].abs().max(v[1].abs())
}

fn step([a, c, d]: [f64; 3], [g, h]: [f64; 2], n: usize) -> Option<[f64; 2]> {
  let margin = n as f64 * 1e-12;
  if !(a > margin && d - c * c / a > margin) {
    return None;
  }
  let b = (h - c * g / a) / (d - c * c / a);
  let delta = [(g - c * b) / a, b];
  delta.iter().all(|v| v.is_finite()).then_some(delta)
}

fn maximize(
  rows: &[Conditional],
  y: &[f64],
  events: usize,
) -> Result<([f64; 2], usize), StatsError> {
  let n = y.len();
  let mut b = [(events as f64 / (n - events) as f64).ln(), 0.];
  let mut current = evaluate(rows, y, b, false);
  let mut evaluations = 1;
  for iteration in 0..MAX_STEPS {
    let newton = step(current.info, current.score, n);
    let delta = newton
      .or_else(|| step(current.fisher, current.score, n))
      .ok_or_else(|| failed("no identified update for the latent slope"))?;
    if newton.is_some() && size(current.score) <= n as f64 * SCORE_TOL && size(delta) <= STEP_TOL {
      return Ok((b, iteration));
    }
    let ascent = delta[0] * current.score[0] + delta[1] * current.score[1];
    if !ascent.is_finite() || ascent <= 0. {
      return Err(failed("no likelihood ascent direction"));
    }
    let mut scale = 1.;
    let mut accepted = None;
    for _ in 0..32 {
      let trial = [b[0] + scale * delta[0], b[1] + scale * delta[1]];
      if trial[0].abs() <= MAX_ENDPOINT && (trial[0] + trial[1]).abs() <= MAX_ENDPOINT {
        evaluations += 1;
        if evaluations > 160 || n * evaluations > 1_200_000 {
          return Err(failed("likelihood evaluation limit exceeded"));
        }
        let candidate = evaluate(rows, y, trial, false);
        let rounding = 8. * f64::EPSILON * current.ll.abs().max(1.);
        if candidate.ll >= current.ll + 1e-4 * scale * ascent - rounding {
          accepted = Some((trial, candidate));
          break;
        }
      }
      scale *= 0.5;
    }
    (b, current) =
      accepted.ok_or_else(|| failed("line search failed or endpoint logit exceeded 32"))?;
  }
  Err(failed("no interior maximum within 60 steps"))
}

pub fn fit_eiv_logit(
  problem: &EstimationProblem,
  ratio: f64,
  robust: bool,
) -> Result<EivLogitResult, StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let y = &problem.response;
  let sd = noise_sd(ratio)?;
  if !(3..=MAX_ROWS).contains(&n)
    || problem.predictor_names.len() != 1
    || !problem.include_intercept
    || problem.predictor_names[0] == problem.outcome
    || problem.weights.is_some()
    || problem
      .sample
      .as_ref()
      .is_some_and(|s| s.weights.is_some() || s.cluster_groups.is_some())
  {
    return Err(failed(
      "requires 3..20000 complete rows, intercept, a separate proxy and no weights or clusters",
    ));
  }
  if y.iter().any(|&v| v != 0. && v != 1.) {
    return Err(failed("response must be coded 0 or 1"));
  }
  let events = y.iter().filter(|&&v| v == 1.).count();
  if events == 0 || events == n {
    return Err(failed("response requires both 0 and 1"));
  }
  let w = problem
    .design_matrix
    .iter()
    .map(|r| r[0])
    .collect::<Vec<_>>();
  if w.iter().all(|v| *v == w[0]) {
    return Err(failed("constant proxy cannot identify the slope"));
  }
  let mut min = [f64::INFINITY; 2];
  let mut max = [f64::NEG_INFINITY; 2];
  for (&x, &v) in w.iter().zip(y) {
    let j = v as usize;
    min[j] = min[j].min(x);
    max[j] = max[j].max(x);
  }
  if max[0] <= min[1] || max[1] <= min[0] {
    return Err(failed("separated or quasi-separated proxy values"));
  }
  let rows = w
    .iter()
    .map(|&x| Conditional::new(x, sd, false))
    .collect::<Result<Vec<_>, _>>()?;
  let (b, iterations) = maximize(&rows, y, events)?;
  let mut e = evaluate(&rows, y, b, robust);
  if sd > 0. {
    for (row, &x) in rows.iter().zip(&w) {
      row
        .moments(b)
        .check(&Conditional::new(x, sd, true)?.moments(b))?;
    }
  }
  let rate = events as f64 / n as f64;
  let ll0 = events as f64 * rate.ln() + (n - events) as f64 * (-rate).ln_1p();
  if !e.ll.is_finite() || e.ll < ll0 - 1e-10 || !e.brier.is_finite() {
    return Err(failed("invalid likelihood at convergence"));
  }
  let limit = if sd > 0. {
    Some(threshold_limit(&w, y, sd)?)
  } else {
    None
  };
  if limit.is_some_and(|v| e.ll <= v + 1e-8) {
    return Err(failed(
      "finite solution does not improve on the infinite-slope limit",
    ));
  }
  for entry in &mut e.info {
    *entry /= n as f64;
  }
  let [a, c, d] = e.info;
  let mut v = choice_information_inverse(&[vec![a, c], vec![c, d]])?;
  for cell in v.iter_mut().flatten() {
    *cell /= n as f64;
  }
  if robust {
    v = joint_score_sandwich(&v, &e.scores, None);
  }
  if v.iter().flatten().any(|v| !v.is_finite())
    || v[0][0] <= 0.
    || v[1][1] <= 0.
    || v[0][1].abs() >= v[0][0].sqrt() * v[1][1].sqrt() * (1. - 1e-12)
  {
    return Err(failed("singular coefficient covariance"));
  }
  let mut coefficients = Vec::new();
  let z = normal_quantile(0.975);
  let proxy = &problem.predictor_names[0];
  let names = [problem.intercept_name.clone(), format!("latent({proxy})")];
  if names[0] == names[1] {
    return Err(failed("intercept and slope names must differ"));
  }
  for (j, name) in names.into_iter().enumerate() {
    let se = v[j][j].sqrt();
    let stat = b[j] / se;
    coefficients.push(LogitEstimate {
      name,
      value: b[j],
      standard_error: se,
      statistic: stat,
      p_value: 2. * normal_cdf(-stat.abs()),
      confidence_lower: b[j] - z * se,
      confidence_upper: b[j] + z * se,
    });
  }
  Ok(EivLogitResult {
    outcome: problem.outcome.clone(),
    proxy: proxy.clone(),
    ratio,
    measurement_sd: sd,
    observation_count: n,
    event_count: events,
    sample: problem.sample.clone(),
    coefficients,
    covariance: v,
    robust,
    log_likelihood: e.ll,
    null_log_likelihood: ll0,
    threshold_log_likelihood: limit,
    brier_score: e.brier,
    iterations,
    max_mean_score: size(e.score) / n as f64,
    quadrature_nodes: if sd == 0. { 0 } else { ORDER },
    check_nodes: if sd == 0. { 0 } else { 2 * ORDER },
  })
}

/// Probability given the current proxy. The measurement law is known.
/// Propagate only uncertainty in the two fitted logistic coefficients.
pub fn eiv_logit_prediction(
  result: &EivLogitResult,
  w: f64,
  level: Option<f64>,
) -> Result<BinaryProbabilityPrediction, StatsError> {
  let v = &result.covariance;
  if result.coefficients.len() != 2
    || v.len() != 2
    || v
      .iter()
      .any(|r| r.len() != 2 || r.iter().any(|x| !x.is_finite()))
  {
    return Err(failed("invalid retained parameters or covariance"));
  }
  let b = [result.coefficients[0].value, result.coefficients[1].value];
  let sd = noise_sd(result.ratio)?;
  if sd != result.measurement_sd
    || b.iter().any(|x| !x.is_finite())
    || b[0].abs() > MAX_ENDPOINT
    || (b[0] + b[1]).abs() > MAX_ENDPOINT
  {
    return Err(failed("invalid retained measurement model"));
  }
  let f = Conditional::new(w, sd, false)?.moments(b);
  if sd > 0. {
    f.check(&Conditional::new(w, sd, true)?.moments(b))?;
  }
  // Avoid subtracting the larger tail from one to obtain the smaller tail.
  let q = if f.yes <= 0.5 { f.yes } else { 1. - f.no };
  let [d0, d1] = f.grad;
  let variance = d0 * (d0 * v[0][0] + d1 * v[0][1]) + d1 * (d0 * v[1][0] + d1 * v[1][1]);
  if !variance.is_finite() || variance <= 0. || !(q > 0. && q < 1.) {
    return Err(failed("invalid prediction or delta variance"));
  }
  let se = variance.sqrt();
  let (lower, upper) = if let Some(level) = level {
    let z = -normal_quantile((100. - level) / 200.);
    let half = z * se / (f.yes * f.no);
    if !z.is_finite() || z <= 0. || !half.is_finite() {
      return Err(failed("invalid interval level or width"));
    }
    let logit = f.yes.ln() - f.no.ln();
    let link = |x: f64| {
      if x >= 0. {
        1. / (1. + (-x).exp())
      } else {
        x.exp() / (1. + x.exp())
      }
    };
    let lo = link(logit - half);
    let hi = link(logit + half);
    if lo > q || hi < q {
      return Err(failed("unresolved prediction interval"));
    }
    (Some(lo), Some(hi))
  } else {
    (None, None)
  };
  Ok(BinaryProbabilityPrediction {
    estimate: q,
    standard_error: se,
    lower,
    upper,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn integrated_score_and_observed_information_match_differences() {
    let y = [1., 0., 1., 1., 0.];
    let rows = [-0.7, 0.1, 0.5, 0.9, 1.2]
      .into_iter()
      .map(|x| Conditional::new(x, 0.2, false).unwrap())
      .collect::<Vec<_>>();
    for b in [[-2., 3.], [0., 0.], [1.5, -7.]] {
      let e = evaluate(&rows, &y, b, true);
      for j in 0..2 {
        let shifted = |h: f64| {
          let mut point = b;
          point[j] += h;
          evaluate(&rows, &y, point, false)
        };
        let h = 1e-5;
        let (p, m) = (shifted(h), shifted(-h));
        assert!(((p.ll - m.ll) / (2. * h) - e.score[j]).abs() < 5e-9);
        for k in 0..2 {
          assert!(((p.score[k] - m.score[k]) / (2. * h) + e.info[j + k]).abs() < 5e-9);
        }
      }
    }
  }
}
