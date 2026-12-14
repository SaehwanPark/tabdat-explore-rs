//! Exact conditional fixed-effects logit for unbalanced binary panels.
//! Condition on each unit's event total to remove the unknown unit intercept.
mod recursion;

use crate::{
  EstimationProblem, EstimationSample, NormalEstimate, StatsError,
  estimates::normal_inference,
  matrix::{
    add_compensated, choice_information_inverse, joint_score_sandwich, multiply_vector_unchecked,
    qr_decompose_with_response,
  },
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_WORK: usize = 20_000_000;
const TOLERANCE: f64 = 1e-10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelLogitResult {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub id_variable: String,
  pub time_variable: String,
  pub complete_observations: usize,
  pub observation_count: usize,
  pub complete_groups: usize,
  pub group_count: usize,
  pub all_zero_groups: usize,
  pub all_one_groups: usize,
  pub event_count: usize,
  pub sample: EstimationSample,
  pub coefficients: Vec<NormalEstimate>,
  pub robust: bool,
  pub covariance_multiplier: f64,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub log_likelihood: f64,
  pub null_log_likelihood: f64,
  pub iterations: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}
fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(message.into())
}
fn dot(a: &[f64], b: &[f64]) -> f64 {
  let (mut total, mut adjustment) = (0., 0.);
  for (x, y) in a.iter().zip(b) {
    add_compensated(&mut total, &mut adjustment, x * y);
  }
  total
}

struct Unit {
  rows: Vec<usize>,
  events: usize,
}

struct Evaluation {
  log_likelihood: f64,
  score: Vec<f64>,
  information: Vec<Vec<f64>>,
  scores: Vec<Vec<f64>>,
}

pub const PANEL_LOGIT_MAX_ROWS: usize = 40_000;
pub const PANEL_LOGIT_MAX_PREDICTORS: usize = 32;

