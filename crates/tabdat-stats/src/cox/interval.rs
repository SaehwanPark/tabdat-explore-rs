//! Counting-process risk intervals and clustered martingale covariance.
use super::*;
use std::collections::BTreeMap;

/// Optional aligned inputs for Cox fitting. A cluster name refers to
/// the exact labels in the estimation sample, in retained row order.
#[derive(Debug, Clone, Copy, Default)]
pub struct CoxSampling<'a> {
  pub entry: Option<(&'a str, &'a [f64])>,
  pub cluster_variable: Option<&'a str>,
}

impl CoxSampling<'_> {
  pub(super) fn validate(
    &self,
    p: &CoxProblem,
    options: &CoxOptions,
  ) -> Result<Option<usize>, StatsError> {
    let n = p.time.len();
    if let Some((name, start)) = self.entry {
      if name.trim().is_empty()
        || name == p.time_variable
        || start.len() != n
        || start
          .iter()
          .zip(&p.time)
          .any(|(&a, &b)| !a.is_finite() || a < 0. || a >= b)
      {
        return Err(invalid(
          "retained risk intervals require a distinct entry column and 0 <= entry < exit",
        ));
      }
      if start.iter().any(|&a| a > 0.) {
        // Bound both the membership scan and the actual at-risk information
        // products. Tied events share a single risk set.
        let mut knots = p
          .time
          .iter()
          .zip(&p.events)
          .filter_map(|(&t, &d)| (d == 1.).then_some(t))
          .collect::<Vec<_>>();
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        let rows = start
          .iter()
          .zip(&p.time)
          .map(|(&a, &b)| knots.partition_point(|&t| t <= b) - knots.partition_point(|&t| t <= a))
          .sum::<usize>();
        let k = p.predictor_names.len();
        if n * knots.len() > MAX_COX_WORK
          || rows.checked_mul(k * k).is_none_or(|w| w > MAX_COX_WORK)
        {
          return Err(invalid(
            "delayed entry exceeds 20000000 rows times failure times or summed risk sizes times squared predictor count",
          ));
        }
      }
    }
    let groups = p.sample.as_ref().and_then(|s| s.cluster_groups.as_ref());
    match (self.cluster_variable, groups) {
      (None, None) => Ok(None),
      (Some(name), Some(groups))
        if !name.trim().is_empty() && !options.robust && groups.len() == n =>
      {
        let count = groups.iter().collect::<BTreeSet<_>>().len();
        if count < 2 {
          return Err(invalid(
            "cluster inference requires at least two retained groups",
          ));
        }
        Ok(Some(count))
      }
      _ => Err(invalid(
        "cluster inference needs aligned sample groups, a cluster name and no separate robust option",
      )),
    }
  }
}

// Summing local jumps avoids subtracting two nearly equal cumulative hazards
// or exponentiating a huge compensator from before a subject entered.
pub(super) fn score(
  row: &[f64],
  eta: f64,
  start: f64,
  stop: f64,
  event: f64,
  steps: &[ScoreStep],
) -> Result<(Vec<f64>, f64, f64), StatsError> {
  if event == 1. {
    let end = steps.partition_point(|s| s.time <= stop);
    if end > 0
      && steps[end - 1].time == stop
      && let Some(f) = &steps[end - 1].failure
    {
      // A tied failure leaves gradually. Add its final exposure directly
      // to the earlier compensator to avoid subtracting two large jumps.
      let (mut score, before) = ordinary_score(row, eta, start, stop, 0., &steps[..end - 1])?;
      let exposure = finite_exp(eta + f.log_increment)
        .ok_or_else(|| failed("unrepresentable tied failure exposure"))?;
      let jump = finite_exp(eta + steps[end - 1].log_increment)
        .ok_or_else(|| failed("unrepresentable tied hazard"))?;
      for j in 0..row.len() {
        score[j] += row[j] - f.observed_mean[j] - exposure * (row[j] - f.exposure_mean[j]);
      }
      if !((before + jump).is_finite() && (before + exposure).is_finite())
        || score.iter().any(|x| !x.is_finite())
      {
        return Err(failed("unrepresentable tied score"));
      }
      return Ok((score, before + jump, 1. - (before + exposure)));
    }
  }
  let (score, h) = ordinary_score(row, eta, start, stop, event, steps)?;
  Ok((score, h, event - h))
}

