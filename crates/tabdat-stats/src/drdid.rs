//! Two-period panel outcome regression, IPW and doubly robust DID.
//! One independent observation is one person's change, including in refits.
use crate::{
  BOOTSTRAP_RNG, EstimationProblem, EstimationSample, MAX_BOOTSTRAP_REPLICATIONS,
  MAX_BOOTSTRAP_WORK, NormalEstimate, StatsError, TreatmentPanel,
  bootstrap::{draw_index, percentile},
  estimates::normal_inference,
  fit_binary_logit,
  matrix::{
    add_compensated, multiply_vector_unchecked, qr_decompose_with_response, solve_upper_triangular,
    xtx_inverse_from_r,
  },
  panel_means::{PanelGroups, average},
  treatment_panel::invalid,
};
use rand_xoshiro::{Xoshiro256PlusPlus, rand_core::SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const TRIM: f64 = 0.995;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrDidEstimator {
  Or,
  Ipw,
  Aipw,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrDidOverlap {
  pub minimum: f64,
  pub maximum: f64,
  pub mean: f64,
  pub trim_level: f64,
  pub trimmed_controls: usize,
  pub control_weight_sum: f64,
  pub effective_controls: f64,
  pub largest_control_share: f64,
  pub extreme_scores: bool,
  pub iterations: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrDidBootstrap {
  pub replications: usize,
  pub seed: u64,
  pub rng: String,
  pub mean: f64,
  /// B-1 sample SD for comparison. The primary robust scale is the
  /// interquartile range divided by the standard normal IQR.
  pub standard_deviation: f64,
  pub standard_error: f64,
  pub radius: f64,
  pub estimates: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrDidResult {
  pub outcome: String,
  pub covariates: Vec<String>,
  pub treatment_variable: String,
  pub post_variable: String,
  pub id_variable: String,
  pub time_variable: String,
  pub method: DrDidEstimator,
  pub robust: bool,
  pub observation_count: usize,
  pub group_count: usize,
  pub candidate_group_count: usize,
  pub treated_units: usize,
  pub control_units: usize,
  pub dropped_covariate_units: usize,
  pub sample: EstimationSample,
  pub coefficients: Vec<NormalEstimate>,
  pub analytic: NormalEstimate,
  pub overlap: Option<DrDidOverlap>,
  pub bootstrap: Option<DrDidBootstrap>,
  /// Unit influences in first-appearance order. Excluded from CLI results.
  pub influence: Vec<f64>,
}

fn sum(it: impl Iterator<Item = f64>) -> f64 {
  let (mut value, mut correction) = (0., 0.);
  for v in it {
    add_compensated(&mut value, &mut correction, v);
  }
  value
}
fn dot(x: &[f64], b: &[f64]) -> f64 {
  sum(x.iter().zip(b).map(|(x, b)| x * b))
}

struct Pair {
  x: Vec<f64>,
  treated: bool,
  change: f64,
}

struct Wide {
  pairs: Vec<Pair>,
  sample: EstimationSample,
  candidate_group_count: usize,
  dropped_covariate_units: usize,
}

fn pair_rows(panel: &TreatmentPanel) -> Result<Wide, StatsError> {
  let candidate_group_count = panel.validate()?;
  if panel
    .rows
    .iter()
    .map(|r| r.period)
    .collect::<BTreeSet<_>>()
    .len()
    != 2
  {
    return Err(invalid("drdid requires exactly two declared periods"));
  }
  let keys = panel
    .rows
    .iter()
    .map(|r| r.unit.clone())
    .collect::<Vec<_>>();
  let mut pairs = Vec::new();
  let mut retained = Vec::new();
  let mut dropped_covariate_units = 0;
  // PanelGroups preserves the first occurrence of each id, including
  // interleaved or reverse-time panels. This also fixes the draw population.
  for group in PanelGroups::new(&keys).members {
    let [a, b] = group.as_slice() else { continue };
    let (mut pre, mut post) = (&panel.rows[*a], &panel.rows[*b]);
    if pre.period > post.period {
      std::mem::swap(&mut pre, &mut post);
    }
    let (Some(false), Some(true), Some(treated), Some(_), Some(y0), Some(y1)) = (
      pre.post,
      post.post,
      pre.treated,
      post.treated,
      pre.outcome,
      post.outcome,
    ) else {
      continue;
    };
    let Some(covariates) = pre.controls.iter().copied().collect::<Option<Vec<_>>>() else {
      dropped_covariate_units += 1;
      continue;
    };
    let change = y1 - y0;
    if !change.is_finite() {
      return Err(invalid("nonfinite outcome change"));
    }
    let mut x = vec![1.];
    x.extend(covariates);
    pairs.push(Pair { x, treated, change });
    retained.extend([*a, *b]);
  }
  if pairs.is_empty() {
    return Err(invalid(
      "requires complete pre/post pairs and baseline covariates",
    ));
  }
  // This fixed affine basis spans the same nuisance regressions in every
  // refit. No fitted nuisance parameter is reused across draws.
  for j in 1..=panel.controls.len() {
    let mean = average(pairs.iter().map(|row| row.x[j]))?;
    let scale = pairs
      .iter()
      .map(|r| (r.x[j] - mean).abs())
      .fold(0.0_f64, f64::max);
    if scale == 0. || !scale.is_finite() {
      return Err(invalid("constant or unscalable baseline covariate"));
    }
    for r in &mut pairs {
      r.x[j] = (r.x[j] - mean) / scale;
    }
  }
  retained.sort_unstable();
  let ids = retained.iter().map(|&i| keys[i].clone()).collect();
  let sample = EstimationSample::new(
    retained,
    keys.len(),
    keys.len() - 2 * pairs.len(),
    None,
    Some(ids),
  )?;
  Ok(Wide {
    pairs,
    sample,
    candidate_group_count,
    dropped_covariate_units,
  })
}

struct Fit {
  att: f64,
  influence: Vec<f64>,
  overlap: Option<DrDidOverlap>,
  treated: usize,
}

/// Estimate the ATT and the total derivative with respect to a unit's
/// empirical mass, including both fitted nuisance equations.
fn estimate(
  sample: &[&Pair],
  method: DrDidEstimator,
  need_influence: bool,
) -> Result<Fit, StatsError> {
  let n = sample.len();
  let p = sample[0].x.len();
  let treated = sample.iter().filter(|r| r.treated).count();
  if treated < 2 || n - treated < 2 {
    return Err(invalid(
      "at least two complete pairs in each group required",
    ));
  }
  let nt = treated as f64;
  let logit = if method != DrDidEstimator::Or {
    let response = sample.iter().map(|r| f64::from(r.treated)).collect();
    let x = sample.iter().map(|r| r.x[1..].to_vec()).collect();
    let names = (1..p).map(|j| format!("control{j}")).collect();
    let problem = EstimationProblem::new("treated", names, response, x)?;
    Some(
      fit_binary_logit(&problem)
        .map_err(|e| StatsError::EstimationFailed(format!("propensity logit: {e}")))?,
    )
  } else {
    None
  };
  let mut weight = vec![0.; n];
  let mut trimmed = 0;
  if let Some(fit) = &logit {
    for (i, _) in sample.iter().enumerate().filter(|(_, r)| !r.treated) {
      let ps = fit.fitted_probabilities[i];
      if ps >= TRIM {
        trimmed += 1;
      } else {
        weight[i] = ps / (1. - ps);
      }
    }
  }
  let mass = sum(weight.iter().copied());
  let overlap = if let Some(fit) = &logit {
    if !(mass > 0. && mass.is_finite()) {
      return Err(invalid("no control weight remains after trimming"));
    }
    let scores = &fit.fitted_probabilities;
    let minimum = scores.iter().copied().fold(1., f64::min);
    let maximum = scores.iter().copied().fold(0., f64::max);
    let effective_controls = 1. / sum(weight.iter().map(|v| (v / mass).powi(2)));
    let largest_control_share = weight.iter().copied().fold(0., f64::max) / mass;
    Some(DrDidOverlap {
      minimum,
      maximum,
      mean: sum(scores.iter().copied()) / n as f64,
      trim_level: TRIM,
      trimmed_controls: trimmed,
      control_weight_sum: mass,
      effective_controls,
      largest_control_share,
      extreme_scores: minimum <= 1e-4 || maximum >= 1. - 1e-4,
      iterations: fit.iterations,
    })
  } else {
    None
  };

  let mut residual = sample.iter().map(|r| r.change).collect::<Vec<_>>();
  let mut ols_inverse = None;
  if method != DrDidEstimator::Ipw {
    let x = sample
      .iter()
      .filter(|r| !r.treated)
      .map(|r| r.x.clone())
      .collect::<Vec<_>>();
    let y = sample
      .iter()
      .filter(|r| !r.treated)
      .map(|r| r.change)
      .collect::<Vec<_>>();
    if x.len() <= p {
      return Err(invalid("too few controls for the outcome regression"));
    }
    let qr = qr_decompose_with_response(&x, &y)?;
    let beta = solve_upper_triangular(&qr.r, &qr.qty)?;
    for (e, row) in residual.iter_mut().zip(sample) {
      *e -= dot(&row.x, &beta);
    }
    if need_influence {
      ols_inverse = Some(xtx_inverse_from_r(&qr.r)?);
    }
  }
  let a = sum((0..n).filter(|&i| sample[i].treated).map(|i| residual[i])) / nt;
  // IPW divides both sums by treated count. AIPW renormalizes the
  // residual comparison by retained control weight. OR has zero weights.
  let denom = if method == DrDidEstimator::Aipw {
    mass
  } else {
    nt
  };
  let b = dot(&weight, &residual) / denom;
  let att = a - b;
  if !att.is_finite() {
    return Err(invalid("nonfinite ATT"));
  }
  let mut influence = Vec::new();
  if need_influence {
    let outcome_gradient = (0..p)
      .map(|j| {
        sum(
          (0..n).map(|i| (weight[i] / denom - f64::from(sample[i].treated) / nt) * sample[i].x[j]),
        )
      })
      .collect::<Vec<_>>();
    let centered = if method == DrDidEstimator::Aipw {
      b
    } else {
      0.
    };
    let score_gradient = (0..p)
      .map(|j| -sum((0..n).map(|i| weight[i] * (residual[i] - centered) * sample[i].x[j])) / denom)
      .collect::<Vec<_>>();
    let correction_y = ols_inverse.map(|v| multiply_vector_unchecked(&v, &outcome_gradient));
    let correction_d = logit
      .as_ref()
      .map(|m| multiply_vector_unchecked(&m.covariance, &score_gradient));
    for (i, r) in sample.iter().enumerate() {
      let d = f64::from(r.treated);
      let mut value = d
        * (residual[i]
          - if method == DrDidEstimator::Ipw {
            att
          } else {
            a
          })
        / nt
        - weight[i] * (residual[i] - centered) / denom;
      if !r.treated
        && let Some(v) = &correction_y
      {
        value += residual[i] * dot(&r.x, v);
      }
      if let (Some(v), Some(fit)) = (&correction_d, &logit) {
        value += (d - fit.fitted_probabilities[i]) * dot(&r.x, v);
      }
      let phi = value * n as f64;
      if !phi.is_finite() {
        return Err(invalid("nonfinite paired influence"));
      }
      influence.push(phi);
    }
  }
  Ok(Fit {
    att,
    influence,
    overlap,
    treated,
  })
}

fn bootstrap_pairs(
  sample: &[&Pair],
  method: DrDidEstimator,
  att: f64,
  replications: usize,
  seed: u64,
) -> Result<DrDidBootstrap, StatsError> {
  let n = sample.len();
  let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
  let mut estimates = Vec::with_capacity(replications);
  for rep in 1..=replications {
    let draw = (0..n)
      .map(|_| sample[draw_index(&mut rng, n)])
      .collect::<Vec<_>>();
    let fit = estimate(&draw, method, false)
      .map_err(|e| StatsError::EstimationFailed(format!("bootstrap refit {rep}: {e}")))?;
    estimates.push(fit.att);
  }
  let mean = average(estimates.iter().copied())?;
  let standard_deviation =
    (sum(estimates.iter().map(|v| (v - mean).powi(2))) / (replications - 1) as f64).sqrt();
  let mut sorted = estimates.clone();
  sorted.sort_by(f64::total_cmp);
  let standard_error = (percentile(&sorted, 0.75) - percentile(&sorted, 0.25)) / 1.3489795003921634;
  if standard_error == 0. && sorted[0] != sorted[replications - 1] {
    return Err(invalid("bootstrap IQR is zero for nonconstant refits"));
  }
  for v in &mut sorted {
    *v = (*v - att).abs();
  }
  sorted.sort_by(f64::total_cmp);
  let radius = percentile(&sorted, 0.95);
  if ![
    standard_deviation,
    standard_error,
    att - radius,
    att + radius,
  ]
  .iter()
  .all(|v| v.is_finite())
  {
    return Err(invalid("nonfinite paired bootstrap result"));
  }
  Ok(DrDidBootstrap {
    replications,
    seed,
    rng: BOOTSTRAP_RNG.into(),
    mean,
    standard_deviation,
    standard_error,
    radius,
    estimates,
  })
}

/// Paired panel ATT, with analytic unit influence and optional complete
/// paired bootstrap refits. Both legacy robust flag settings use the
/// influence function. There is no separate model-based variance here.
pub fn fit_drdid(
  panel: &TreatmentPanel,
  method: DrDidEstimator,
  robust: bool,
  bootstrap: Option<(usize, u64)>,
) -> Result<DrDidResult, StatsError> {
  let wide = pair_rows(panel)?;
  let sample = wide.pairs.iter().collect::<Vec<_>>();
  let n = sample.len();
  let work = n * (1 + panel.controls.len()).pow(2);
  if work > 20_000_000 {
    return Err(invalid("design exceeds the paired fit work limit"));
  }
  if let Some((reps, _)) = bootstrap {
    if !(2..=MAX_BOOTSTRAP_REPLICATIONS).contains(&reps) {
      return Err(invalid("bootstrap requires 2 to 5000 replications"));
    }
    if work.saturating_mul(reps) > MAX_BOOTSTRAP_WORK {
      return Err(invalid("design exceeds the paired bootstrap work limit"));
    }
  }
  let fit = estimate(&sample, method, true)?;
  let mean = average(fit.influence.iter().copied())?;
  // Population second moment of the centered influence, divided by n.
  let variance = sum(
    fit
      .influence
      .iter()
      .map(|v| ((v - mean) / n as f64).powi(2)),
  );
  let analytic = normal_inference("ATT".into(), fit.att, variance)
    .ok_or_else(|| invalid("nonfinite unit inference"))?;
  let bootstrap = bootstrap
    .map(|(b, seed)| bootstrap_pairs(&sample, method, fit.att, b, seed))
    .transpose()?;
  let primary = if let Some(ref boot) = bootstrap {
    let mut entry = normal_inference("ATT".into(), fit.att, boot.standard_error.powi(2))
      .ok_or_else(|| invalid("nonfinite bootstrap inference"))?;
    if entry.standard_error > 0.0 {
      entry.confidence_lower = Some(fit.att - boot.radius);
      entry.confidence_upper = Some(fit.att + boot.radius);
    }
    entry
  } else {
    analytic.clone()
  };
  Ok(DrDidResult {
    outcome: panel.outcome.clone(),
    covariates: panel.controls.clone(),
    treatment_variable: panel.treatment_variable.clone(),
    post_variable: panel.post_variable.clone(),
    id_variable: panel.id_variable.clone(),
    time_variable: panel.time_variable.clone(),
    method,
    robust,
    observation_count: 2 * n,
    group_count: n,
    candidate_group_count: wide.candidate_group_count,
    treated_units: fit.treated,
    control_units: n - fit.treated,
    dropped_covariate_units: wide.dropped_covariate_units,
    sample: wide.sample,
    coefficients: vec![primary],
    analytic,
    overlap: fit.overlap,
    bootstrap,
    influence: fit.influence,
  })
}
