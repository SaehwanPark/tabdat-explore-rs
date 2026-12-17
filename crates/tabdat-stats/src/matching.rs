//! Descriptive outcome contrasts on supplied scores. The optional working
//! standard errors hold the score, sample, assignment and reuse weights fixed.
use crate::distributions::normal_cdf;
use crate::error::StatsError;
use crate::matrix::add_compensated;
use crate::propensity::{Balance, ScoreSplit, partition, sum, validate_scores};
use serde::{Deserialize, Serialize};

pub mod bootstrap;

const MAX_PAIRS: usize = 5_000_000;
const MAX_STORED_LINKS: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NearestTies {
  All,
  First,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MatchMethod {
  Nearest,
  NearestFirst,
  Radius { radius: f64 },
  RadiusWithNearestFallback { radius: f64, ties: NearestTies },
  Kernel { bandwidth: f64 },
  Strata { initial_blocks: usize, alpha: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Matching {
  pub method: MatchMethod,
  pub common_support: bool,
  pub treated_minimum: f64,
  pub treated_maximum: f64,
  pub selected_treated: usize,
  pub selected_controls: usize,
  pub matched_treated: usize,
  pub matched_controls: usize,
  /// Number of treated people with no partner strictly inside the radius.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub fallback_treated: Option<usize>,
  pub pairs: usize,
  pub equal_treated: Contrast,
  /// Radius-only diagnostic. Each link has equal weight on the control side.
  pub pair_frequency: Option<Contrast>,
  pub stratification: Option<Stratification>,
  /// Aligned with the complete sample, including outside and unmatched units.
  pub observations: Vec<MatchUnit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contrast {
  pub treated_mean: f64,
  pub control_mean: f64,
  pub difference: f64,
  pub effective_controls: f64,
  pub largest_control_share: f64,
  pub fixed_weight_se: Option<f64>,
  pub difference_over_se: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub abadie_imbens_se: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub abadie_imbens_z: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub abadie_imbens_p_value: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
  OutsideSupport,
  Unmatched,
  Matched,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchUnit {
  pub treated: bool,
  pub status: MatchStatus,
  pub partners: usize,
  pub weight: f64,
  pub frequency_weight: Option<f64>,
  pub block: Option<usize>,
  pub nearest_gap: Option<f64>,
  /// Present for treated units when nearest fallback was explicitly requested.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nearest_fallback: Option<bool>,
  /// Exact minima before applying the first-row rule, or on fallback.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nearest_candidates: Option<usize>,
  pub control_mean: Option<f64>,
  /// Complete-sample positions of a treated unit's nearest or radius controls.
  pub control_indices: Option<Vec<usize>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stratification {
  pub final_intervals: usize,
  pub splits: Vec<ScoreSplit>,
  pub blocks: Vec<MatchBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchBlock {
  pub index: usize,
  pub lower: f64,
  pub upper: f64,
  pub treated: usize,
  pub controls: usize,
  pub treated_mean: Option<f64>,
  pub control_mean: Option<f64>,
  pub difference: Option<f64>,
  pub fixed_weight_se: Option<f64>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

fn finite(x: f64) -> Result<f64, StatsError> {
  if x.is_finite() {
    Ok(x)
  } else {
    Err(invalid(
      "unrepresentable outcome contrast, rescale the outcome",
    ))
  }
}

// Scale within a group before squaring. Keep the standard deviation in
// outcome units so that its square need not be representable on its own.
fn moments(indices: &[usize], y: &[f64]) -> Result<(f64, Option<f64>), StatsError> {
  let base = y[indices[0]];
  let n = indices.len();
  let offset = finite(sum(indices.iter().map(|&i| y[i] - base)) / n as f64)?;
  let mean = finite(base + offset)?;
  if n < 2 {
    return Ok((mean, None));
  }
  let scale = indices
    .iter()
    .map(|&i| (y[i] - base - offset).abs())
    .fold(0., f64::max);
  if scale == 0. {
    return Ok((mean, Some(0.)));
  }
  let ss = sum(
    indices
      .iter()
      .map(|&i| ((y[i] - base - offset) / scale).powi(2)),
  );
  Ok((mean, Some(finite(scale * (ss / (n - 1) as f64).sqrt())?)))
}

fn group_se(
  nt: usize,
  control_ss: f64,
  st: Option<f64>,
  sc: Option<f64>,
) -> Result<Option<f64>, StatsError> {
  let (Some(st), Some(sc)) = (st, sc) else {
    return Ok(None);
  };
  let se = finite((st / (nt as f64).sqrt()).hypot(sc * control_ss.sqrt()))?;
  if se == 0. && (st > 0. || sc > 0.) {
    return Err(invalid("fixed-weight standard error underflow"));
  }
  Ok(Some(se))
}

fn summarize_strata(
  partition: Balance,
  treated: &[usize],
  controls: &[usize],
  y: &[f64],
) -> Result<(Stratification, Option<f64>), StatsError> {
  let mut blocks = Vec::new();
  let mut se = Some(0_f64);
  let mut by_block = vec![[Vec::new(), Vec::new()]; partition.final_intervals + 1];
  for (arm, indices) in [controls, treated].into_iter().enumerate() {
    for &i in indices {
      let block = partition.block_by_observation[i].expect("full-sample partition");
      by_block[block][arm].push(i);
    }
  }
  let supported: usize = by_block
    .iter()
    .filter(|arms| !arms[0].is_empty())
    .map(|arms| arms[1].len())
    .sum();
  for block in partition.blocks {
    let [c, t] = &by_block[block.index];
    let ct = (!c.is_empty()).then(|| moments(c, y)).transpose()?;
    let tr = (!t.is_empty()).then(|| moments(t, y)).transpose()?;
    let mut item = MatchBlock {
      index: block.index,
      lower: block.lower,
      upper: block.upper,
      treated: t.len(),
      controls: c.len(),
      control_mean: ct.map(|m| m.0),
      treated_mean: tr.map(|m| m.0),
      difference: None,
      fixed_weight_se: None,
    };
    if let (Some((mt, st)), Some((mc, sc))) = (tr, ct) {
      item.difference = Some(finite(mt - mc)?);
      item.fixed_weight_se = group_se(t.len(), 1. / c.len() as f64, st, sc)?;
      // A single contributing singleton arm leaves aggregate uncertainty unknown.
      se = se
        .zip(item.fixed_weight_se)
        .map(|(a, b)| finite(a.hypot((t.len() as f64 / supported as f64) * b)))
        .transpose()?;
    }
    blocks.push(item);
  }
  Ok((
    Stratification {
      final_intervals: partition.final_intervals,
      splits: partition.splits,
      blocks,
    },
    se,
  ))
}

enum Uncertainty {
  ByUnit,
  ByBlock(Option<f64>),
  Unavailable,
}

struct MatchedSample<'a> {
  y: &'a [f64],
  units: &'a [MatchUnit],
  controls: &'a [usize],
  treated_mean: f64,
  treated_count: usize,
  treated_sd: Option<f64>,
  control_sd: Option<f64>,
}

impl MatchedSample<'_> {
  fn contrast(&self, frequency: bool, uncertainty: Uncertainty) -> Result<Contrast, StatsError> {
    let weights = self.controls.iter().map(|&i| {
      let unit = &self.units[i];
      if frequency {
        unit.frequency_weight.expect("radius weights")
      } else {
        unit.weight
      }
    });
    let ss = sum(weights.clone().map(|w| w * w));
    let maximum = weights.clone().fold(0., f64::max);
    let mc = finite(sum(weights.zip(self.controls).map(|(w, &i)| w * self.y[i])))?;
    let difference = finite(self.treated_mean - mc)?;
    let se = match uncertainty {
      Uncertainty::ByBlock(v) => v,
      Uncertainty::Unavailable => None,
      Uncertainty::ByUnit => group_se(self.treated_count, ss, self.treated_sd, self.control_sd)?,
    };
    Ok(Contrast {
      treated_mean: self.treated_mean,
      control_mean: mc,
      difference,
      effective_controls: finite(1. / ss)?,
      largest_control_share: maximum,
      fixed_weight_se: se,
      difference_over_se: se
        .filter(|&s| s > 0.)
        .map(|s| finite(difference / s))
        .transpose()?,
      abadie_imbens_se: None,
      abadie_imbens_z: None,
      abadie_imbens_p_value: None,
    })
  }
}

/// Compute matched means for observed finite outcomes on a supplied probability.
/// Matching is with replacement, in original complete-sample order. Stratification
/// learns cuts before applying the optional inclusive treated range.
pub fn match_outcomes(
  treated: &[bool],
  scores: &[f64],
  outcomes: &[f64],
  method: MatchMethod,
  common_support: bool,
) -> Result<Matching, StatsError> {
  match_with_grid(treated, scores, outcomes, method, common_support, None)
}

fn match_with_grid(
  treated: &[bool],
  scores: &[f64],
  outcomes: &[f64],
  method: MatchMethod,
  common_support: bool,
  fixed_grid: Option<Balance>,
) -> Result<Matching, StatsError> {
  let (treated_minimum, treated_maximum) = validate_scores(treated, scores)?;
  if outcomes.len() != treated.len() || outcomes.iter().any(|y| !y.is_finite()) {
    return Err(invalid("expected aligned finite outcomes"));
  }
  let grid = match method {
    MatchMethod::Strata { .. } if fixed_grid.is_some() => fixed_grid,
    MatchMethod::Strata {
      initial_blocks,
      alpha,
    } => Some(partition(
      treated,
      scores,
      &[],
      initial_blocks,
      alpha,
      false,
    )?),
    MatchMethod::Radius { radius } | MatchMethod::RadiusWithNearestFallback { radius, .. }
      if !radius.is_finite() || radius <= 0. || radius > 1. =>
    {
      return Err(invalid("requires 0 < radius <= 1"));
    }
    MatchMethod::Kernel { bandwidth } if !bandwidth.is_finite() || bandwidth <= 0. => {
      return Err(invalid("kernel bandwidth must be positive and finite"));
    }
    _ => None,
  };
  let fallback_radius = match method {
    MatchMethod::RadiusWithNearestFallback { radius, .. } => Some(radius),
    _ => None,
  };
  let is_radius = matches!(method, MatchMethod::Radius { .. }) || fallback_radius.is_some();
  let nearest = matches!(method, MatchMethod::Nearest | MatchMethod::NearestFirst);
  let first = matches!(
    method,
    MatchMethod::NearestFirst
      | MatchMethod::RadiusWithNearestFallback {
        ties: NearestTies::First,
        ..
      }
  );
  let save_links = nearest || is_radius;
  let mut units = Vec::new();
  let (mut tr, mut co) = (Vec::new(), Vec::new());
  for (i, &t) in treated.iter().enumerate() {
    let keep = !common_support || (treated_minimum..=treated_maximum).contains(&scores[i]);
    if keep {
      if t {
        tr.push(i);
      } else {
        co.push(i);
      }
    }
    units.push(MatchUnit {
      treated: t,
      status: if keep {
        MatchStatus::Unmatched
      } else {
        MatchStatus::OutsideSupport
      },
      partners: 0,
      weight: 0.,
      frequency_weight: is_radius.then_some(0.),
      block: grid.as_ref().and_then(|g| g.block_by_observation[i]),
      nearest_gap: None,
      nearest_fallback: None,
      nearest_candidates: None,
      control_mean: None,
      control_indices: (t && save_links).then(Vec::new),
    });
  }
  if co.is_empty() {
    return Err(invalid("no controls in the selected score range"));
  }
  if tr.len() > MAX_PAIRS / co.len() {
    return Err(invalid("exceeds 5000000 candidate treatment-control pairs"));
  }
  let mut pairs = 0;
  let mut corrections = vec![0.; units.len()];
  let mut k2 = vec![0.; units.len()];
  let mut k2_corrections = vec![0.; units.len()];
  let mut links = Vec::with_capacity(co.len());
  for &i in &tr {
    let gap = |j: usize| (scores[i] - scores[j]).abs();
    let minimum = co.iter().map(|&j| gap(j)).fold(f64::INFINITY, f64::min);
    if grid.is_none() {
      units[i].nearest_gap = Some(minimum);
    }
    // Equality lies outside the strict radius. Fall back for this person only,
    // over the same eligible controls. A nonempty radius keeps all partners.
    let fallback = fallback_radius.map(|r| minimum >= r);
    units[i].nearest_fallback = fallback;
    let selecting_nearest = nearest || fallback == Some(true);
    let mut candidates = 0;
    links.clear();
    for &j in &co {
      let d = gap(j);
      let w = match method {
        _ if selecting_nearest && d == minimum => {
          candidates += 1;
          if first && candidates > 1 {
            continue;
          }
          1.
        }
        MatchMethod::Radius { radius } | MatchMethod::RadiusWithNearestFallback { radius, .. }
          if d < radius =>
        {
          1.
        }
        MatchMethod::Strata { .. } if units[i].block == units[j].block => 1.,
        MatchMethod::Kernel { bandwidth } => {
          // Divide by the largest Gaussian weight before normalizing. Avoid
          // subtracting two huge negative log kernels for distant controls.
          if d == minimum {
            1.
          } else {
            let relative = (-0.5 * ((d - minimum) / bandwidth) * ((d + minimum) / bandwidth)).exp();
            if !(relative > 0. && relative.is_finite()) {
              return Err(invalid("Gaussian weights underflow, increase bandwidth"));
            }
            relative
          }
        }
        _ => continue,
      };
      links.push((j, w));
    }
    if selecting_nearest && (first || fallback == Some(true)) {
      units[i].nearest_candidates = Some(candidates);
    }
    if links.is_empty() {
      continue;
    }
    pairs += links.len();
    if save_links && pairs > MAX_STORED_LINKS {
      return Err(invalid("exceeds 200000 stored nearest or radius links"));
    }
    let total = sum(links.iter().map(|&(_, w)| w));
    let mut matched = 0.;
    let mut correction = 0.;
    for &(j, raw) in &links {
      let w = raw / total;
      if w == 0. {
        return Err(invalid("normalized weight underflow, increase bandwidth"));
      }
      let control = &mut units[j];
      control.partners += 1;
      control.status = MatchStatus::Matched;
      add_compensated(&mut control.weight, &mut corrections[j], w);
      add_compensated(&mut k2[j], &mut k2_corrections[j], w * w);
      add_compensated(&mut matched, &mut correction, w * outcomes[j]);
    }
    let unit = &mut units[i];
    unit.status = MatchStatus::Matched;
    unit.partners = links.len();
    unit.control_mean = Some(finite(matched)?);
    if let Some(indices) = &mut unit.control_indices {
      indices.extend(links.iter().map(|&(j, _)| j));
    }
  }
  if pairs == 0 {
    return Err(invalid("no matched treated units"));
  }
  let matched = |&i: &usize| units[i].status == MatchStatus::Matched;
  let mt = tr.iter().copied().filter(matched).collect::<Vec<_>>();
  let mc = co.iter().copied().filter(matched).collect::<Vec<_>>();
  let nt = mt.len() as f64;
  for &i in &mt {
    units[i].weight = 1. / nt;
    units[i].frequency_weight = is_radius.then_some(1. / nt);
  }
  for &i in &mc {
    units[i].weight /= nt;
    if units[i].weight == 0. {
      return Err(invalid("control share underflow, increase bandwidth"));
    }
    units[i].frequency_weight = is_radius.then(|| units[i].partners as f64 / pairs as f64);
  }
  let (treated_mean, treated_sd) = moments(&mt, outcomes)?;
  let sample = MatchedSample {
    y: outcomes,
    units: &units,
    controls: &mc,
    treated_mean,
    treated_count: mt.len(),
    treated_sd,
    control_sd: moments(&mc, outcomes)?.1,
  };
  let (stratification, fixed_se) = if let Some(grid) = grid {
    let (table, se) = summarize_strata(grid, &tr, &co, outcomes)?;
    (Some(table), Uncertainty::ByBlock(se))
  } else if matches!(method, MatchMethod::Kernel { .. }) {
    (None, Uncertainty::Unavailable)
  } else {
    (None, Uncertainty::ByUnit)
  };
  let mut equal_treated = sample.contrast(false, fixed_se)?;
  if nearest && mt.len() >= 2 && co.len() >= 3 {
    let ai_se = abadie_imbens_att_se(
      scores,
      outcomes,
      &units,
      &mt,
      &mc,
      &co,
      &k2,
      equal_treated.difference,
    )?;
    equal_treated.abadie_imbens_se = Some(ai_se);
    if ai_se > 0. {
      let z = finite(equal_treated.difference / ai_se)?;
      equal_treated.abadie_imbens_z = Some(z);
      equal_treated.abadie_imbens_p_value = Some(2. * normal_cdf(-z.abs()));
    }
  }
  Ok(Matching {
    method,
    common_support,
    treated_minimum,
    treated_maximum,
    selected_treated: tr.len(),
    selected_controls: co.len(),
    matched_treated: mt.len(),
    matched_controls: mc.len(),
    fallback_treated: fallback_radius.map(|_| {
      tr.iter()
        .filter(|&&i| units[i].nearest_fallback == Some(true))
        .count()
    }),
    pairs,
    equal_treated,
    pair_frequency: is_radius
      .then(|| sample.contrast(true, Uncertainty::ByUnit))
      .transpose()?,
    stratification,
    observations: units,
  })
}

/// Abadie-Imbens (2006) analytical variance for nearest-neighbor ATT matching
/// with replacement, using J=2 within-control-group nearest neighbors for
/// conditional outcome variance sigma_0^2(S_i).
#[allow(clippy::too_many_arguments)]
fn abadie_imbens_att_se(
  scores: &[f64],
  outcomes: &[f64],
  units: &[MatchUnit],
  mt: &[usize],
  mc: &[usize],
  co: &[usize],
  k2: &[f64],
  att: f64,
) -> Result<f64, StatsError> {
  let nt = mt.len() as f64;
  let mut treated_var = 0.;
  let mut treated_corr = 0.;
  for &i in mt {
    let y0_hat = units[i].control_mean.expect("matched treated control mean");
    let diff = outcomes[i] - y0_hat - att;
    add_compensated(&mut treated_var, &mut treated_corr, diff * diff);
  }

  let mut sorted_co: Vec<(f64, usize)> = co.iter().map(|&idx| (scores[idx], idx)).collect();
  sorted_co.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
  let mut pos_by_idx = vec![usize::MAX; units.len()];
  for (pos, &(_, idx)) in sorted_co.iter().enumerate() {
    pos_by_idx[idx] = pos;
  }

  let mut control_var = 0.;
  let mut control_corr = 0.;
  for &j in mc {
    let km = units[j].weight * nt;
    let weight_factor = km * km - k2[j];
    if weight_factor <= 0. {
      continue;
    }
    let pos = pos_by_idx[j];
    let s0 = scores[j];
    let mut left = pos.checked_sub(1);
    let mut right = (pos + 1 < sorted_co.len()).then_some(pos + 1);
    let mut sum_y = 0.;
    let mut sum_y_corr = 0.;
    let mut count = 0usize;
    let mut d2 = f64::INFINITY;
    loop {
      let dl = left.map(|l| (s0 - sorted_co[l].0).abs());
      let dr = right.map(|r| (sorted_co[r].0 - s0).abs());
      let take_left = match (dl, dr) {
        (Some(l), Some(r)) => l <= r,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => break,
      };
      let d = if take_left { dl.unwrap() } else { dr.unwrap() };
      if count >= 2 && d > d2 {
        break;
      }
      let nb_idx = if take_left {
        let p = left.unwrap();
        left = p.checked_sub(1);
        sorted_co[p].1
      } else {
        let p = right.unwrap();
        right = (p + 1 < sorted_co.len()).then_some(p + 1);
        sorted_co[p].1
      };
      add_compensated(&mut sum_y, &mut sum_y_corr, outcomes[nb_idx]);
      count += 1;
      if count == 2 {
        d2 = d;
      }
    }
    let mean_y = sum_y / count as f64;
    let resid = outcomes[j] - mean_y;
    let sigma2_0 = (count as f64 / (count + 1) as f64) * resid * resid;
    add_compensated(
      &mut control_var,
      &mut control_corr,
      weight_factor * sigma2_0,
    );
  }
  let var = (treated_var + control_var) / (nt * nt);
  finite(var.max(0.).sqrt())
}

#[cfg(test)]
mod tests {
  use super::*;

  const T: [bool; 5] = [true, true, false, false, false];
  const P: [f64; 5] = [0.125, 0.75, 0., 0.625, 0.875];
  const Y: [f64; 5] = [10., 30., 2., 20., 40.];

  fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} != {b}");
  }

  #[test]
  fn nearest_shares_both_sides_and_reused_controls() {
    let b = match_outcomes(
      &T,
      &[0.25, 0.75, 0., 0.5, 1.],
      &[10., 20., 2., 4., 6.],
      MatchMethod::Nearest,
      false,
    )
    .unwrap();
    assert_eq!(b.pairs, 4);
    assert_eq!(b.matched_controls, 3);
    assert_eq!(b.observations[0].control_indices, Some(vec![2, 3]));
    assert_eq!(b.observations[1].control_indices, Some(vec![3, 4]));
    assert_eq!(b.observations[3].partners, 2);
    assert_eq!(b.observations[3].weight, 0.5);
    assert_eq!(b.observations[1].nearest_gap, Some(0.25));
    assert_eq!(b.equal_treated.difference, 11.);
    close(b.equal_treated.fixed_weight_se.unwrap(), 26.5_f64.sqrt());
    close(b.equal_treated.effective_controls, 8. / 3.);
    assert!(b.pair_frequency.is_none());
    let tied = match_outcomes(&T, &[0.5; 5], &[1.; 5], MatchMethod::Nearest, false).unwrap();
    assert_eq!(tied.pairs, 6);
    assert_eq!(tied.equal_treated.fixed_weight_se, Some(0.));
    assert_eq!(tied.equal_treated.difference_over_se, None);
  }

  #[test]
  fn radius_normalization_changes_the_sign_and_excludes_the_boundary() {
    let b = match_outcomes(&T, &P, &Y, MatchMethod::Radius { radius: 0.25 }, false).unwrap();
    let raw = b.pair_frequency.unwrap();
    assert_eq!(b.pairs, 3);
    assert_eq!(b.observations[0].control_indices, Some(vec![2]));
    assert_eq!(b.observations[1].control_indices, Some(vec![3, 4]));
    assert_eq!(b.observations[2].weight, 0.5);
    assert_eq!(b.observations[2].frequency_weight, Some(1. / 3.));
    assert_eq!(b.equal_treated.difference, 4.);
    close(b.equal_treated.fixed_weight_se.unwrap(), 235.5_f64.sqrt());
    close(raw.difference, -2. / 3.);
    close(raw.fixed_weight_se.unwrap(), (100. + 1084. / 9_f64).sqrt());
    let err = match_outcomes(&T, &P, &Y, MatchMethod::Radius { radius: 0.125 }, false).unwrap_err();
    assert!(err.to_string().contains("no matched"));
  }

  #[test]
  fn nearest_first_uses_active_order_only_for_exact_minimum_selections() {
    let t = [true, true, false, false, false, false];
    let p = [0.25, 0.75, 0.375, 0.125, 0.75, 0.75];
    let y = [10., 30., 2., 4., 20., 40.];
    let b = match_outcomes(&t, &p, &y, MatchMethod::NearestFirst, false).unwrap();
    assert_eq!((b.pairs, b.matched_controls), (2, 2));
    assert_eq!(b.observations[0].control_indices, Some(vec![2]));
    assert_eq!(b.observations[1].control_indices, Some(vec![4]));
    assert_eq!(b.observations[0].nearest_candidates, Some(2));
    assert_eq!(b.observations[1].nearest_candidates, Some(2));
    assert_eq!(b.equal_treated.difference, 9.);
    let after = match_outcomes(
      &t,
      &p,
      &[10., 30., 4., 2., 20., 40.],
      MatchMethod::NearestFirst,
      false,
    )
    .unwrap();
    assert_eq!(after.equal_treated.difference, 8.);
    let method = MatchMethod::RadiusWithNearestFallback {
      radius: 0.125,
      ties: NearestTies::First,
    };
    let r = match_outcomes(&t, &p, &y, method, false).unwrap();
    assert_eq!(r.observations[0].nearest_candidates, Some(2));
    assert_eq!(r.observations[0].control_indices, Some(vec![2]));
    assert_eq!(r.observations[1].nearest_candidates, None);
    assert_eq!(r.observations[1].control_indices, Some(vec![4, 5]));
    assert_eq!(r.equal_treated.difference, 4.);
    assert_eq!(r.fallback_treated, Some(1));
    // A gap one ULP above zero is not an exact tie.
    let p = [0.25, 0.75, 0.25_f64.next_up(), 0.25, 0.75, 0.75];
    let b = match_outcomes(&t, &p, &y, MatchMethod::NearestFirst, false).unwrap();
    assert_eq!(b.observations[0].control_indices, Some(vec![3]));
    assert_eq!(b.observations[0].nearest_candidates, Some(1));
  }

  #[test]
  fn nearest_fallback_is_per_person_strict_at_the_boundary_and_obeys_support() {
    let t = [true, true, false, false, false, false, false];
    let p = [0.25, 0.8125, 0.125, 0.375, 0.8125, 0.875, 0.9375];
    let y = [10., 30., 2., 4., 10., 14., 16.];
    let method = MatchMethod::RadiusWithNearestFallback {
      radius: 0.125,
      ties: NearestTies::All,
    };
    let full = match_outcomes(&t, &p, &y, method, false).unwrap();
    assert_eq!(full.fallback_treated, Some(1));
    assert_eq!(full.observations[0].nearest_fallback, Some(true));
    assert_eq!(full.observations[1].nearest_fallback, Some(false));
    assert!(
      full.observations[2..]
        .iter()
        .all(|u| u.nearest_fallback.is_none())
    );
    assert_eq!(full.observations[0].control_indices, Some(vec![2, 3]));
    assert_eq!(full.observations[1].control_indices, Some(vec![4, 5]));
    assert_eq!(full.observations[6].status, MatchStatus::Unmatched);
    assert_eq!(full.equal_treated.difference, 12.5);
    close(
      full.equal_treated.fixed_weight_se.unwrap(),
      (100. + 91. / 12_f64).sqrt(),
    );
    let limited = match_outcomes(&t, &p, &y, method, true).unwrap();
    assert_eq!(limited.fallback_treated, Some(1));
    assert_eq!(limited.observations[0].control_indices, Some(vec![3]));
    assert_eq!(limited.observations[1].control_indices, Some(vec![4]));
    assert_eq!(limited.observations[2].status, MatchStatus::OutsideSupport);
    assert_eq!(limited.equal_treated.difference, 13.);
    let plain = match_outcomes(&t, &p, &y, MatchMethod::Radius { radius: 0.125 }, false).unwrap();
    assert_eq!(plain.fallback_treated, None);
    assert_eq!(plain.matched_treated, 1);
    assert_eq!(plain.equal_treated.difference, 18.);
  }

  #[test]
  fn nearest_fallback_keeps_radius_weights_and_refuses_invalid_inputs() {
    let method = MatchMethod::RadiusWithNearestFallback {
      radius: 0.25,
      ties: NearestTies::All,
    };
    let b = match_outcomes(&T, &P, &Y, method, false).unwrap();
    assert_eq!(b.fallback_treated, Some(0));
    assert_eq!(b.equal_treated.difference, 4.);
    close(b.pair_frequency.unwrap().difference, -2. / 3.);
    let narrow = MatchMethod::RadiusWithNearestFallback {
      radius: 0.01,
      ties: NearestTies::All,
    };
    let b = match_outcomes(&T, &P, &Y, narrow, false).unwrap();
    assert_eq!(b.fallback_treated, Some(2));
    assert_eq!(b.equal_treated.difference, 4.);
    close(b.pair_frequency.unwrap().difference, -2. / 3.);
    assert!(match_outcomes(&T, &[0., 0., 1., 1., 1.], &Y, narrow, true).is_err());
    for radius in [f64::NAN, 0., 1.1, f64::INFINITY] {
      assert!(
        match_outcomes(
          &T,
          &P,
          &Y,
          MatchMethod::RadiusWithNearestFallback {
            radius,
            ties: NearestTies::All
          },
          false
        )
        .is_err()
      );
    }
    let t: Vec<_> = (0..1000).map(|i| i % 2 == 0).collect();
    let p: Vec<_> = t.iter().map(|&a| if a { 0. } else { 1. }).collect();
    let err = match_outcomes(&t, &p, &vec![1.; 1000], narrow, false).unwrap_err();
    assert!(err.to_string().contains("200000 stored"));
  }

  #[test]
  fn kernel_reference_and_no_implicit_fixed_weight_se() {
    // Base R dnorm(outer(P[1:2],P[3:5],"-"),sd=.2) normalized within rows.
    let b = match_outcomes(&T, &P, &Y, MatchMethod::Kernel { bandwidth: 0.2 }, false).unwrap();
    assert_eq!(b.pairs, 6);
    assert_eq!(b.observations[0].control_indices, None);
    close(b.observations[0].control_mean.unwrap(), 2.95048628024917);
    close(b.observations[1].control_mean.unwrap(), 29.98496564338433);
    close(b.equal_treated.difference, 3.53227403818325);
    close(b.equal_treated.effective_controls, 2.75099682975381);
    assert!(b.equal_treated.fixed_weight_se.is_none());
    assert!(b.equal_treated.difference_over_se.is_none());
    assert!(match_outcomes(&T, &P, &Y, MatchMethod::Kernel { bandwidth: 1e-20 }, false).is_err());
  }

  #[test]
  fn restriction_distinguishes_outside_unmatched_and_singletons() {
    let b = match_outcomes(&T, &P, &Y, MatchMethod::Radius { radius: 0.25 }, true).unwrap();
    assert_eq!(
      (
        b.selected_treated,
        b.selected_controls,
        b.matched_treated,
        b.matched_controls
      ),
      (2, 1, 1, 1)
    );
    assert_eq!(b.observations[2].status, MatchStatus::OutsideSupport);
    assert_eq!(b.observations[0].status, MatchStatus::Unmatched);
    assert_eq!(b.observations[0].control_indices, Some(vec![]));
    assert_eq!(b.observations[0].nearest_gap, Some(0.5));
    assert_eq!(b.observations[3].status, MatchStatus::Matched);
    assert_eq!(b.equal_treated.difference, 10.);
    assert!(b.equal_treated.fixed_weight_se.is_none());
    assert!(b.pair_frequency.unwrap().fixed_weight_se.is_none());
  }

  #[test]
  fn strata_keep_unsupported_counts_and_exclude_them_from_weights() {
    let b = match_outcomes(
      &[true, true, true, false, false, false],
      &[0.1, 0.2, 0.9, 0.1, 0.2, 0.5],
      &[10., 14., 100., 2., 4., 50.],
      MatchMethod::Strata {
        initial_blocks: 4,
        alpha: 0.005,
      },
      true,
    )
    .unwrap();
    assert_eq!((b.matched_treated, b.matched_controls, b.pairs), (2, 2, 4));
    let strata = b.stratification.unwrap();
    assert_eq!(strata.blocks.len(), 3);
    assert_eq!(strata.blocks[2].index, 4);
    assert_eq!(strata.blocks[2].treated, 1);
    assert_eq!(strata.blocks[2].difference, None);
    assert_eq!(b.observations[2].weight, 0.);
    assert_eq!(b.observations[5].weight, 0.);
    assert_eq!(b.equal_treated.difference, 9.);
    close(b.equal_treated.fixed_weight_se.unwrap(), 5_f64.sqrt());
    let singleton = match_outcomes(
      &T,
      &P,
      &Y,
      MatchMethod::Strata {
        initial_blocks: 2,
        alpha: 0.05,
      },
      false,
    )
    .unwrap();
    assert_eq!(singleton.equal_treated.fixed_weight_se, None);
  }

  #[test]
  fn rejects_invalid_methods_outcomes_disjoint_ranges_and_unbounded_work() {
    for method in [
      MatchMethod::Radius { radius: 0. },
      MatchMethod::Radius { radius: 1.1 },
      MatchMethod::Kernel {
        bandwidth: f64::NAN,
      },
      MatchMethod::Strata {
        initial_blocks: 0,
        alpha: 0.5,
      },
    ] {
      assert!(match_outcomes(&T, &P, &Y, method, false).is_err());
    }
    assert!(match_outcomes(&T, &P, &[1.; 4], MatchMethod::Nearest, false).is_err());
    assert!(match_outcomes(&T, &P, &[f64::NAN; 5], MatchMethod::Nearest, false).is_err());
    assert!(match_outcomes(&T, &[0., 0., 1., 1., 1.], &Y, MatchMethod::Nearest, true).is_err());
    assert!(
      match_outcomes(
        &T,
        &P,
        &[f64::MAX, -f64::MAX, 1., 2., 3.],
        MatchMethod::Nearest,
        false
      )
      .is_err()
    );
    for (n, why) in [(1000, "stored"), (5000, "candidate")] {
      let t: Vec<_> = (0..n).map(|i| i % 2 == 0).collect();
      let err =
        match_outcomes(&t, &vec![0.5; n], &vec![1.; n], MatchMethod::Nearest, false).unwrap_err();
      assert!(err.to_string().contains(why));
    }
  }

  #[test]
  fn abadie_imbens_analytical_se_matches_r_with_reuse_and_ties() {
    let t = [
      true, true, true, true, true, false, false, false, false, false, false,
    ];
    let s = [
      0.20, 0.22, 0.45, 0.46, 0.80, 0.10, 0.21, 0.21, 0.44, 0.70, 0.90,
    ];
    let y = [10., 12., 15., 14., 20., 4., 6., 8., 9., 11., 13.];
    let res = match_outcomes(&t, &s, &y, MatchMethod::Nearest, false).unwrap();
    let c = &res.equal_treated;
    assert!((c.difference - 5.2).abs() < 1e-12);
    assert!((c.abadie_imbens_se.unwrap() - 0.827848617401).abs() < 1e-10);
    assert!((c.abadie_imbens_z.unwrap() - 6.281341649543).abs() < 1e-10);
    assert!((c.abadie_imbens_p_value.unwrap() - 0.000000000336).abs() < 1e-12);

    // Non-nearest methods do not emit Abadie-Imbens analytical SEs.
    let kern = match_outcomes(&t, &s, &y, MatchMethod::Kernel { bandwidth: 0.1 }, false).unwrap();
    assert!(kern.equal_treated.abadie_imbens_se.is_none());
    let rad = match_outcomes(&t, &s, &y, MatchMethod::Radius { radius: 0.2 }, false).unwrap();
    assert!(rad.equal_treated.abadie_imbens_se.is_none());

    // Fewer than 3 controls leaves Abadie-Imbens SE undefined.
    let small = match_outcomes(
      &[true, true, false, false],
      &[0.2, 0.8, 0.1, 0.9],
      &[5., 7., 2., 3.],
      MatchMethod::Nearest,
      false,
    )
    .unwrap();
    assert!(small.equal_treated.abadie_imbens_se.is_none());
  }
}