fn ordinary_score(
  row: &[f64],
  eta: f64,
  start: f64,
  stop: f64,
  event: f64,
  steps: &[ScoreStep],
) -> Result<(Vec<f64>, f64), StatsError> {
  if start == 0. {
    return efficient_score(row, eta, stop, event, steps);
  }
  let mut score = vec![0.; row.len()];
  let mut correction = score.clone();
  let (mut h, mut c) = (0., 0.);
  let begin = steps.partition_point(|s| s.time <= start);
  let end = steps.partition_point(|s| s.time <= stop);
  for s in &steps[begin..end] {
    let dh =
      finite_exp(eta + s.log_increment).ok_or_else(|| failed("unrepresentable interval hazard"))?;
    add_compensated(&mut h, &mut c, dh);
    let dm = if s.time == stop { event - dh } else { -dh };
    for (j, &x) in row.iter().enumerate() {
      add_compensated(&mut score[j], &mut correction[j], (x - s.mean[j]) * dm);
    }
  }
  if !h.is_finite() || score.iter().any(|x| !x.is_finite()) {
    return Err(failed("unrepresentable interval score"));
  }
  Ok((score, h))
}

pub(super) fn sandwich(
  rows: Vec<Vec<f64>>,
  groups: Option<&[String]>,
  inverse: &[Vec<f64>],
  correction: f64,
) -> Vec<Vec<f64>> {
  let k = inverse.len();
  let sums = if let Some(labels) = groups {
    let mut grouped = BTreeMap::new();
    for (id, row) in labels.iter().zip(rows) {
      let (total, c) = grouped
        .entry(id)
        .or_insert_with(|| (vec![0.; k], vec![0.; k]));
      for j in 0..k {
        add_compensated(&mut total[j], &mut c[j], row[j]);
      }
    }
    grouped.into_values().map(|(s, _)| s).collect::<Vec<_>>()
  } else {
    rows
  };
  let mut v = vec![vec![0.; k]; k];
  let mut comp = v.clone();
  for score in sums {
    let influence = inverse.iter().map(|r| dot(r, &score)).collect::<Vec<_>>();
    for j in 0..k {
      for l in 0..=j {
        add_compensated(&mut v[j][l], &mut comp[j][l], influence[j] * influence[l]);
      }
    }
  }
  for j in 0..k {
    for l in 0..=j {
      v[j][l] *= correction;
      v[l][j] = v[j][l];
    }
  }
  v
}

pub(super) fn validate_interval(a: f64, b: f64) -> Result<(), StatsError> {
  if !a.is_finite() || !b.is_finite() || a < 0. || a >= b {
    return Err(invalid("current intervals require 0 <= entry < exit"));
  }
  Ok(())
}

/// Conditional on survival through entry, evaluate a fixed covariate vector
/// over (entry, exit]. A row describes one interval, not an entire trajectory.
pub fn cox_predict_interval(
  fit: &CoxResult,
  predictors: &[f64],
  entry: f64,
  exit: f64,
  kind: CoxPredictionKind,
) -> Result<f64, StatsError> {
  if kind == CoxPredictionKind::Xb {
    validate_interval(entry, exit)?;
    return cox_predict_row(fit, predictors, Some(exit), kind);
  }
  fit
    .baseline_for(None)?
    .predict_interval(predictors, entry, exit, kind)
}

impl CoxBaseline<'_> {
  pub fn predict_interval(
    self,
    predictors: &[f64],
    entry: f64,
    exit: f64,
    kind: CoxPredictionKind,
  ) -> Result<f64, StatsError> {
    validate_interval(entry, exit)?;
    if matches!(kind, CoxPredictionKind::Xb | CoxPredictionKind::HazardJump) {
      return self.predict_row(predictors, Some(exit), kind);
    }
    validate_predictors(self.fit, predictors)?;
    let first = self.steps.partition_point(|s| s.time <= entry);
    let end = self.steps.partition_point(|s| s.time <= exit);
    let log_h = if kind == CoxPredictionKind::KpSurvival {
      let knots = self
        .product_limit
        .filter(|s| s.len() == self.steps.len() && self.fit.entry_variable.is_some())
        .ok_or_else(|| invalid("interval product limits require stcox with enter() and kp"))?;
      let mut sum = f64::NEG_INFINITY;
      for s in &knots[first..end] {
        let Some(increment) = s.log_hazard_increment else {
          return Ok(0.);
        };
        sum = log_add(sum, increment);
      }
      sum
    } else {
      self.steps[first..end]
        .iter()
        .fold(f64::NEG_INFINITY, |h, s| log_add(h, s.log_increment))
    };
    if first == end {
      return Ok(if kind == CoxPredictionKind::CumulativeHazard {
        0.
      } else {
        1.
      });
    }
    self.scaled_prediction(predictors, kind, log_h)
  }
}