fn units(problem: &EstimationProblem) -> Result<(&EstimationSample, Vec<Unit>), StatsError> {
  problem.validate()?;
  let p = problem.predictor_names.len();
  let sample = problem
    .sample
    .as_ref()
    .ok_or_else(|| invalid("panel sample required"))?;
  let keys = sample
    .cluster_groups
    .as_ref()
    .ok_or_else(|| invalid("unit identifiers required"))?;
  if problem.include_intercept || problem.weights.is_some() || sample.weights.is_some() {
    return Err(invalid(
      "conditional panel logit requires no intercept and no weights",
    ));
  }
  if sample.total_observations > PANEL_LOGIT_MAX_ROWS || p > PANEL_LOGIT_MAX_PREDICTORS {
    return Err(invalid(
      "conditional panel logit supports up to 40000 rows and 32 predictors",
    ));
  }
  let names = problem.predictor_names.iter().collect::<BTreeSet<_>>();
  if names.len() != p || names.contains(&problem.outcome) {
    return Err(invalid(
      "predictors must be distinct from each other and the outcome",
    ));
  }
  if sample
    .retained_indices
    .len()
    .checked_add(sample.dropped_observations)
    != Some(sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .any(|&i| i >= sample.total_observations)
    || sample
      .retained_indices
      .iter()
      .collect::<BTreeSet<_>>()
      .len()
      != keys.len()
    || keys.len() != problem.response.len()
  {
    return Err(invalid("invalid sample or unit alignment"));
  }
  let mut groups = BTreeMap::new();
  for (i, (key, &y)) in keys.iter().zip(&problem.response).enumerate() {
    if y != 0. && y != 1. {
      return Err(invalid("outcome must be zero or one"));
    }
    let unit = groups.entry(key).or_insert_with(|| Unit {
      rows: Vec::new(),
      events: 0,
    });
    unit.rows.push(i);
    unit.events += usize::from(y == 1.0);
  }
  let work = groups
    .values()
    .map(|g| {
      let n = g.rows.len();
      n * g.events.min(n - g.events)
    })
    .sum::<usize>();
  if work.saturating_mul((p + 1) * (p + 1)) > MAX_WORK {
    return Err(invalid(
      "conditional logit recursion exceeds the work limit",
    ));
  }
  Ok((sample, groups.into_values().collect()))
}

/// Differences from a reference row remove each unit's constant component.
/// A column norm rescales each slope independently before QR and optimization.
fn within_design(
  problem: &EstimationProblem,
  groups: &[Unit],
) -> Result<(Vec<Vec<f64>>, Vec<f64>), StatsError> {
  let mut x = vec![vec![0.0; problem.parameter_count()]; problem.observation_count()];
  let mut scale = vec![0.0_f64; problem.parameter_count()];
  for group in groups {
    let base = &problem.design_matrix[group.rows[0]];
    for &i in &group.rows {
      for (j, norm) in scale.iter_mut().enumerate() {
        x[i][j] = problem.design_matrix[i][j] - base[j];
        *norm = norm.hypot(x[i][j]);
      }
    }
  }
  if scale.iter().any(|s| !s.is_finite() || *s == 0.0) {
    return Err(invalid(
      "each predictor needs finite within-unit variation among informative units",
    ));
  }
  for row in &mut x {
    for (value, norm) in row.iter_mut().zip(&scale) {
      *value /= norm;
    }
  }
  qr_decompose_with_response(&x, &problem.response)?;
  Ok((x, scale))
}

fn evaluate(
  groups: &[Unit],
  x: &[Vec<f64>],
  y: &[f64],
  beta: &[f64],
) -> Result<Evaluation, StatsError> {
  let p = beta.len();
  let mut scores = Vec::with_capacity(groups.len());
  let mut score = vec![0.; p];
  let mut information = vec![vec![0.; p]; p];
  let mut score_c = vec![0.; p];
  let mut info_c = vec![vec![0.; p]; p];
  let (mut ll, mut ll_c) = (0., 0.);
  for group in groups {
    let m = recursion::moment(&group.rows, group.events, x, y, beta)?;
    add_compensated(&mut ll, &mut ll_c, -m.log_denominator);
    for i in 0..p {
      add_compensated(&mut score[i], &mut score_c[i], -m.gradient[i]);
      for j in 0..p {
        add_compensated(
          &mut information[i][j],
          &mut info_c[i][j],
          m.covariance[i * p + j],
        );
      }
    }
    scores.push(m.gradient.into_iter().map(|v| -v).collect());
  }
  if !ll.is_finite()
    || score.iter().any(|s| !s.is_finite())
    || information.iter().flatten().any(|v| !v.is_finite())
  {
    return Err(failed("nonfinite conditional score or information"));
  }
  Ok(Evaluation {
    log_likelihood: ll,
    score,
    information,
    scores,
  })
}

fn max_abs(values: &[f64]) -> f64 {
  values.iter().fold(0.0_f64, |a, x| a.max(x.abs()))
}

struct Fit {
  evaluation: Evaluation,
  beta: Vec<f64>,
  inverse: Vec<Vec<f64>>,
  null: f64,
  iterations: usize,
  step: f64,
}

fn maximize(groups: &[Unit], x: &[Vec<f64>], y: &[f64]) -> Result<Fit, StatsError> {
  let mut beta = vec![0.0; x[0].len()];
  let mut current = evaluate(groups, x, y, &beta)?;
  let null = current.log_likelihood;
  for iterations in 1..=100 {
    let inverse = choice_information_inverse(&current.information)?;
    let step = multiply_vector_unchecked(&inverse, &current.score);
    if step.iter().any(|v| !v.is_finite()) {
      return Err(failed("nonfinite Newton step"));
    }
    let norm = max_abs(&step);
    if max_abs(&current.score) <= TOLERANCE && norm <= TOLERANCE {
      return Ok(Fit {
        evaluation: current,
        beta,
        inverse,
        null,
        iterations,
        step: norm,
      });
    }
    let direction = dot(&current.score, &step);
    if !direction.is_finite() || direction <= 0. {
      return Err(failed("no improving direction, check separation or rank"));
    }
    let mut length = 1.0;
    let mut accepted = None;
    for _ in 0..40 {
      let proposal = beta
        .iter()
        .zip(&step)
        .map(|(b, s)| b + length * s)
        .collect::<Vec<_>>();
      if let Ok(candidate) = evaluate(groups, x, y, &proposal)
        && candidate.log_likelihood
          >= current.log_likelihood + 1e-4 * length * direction
            - 16. * f64::EPSILON * (1. + current.log_likelihood.abs())
      {
        accepted = Some((proposal, candidate));
        break;
      }
      length *= 0.5;
    }
    (beta, current) = accepted.ok_or_else(|| failed("line search failed, check identification"))?;
  }
  Err(failed(
    "iteration limit, possible separation or ill-conditioning",
  ))
}

/// Fit the exact fixed-effects conditional logit likelihood. Supply only
/// complete rows, with the aligned unit labels in the sample's cluster groups.
/// The caller validates the unit/time key and exact source values.
pub fn fit_panel_logit(
  problem: &EstimationProblem,
  id: &str,
  time: &str,
  robust: bool,
) -> Result<PanelLogitResult, StatsError> {
  if id.trim().is_empty() || time.trim().is_empty() || id == time {
    return Err(invalid("distinct unit and time variables required"));
  }
  let (complete, mut groups) = units(problem)?;
  let complete_groups = groups.len();
  let all_zero_groups = groups.iter().filter(|g| g.events == 0).count();
  let all_one_groups = groups.iter().filter(|g| g.events == g.rows.len()).count();
  groups.retain(|g| g.events > 0 && g.events < g.rows.len());
  let group_count = groups.len();
  if group_count == 0 {
    return Err(invalid("no units with both outcomes among complete rows"));
  }
  if robust && group_count < 2 {
    return Err(invalid(
      "robust covariance requires at least two informative units",
    ));
  }
  let mut retained = groups
    .iter()
    .flat_map(|g| g.rows.iter().copied())
    .collect::<Vec<_>>();
  retained.sort_unstable();
  let observation_count = retained.len();
  let keys = complete
    .cluster_groups
    .as_ref()
    .expect("validated unit identifiers");
  let sample = EstimationSample::new(
    retained
      .iter()
      .map(|&i| complete.retained_indices[i])
      .collect(),
    complete.total_observations,
    complete.total_observations - observation_count,
    None,
    Some(retained.iter().map(|&i| keys[i].clone()).collect()),
  )?;
  let (x, scale) = within_design(problem, &groups)?;
  let fit = maximize(&groups, &x, &problem.response)?;
  let mut covariance_matrix = if robust {
    joint_score_sandwich(&fit.inverse, &fit.evaluation.scores, None)
  } else {
    fit.inverse
  };
  for (i, row) in covariance_matrix.iter_mut().enumerate() {
    for (j, value) in row.iter_mut().enumerate() {
      *value = *value / scale[i] / scale[j];
      if !value.is_finite() || (i == j && !robust && *value <= 0.0) {
        return Err(failed("invalid covariance after rescaling"));
      }
    }
  }
  let coefficients = problem
    .predictor_names
    .iter()
    .enumerate()
    .map(|(i, name)| {
      normal_inference(
        name.clone(),
        fit.beta[i] / scale[i],
        covariance_matrix[i][i],
      )
      .ok_or_else(|| failed("invalid conditional logit estimate"))
    })
    .collect::<Result<_, _>>()?;
  Ok(PanelLogitResult {
    outcome: problem.outcome.clone(),
    predictors: problem.predictor_names.clone(),
    id_variable: id.into(),
    time_variable: time.into(),
    complete_observations: problem.observation_count(),
    observation_count,
    complete_groups,
    group_count,
    all_zero_groups,
    all_one_groups,
    event_count: groups.iter().map(|g| g.events).sum(),
    sample,
    coefficients,
    robust,
    covariance_multiplier: if robust {
      group_count as f64 / (group_count - 1) as f64
    } else {
      1.0
    },
    covariance_matrix,
    log_likelihood: fit.evaluation.log_likelihood,
    null_log_likelihood: fit.null,
    iterations: fit.iterations,
    max_abs_scaled_score: max_abs(&fit.evaluation.score),
    max_abs_scaled_newton_step: fit.step,
  })
}

impl PanelLogitResult {
  /// Slope index only, with no estimated unit-specific intercept.
  pub fn index(&self, row: &[f64]) -> Result<f64, StatsError> {
    if row.len() != self.coefficients.len() || row.len() != self.predictors.len() {
      return Err(invalid(
        "prediction row does not match the fitted logit design",
      ));
    }
    let (mut value, mut correction) = (0., 0.);
    for (x, b) in row.iter().zip(&self.coefficients) {
      add_compensated(&mut value, &mut correction, x * b.value);
    }
    if !value.is_finite() {
      return Err(failed("nonfinite slope index"));
    }
    Ok(value)
  }

  /// Condition on each current complete unit's observed event count.
  /// The output is aligned with the supplied problem, including constant units.
  pub fn probabilities(&self, problem: &EstimationProblem) -> Result<Vec<f64>, StatsError> {
    if self.outcome != problem.outcome || self.predictors != problem.predictor_names {
      return Err(invalid(
        "prediction problem does not match the fitted logit design",
      ));
    }
    let (_, groups) = units(problem)?;
    let mut probabilities = vec![0.; problem.observation_count()];
    let mut centered = vec![0.; problem.parameter_count()];
    for group in groups {
      if group.events == 0 || group.events == group.rows.len() {
        for &i in &group.rows {
          probabilities[i] = problem.response[i];
        }
        continue;
      }
      // Center at the event cutoff. Centering on an arbitrary extreme row
      // can erase contrasts between the two rows competing for the last slot.
      let mut ranked = group
        .rows
        .iter()
        .map(|&i| self.index(&problem.design_matrix[i]).map(|eta| (i, eta)))
        .collect::<Result<Vec<_>, _>>()?;
      let (_, pivot, _) =
        ranked.select_nth_unstable_by(group.events - 1, |a, b| b.1.total_cmp(&a.1));
      let base = &problem.design_matrix[pivot.0];
      let mut indices = Vec::with_capacity(group.rows.len());
      for &i in &group.rows {
        for ((v, x), b) in centered.iter_mut().zip(&problem.design_matrix[i]).zip(base) {
          *v = x - b;
        }
        indices.push(self.index(&centered)?);
      }
      let values = recursion::inclusion(&indices, group.events)?;
      for (&i, p) in group.rows.iter().zip(values) {
        probabilities[i] = p;
      }
    }
    Ok(probabilities)
  }
}
