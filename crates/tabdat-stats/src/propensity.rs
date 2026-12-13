//! Score stratification and pooled two-sample diagnostics for a fixed, complete sample.
use crate::error::StatsError;
use crate::matrix::{add_compensated, student_t_pvalue};
use serde::{Deserialize, Serialize};

pub const MAX_ROWS: usize = 100_000;
pub const MAX_COVARIATES: usize = 32;
pub const MAX_INITIAL_BLOCKS: usize = 256;
const MAX_INTERVALS: usize = 512;
const MAX_DEPTH: usize = 32;
const PERCENTILES: [usize; 9] = [1, 5, 10, 25, 50, 75, 90, 95, 99];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Balance {
  pub initial_blocks: usize,
  pub alpha: f64,
  pub common_support: bool,
  pub treated_minimum: f64,
  pub treated_maximum: f64,
  pub controls: usize,
  pub treated: usize,
  pub summary: ScoreSummary,
  pub final_intervals: usize,
  pub splits: Vec<ScoreSplit>,
  pub blocks: Vec<BalanceBlock>,
  /// One-based final interval per input row. None denotes a row outside support.
  pub block_by_observation: Vec<Option<usize>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreSummary {
  pub mean: f64,
  pub variance: f64,
  pub standard_deviation: f64,
  pub skewness: Option<f64>,
  pub kurtosis: Option<f64>,
  pub smallest: Vec<f64>,
  pub largest: Vec<f64>,
  pub percentiles: [usize; 9],
  pub type_2: [f64; 9],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreSplit {
  pub lower: f64,
  pub upper: f64,
  pub midpoint: f64,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BalanceBlock {
  pub index: usize,
  pub lower: f64,
  pub upper: f64,
  pub controls: usize,
  pub treated: usize,
  pub score: Comparison,
  pub covariates: Vec<Comparison>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestStatus {
  Tested,
  MissingArm,
  Insufficient,
  NoWithinVariation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
  pub control_mean: Option<f64>,
  pub treated_mean: Option<f64>,
  pub difference: Option<f64>,
  pub status: TestStatus,
  pub standard_error: Option<f64>,
  pub statistic: Option<f64>,
  pub df: Option<usize>,
  pub p_value: Option<f64>,
  pub rejected: Option<bool>,
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

pub(super) fn sum(values: impl Iterator<Item = f64>) -> f64 {
  let (mut total, mut correction) = (0., 0.);
  for x in values {
    add_compensated(&mut total, &mut correction, x);
  }
  total
}

// Keep offsets from the first observation through centering, including for
// groups that are constant on different levels or have a large common offset.
struct Moments {
  origin: f64,
  offset: f64,
  residuals: Vec<f64>,
}

impl Moments {
  fn new(indices: &[usize], values: &[f64]) -> Result<Option<Self>, StatsError> {
    let Some(&first) = indices.first() else {
      return Ok(None);
    };
    let origin = values[first];
    let mut residuals: Vec<_> = indices.iter().map(|&i| values[i] - origin).collect();
    let offset = sum(residuals.iter().copied()) / indices.len() as f64;
    if !(origin + offset).is_finite() {
      return Err(invalid("group mean overflow, rescale the covariates"));
    }
    for r in &mut residuals {
      *r -= offset;
    }
    Ok(Some(Self {
      origin,
      offset,
      residuals,
    }))
  }

  fn mean(&self) -> f64 {
    self.origin + self.offset
  }
}

fn compare(arms: &[Vec<usize>; 2], values: &[f64], alpha: f64) -> Result<Comparison, StatsError> {
  let controls = Moments::new(&arms[0], values)?;
  let treated = Moments::new(&arms[1], values)?;
  let mut result = Comparison {
    control_mean: controls.as_ref().map(Moments::mean),
    treated_mean: treated.as_ref().map(Moments::mean),
    difference: None,
    status: TestStatus::MissingArm,
    standard_error: None,
    statistic: None,
    df: None,
    p_value: None,
    rejected: None,
  };
  let (Some(c), Some(t)) = (controls, treated) else {
    return Ok(result);
  };
  let difference = (t.origin - c.origin) + (t.offset - c.offset);
  if !difference.is_finite() {
    return Err(invalid("mean difference overflow, rescale the covariates"));
  }
  result.difference = Some(difference);
  let (nc, nt) = (arms[0].len(), arms[1].len());
  if nc < 2 || nt < 2 {
    result.status = TestStatus::Insufficient;
    return Ok(result);
  }
  let residuals = c.residuals.iter().chain(&t.residuals);
  let scale = residuals.clone().fold(0_f64, |m, x| m.max(x.abs()));
  if scale == 0.0 {
    result.status = TestStatus::NoWithinVariation;
    return Ok(result);
  }
  let df = nc + nt - 2;
  let ss = sum(residuals.map(|x| (x / scale).powi(2)));
  let se = scale * ((ss / df as f64) * (1.0 / nc as f64 + 1.0 / nt as f64)).sqrt();
  let statistic = difference / se;
  let p = student_t_pvalue(statistic, df as f64);
  if !(se.is_finite() && se > 0.0 && statistic.is_finite() && (0.0..=1.0).contains(&p)) {
    return Err(invalid(
      "unrepresentable pooled t test, rescale the variables",
    ));
  }
  result.status = TestStatus::Tested;
  result.df = Some(df);
  result.standard_error = Some(se);
  result.statistic = Some(statistic);
  result.p_value = Some(p);
  result.rejected = Some(p < alpha);
  Ok(result)
}

fn summarize(sorted: &[usize], scores: &[f64]) -> Result<ScoreSummary, StatsError> {
  let n = sorted.len();
  let moments = Moments::new(sorted, scores)?.ok_or_else(|| invalid("empty score sample"))?;
  let ss = sum(moments.residuals.iter().map(|x| x * x));
  let variance = ss / (n - 1) as f64;
  let scale = (ss / n as f64).sqrt();
  let moment =
    |k| (scale > 0.).then(|| sum(moments.residuals.iter().map(|x| (x / scale).powi(k))) / n as f64);
  if variance == 0.0 && scores[sorted[0]] != scores[sorted[n - 1]] {
    return Err(invalid("score variance underflow"));
  }
  let ordered = |i: usize| scores[sorted[i]];
  Ok(ScoreSummary {
    mean: moments.mean(),
    variance,
    standard_deviation: variance.sqrt(),
    skewness: moment(3),
    kurtosis: moment(4),
    smallest: (0..n.min(4)).map(ordered).collect(),
    largest: (n.saturating_sub(4)..n).map(ordered).collect(),
    percentiles: PERCENTILES,
    type_2: PERCENTILES.map(|percent| {
      let rank = percent * n;
      let i = rank / 100;
      if rank.is_multiple_of(100) {
        (ordered(i - 1) + ordered(i)) / 2.
      } else {
        ordered(i)
      }
    }),
  })
}

pub(super) fn validate_scores(treated: &[bool], scores: &[f64]) -> Result<(f64, f64), StatsError> {
  if scores.len() != treated.len() || scores.len() > MAX_ROWS {
    return Err(invalid("expected aligned scores and treatment, N<=100000"));
  }
  let (mut lower, mut upper) = (1_f64, 0_f64);
  let mut count = 0;
  for (&t, &p) in treated.iter().zip(scores) {
    if !(0.0..=1.0).contains(&p) {
      return Err(invalid("scores must be finite and in [0,1]"));
    }
    if t {
      count += 1;
      lower = lower.min(p);
      upper = upper.max(p);
    }
  }
  if count < 2 || scores.len() - count < 2 {
    return Err(invalid(
      "requires at least two complete observations per arm before restriction",
    ));
  }
  Ok((lower, upper))
}

/// Compare score and covariate means by treatment in adaptive score strata.
/// Covariates are column-major, all inputs must be complete and aligned.
/// The optional restriction includes both endpoints of the treated score range.
pub fn balance(
  treated: &[bool],
  scores: &[f64],
  covariates: &[Vec<f64>],
  initial_blocks: usize,
  alpha: f64,
  common_support: bool,
) -> Result<Balance, StatsError> {
  if covariates.is_empty() {
    return Err(invalid("requires 1..32 aligned finite covariates"));
  }
  partition(
    treated,
    scores,
    covariates,
    initial_blocks,
    alpha,
    common_support,
  )
}

// Matching needs just the score partition on the pre-restriction sample.
pub(super) fn partition(
  treated: &[bool],
  scores: &[f64],
  covariates: &[Vec<f64>],
  initial_blocks: usize,
  alpha: f64,
  common_support: bool,
) -> Result<Balance, StatsError> {
  let (treated_minimum, treated_maximum) = validate_scores(treated, scores)?;
  if !(1..=MAX_INITIAL_BLOCKS).contains(&initial_blocks) || !(0. < alpha && alpha < 1.) {
    return Err(invalid("requires 1..256 blocks and 0 < alpha < 1"));
  }
  if covariates.len() > MAX_COVARIATES
    || covariates
      .iter()
      .any(|x| x.len() != scores.len() || x.iter().any(|v| !v.is_finite()))
  {
    return Err(invalid("requires 1..32 aligned finite covariates"));
  }
  let mut sorted: Vec<_> = (0..scores.len())
    .filter(|&i| !common_support || (treated_minimum..=treated_maximum).contains(&scores[i]))
    .collect();
  sorted.sort_by(|&i, &j| scores[i].total_cmp(&scores[j]));
  let nt = treated.iter().filter(|&&t| t).count();
  let mut result = Balance {
    initial_blocks,
    alpha,
    common_support,
    treated_minimum,
    treated_maximum,
    controls: sorted.len() - nt,
    treated: nt,
    summary: summarize(&sorted, scores)?,
    final_intervals: initial_blocks,
    splits: Vec::new(),
    blocks: Vec::new(),
    block_by_observation: vec![None; scores.len()],
  };
  let grid = |j: usize| j as f64 / initial_blocks as f64;
  let mut intervals = (0..initial_blocks)
    .rev()
    .map(|j| (grid(j), grid(j + 1), 0))
    .collect::<Vec<_>>();
  let mut start = 0;
  let mut index = 0;
  while let Some((lower, upper, depth)) = intervals.pop() {
    let end = if upper == 1.0 {
      sorted.len()
    } else {
      start + sorted[start..].partition_point(|&i| scores[i] < upper)
    };
    let mut arms = [Vec::new(), Vec::new()];
    for &i in &sorted[start..end] {
      arms[usize::from(treated[i])].push(i);
    }
    let score = compare(&arms, scores, alpha)?;
    if score.rejected == Some(true) {
      let midpoint = lower.midpoint(upper);
      if depth >= MAX_DEPTH
        || result.final_intervals == MAX_INTERVALS
        || midpoint <= lower
        || midpoint >= upper
      {
        return Err(invalid(
          "score split limit exceeded (512 intervals, depth 32)",
        ));
      }
      result.splits.push(ScoreSplit {
        lower,
        upper,
        midpoint,
        p_value: score.p_value.expect("rejected score test"),
      });
      result.final_intervals += 1;
      intervals.push((midpoint, upper, depth + 1));
      intervals.push((lower, midpoint, depth + 1));
      continue;
    }
    index += 1;
    if end == start {
      continue;
    }
    for &i in &sorted[start..end] {
      result.block_by_observation[i] = Some(index);
    }
    result.blocks.push(BalanceBlock {
      index,
      lower: if common_support {
        lower.max(treated_minimum)
      } else {
        lower
      },
      upper,
      controls: arms[0].len(),
      treated: arms[1].len(),
      score,
      covariates: covariates
        .iter()
        .map(|x| compare(&arms, x, alpha))
        .collect::<Result<_, _>>()?,
    });
    start = end;
  }
  Ok(result)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pooled_covariate_contrast_matches_independent_r() {
    // R 4.6.2 t.test(c(8,9,13), c(1,4,7,5), var.equal=TRUE).
    let test = compare(
      &[vec![0, 1, 2, 3], vec![4, 5, 6]],
      &[1., 4., 7., 5., 8., 9., 13.],
      0.05,
    )
    .unwrap();
    assert_eq!(test.status, TestStatus::Tested);
    assert_eq!(test.df, Some(5));
    assert_eq!(test.difference, Some(5.75));
    assert_eq!(test.rejected, Some(true));
    assert!((test.standard_error.unwrap() - 1.9546952021564212).abs() < 1e-14);
    assert!((test.statistic.unwrap() - 2.9416350915767304).abs() < 1e-14);
    assert!((test.p_value.unwrap() - 0.03219562198772164).abs() < 1e-13);
    let boundary = compare(
      &[vec![0, 1, 2, 3], vec![4, 5, 6]],
      &[1., 4., 7., 5., 8., 9., 13.],
      test.p_value.unwrap(),
    )
    .unwrap();
    assert_eq!(boundary.rejected, Some(false));
  }

  #[test]
  fn inclusive_support_and_cutpoints_keep_original_positions_and_empty_numbers() {
    let t = [false, true, false, true, false, false, true, false];
    let p = [0., 1., 0.25, 0.25, 0.25, 0.9, 0.75, 1.];
    let b = balance(&t, &p, &[vec![3.; 8]], 4, 0.005, true).unwrap();
    assert_eq!(
      b.block_by_observation,
      [
        None,
        Some(4),
        Some(2),
        Some(2),
        Some(2),
        Some(4),
        Some(4),
        Some(4)
      ]
    );
    assert_eq!(b.blocks.len(), 2);
    assert_eq!(b.blocks[0].index, 2);
    assert_eq!(b.blocks[0].score.status, TestStatus::Insufficient);
    assert_eq!(
      b.blocks[1].covariates[0].status,
      TestStatus::NoWithinVariation
    );
    assert_eq!(b.blocks[1].covariates[0].rejected, None);
    let restricted = balance(
      &[true, true, false, false],
      &[0.4, 0.4, 0., 1.],
      &[vec![1.; 4]],
      5,
      0.05,
      true,
    )
    .unwrap();
    assert_eq!(restricted.controls, 0);
    assert_eq!(restricted.blocks[0].score.status, TestStatus::MissingArm);
    assert_eq!(restricted.blocks[0].score.difference, None);
    assert_eq!(restricted.summary.skewness, None);
    assert_eq!(restricted.summary.kurtosis, None);
    assert_eq!(restricted.summary.smallest, vec![0.4, 0.4]);
  }

  #[test]
  fn recursive_splits_use_score_only_and_keep_unavailable_tests() {
    let p = [0.01, 0.011, 0.012, 0.013, 0.19, 0.191, 0.192, 0.193];
    let t = [false, false, false, false, true, true, true, true];
    let b = balance(&t, &p, &[vec![0.; 8]], 1, 0.005, false).unwrap();
    assert_eq!(
      b.splits.iter().map(|s| s.midpoint).collect::<Vec<_>>(),
      [0.5, 0.25, 0.125]
    );
    assert_eq!(b.final_intervals, 4);
    assert_eq!(b.blocks.len(), 2);
    assert_eq!(b.blocks[0].index, 1);
    assert_eq!(b.blocks[1].index, 2);
    assert!(
      b.blocks
        .iter()
        .all(|x| x.score.status == TestStatus::MissingArm && x.score.p_value.is_none())
    );
    let tiny = p.map(|x| x * 1e-13);
    assert!(
      balance(&t, &tiny, &[vec![0.; 8]], 1, 0.005, false)
        .unwrap_err()
        .to_string()
        .contains("split limit")
    );
  }

  #[test]
  fn score_summary_type_two_and_moments_use_the_selected_sample() {
    let s = summarize(
      &[0, 1, 2, 3, 4, 5, 6, 7],
      &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8],
    )
    .unwrap();
    for (q, expected) in s
      .type_2
      .iter()
      .zip([0.1, 0.1, 0.1, 0.25, 0.45, 0.65, 0.8, 0.8, 0.8])
    {
      assert!((q - expected).abs() < 1e-15);
    }
    assert!((s.variance - 0.06).abs() < 1e-15);
    assert!(s.skewness.unwrap().abs() < 1e-14);
    assert!((s.kurtosis.unwrap() - 37. / 21.).abs() < 1e-14);
  }

  #[test]
  fn invalid_inputs_and_unrepresentable_differences_fail_closed() {
    let t = [true, true, false, false];
    let x = [vec![1.; 4]];
    let p = [0.5; 4];
    for bad in [-0.1, 1.0001, f64::NAN, f64::INFINITY] {
      assert!(balance(&t, &[0.5, bad, 0.5, 0.5], &x, 1, 0.05, false).is_err());
    }
    for bad in [0., 1., f64::NAN] {
      assert!(balance(&t, &p, &x, 1, bad, false).is_err());
    }
    for bad in [0, 257] {
      assert!(balance(&t, &p, &x, bad, 0.05, false).is_err());
    }
    assert!(balance(&t, &p, &[vec![1.; 3]], 1, 0.05, false).is_err());
    assert!(balance(&t, &p, &[vec![f64::INFINITY; 4]], 1, 0.05, false).is_err());
    assert!(balance(&t, &p, &[], 1, 0.05, false).is_err());
    assert!(
      balance(
        &t,
        &p,
        &[vec![f64::MAX, f64::MAX, f64::MIN, f64::MIN]],
        1,
        0.05,
        false
      )
      .is_err()
    );
    assert!(balance(&[true; 4], &p, &x, 1, 0.05, false).is_err());
  }
}
