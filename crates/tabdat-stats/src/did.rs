//! Two-way fixed effects for common-adoption difference in differences.
//! Unit demeaning followed by explicit time indicators handles ragged panels.
use crate::{
  CovarianceMatrix, CovarianceType, EstimationProblem, EstimationSample, LeastSquaresOptions,
  PostEstimationModel, StatsError, TreatmentPanel, fit_least_squares_with_options,
  matrix::{add_compensated, student_t_pvalue, student_t_quantile},
  panel_means::{PanelGroups, average},
  treatment_panel::invalid,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DidCoefficient {
  pub name: String,
  pub value: f64,
  pub standard_error: f64,
  pub statistic: Option<f64>,
  pub p_value: Option<f64>,
  pub confidence_lower: Option<f64>,
  pub confidence_upper: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DidCell {
  pub treated: bool,
  pub post: bool,
  pub count: usize,
  pub mean: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DidResult {
  pub outcome: String,
  pub controls: Vec<String>,
  pub treatment_variable: String,
  pub post_variable: String,
  pub id_variable: String,
  pub time_variable: String,
  pub complete_observations: usize,
  pub observation_count: usize,
  pub candidate_group_count: usize,
  pub group_count: usize,
  pub treated_units: usize,
  pub period_count: usize,
  pub pre_period_count: usize,
  pub df_residual: usize,
  pub inference_degrees_of_freedom: usize,
  pub covariance_multiplier: f64,
  pub coefficients: Vec<DidCoefficient>,
  pub covariance: CovarianceMatrix,
  pub sample: EstimationSample,
  /// Cells in order untreated pre, untreated post, treated pre, treated post.
  pub cells: [DidCell; 4],
  pub treated_change: f64,
  pub untreated_change: f64,
  pub raw_diff_in_diff: f64,
}

impl DidResult {
  pub fn inference_model(&self) -> PostEstimationModel {
    PostEstimationModel {
      parameter_names: self.covariance.parameter_names.clone(),
      parameters: self.coefficients.iter().map(|b| b.value).collect(),
      covariance: self.covariance.clone(),
      degrees_of_freedom: self.inference_degrees_of_freedom,
    }
  }

  /// Like the original did workflow, xb excludes absorbed unit and time effects.
  pub fn index(&self, controls: &[f64], treated: bool, post: bool) -> Result<f64, StatsError> {
    if controls.len() != self.controls.len() || self.coefficients.len() != controls.len() + 1 {
      return Err(invalid("incorrect number of controls in did prediction"));
    }
    let (mut sum, mut correction) = (0., 0.);
    for (x, b) in controls
      .iter()
      .copied()
      .chain([f64::from(treated && post)])
      .zip(&self.coefficients)
    {
      add_compensated(&mut sum, &mut correction, x * b.value);
    }
    if !sum.is_finite() {
      return Err(invalid("did prediction overflowed"));
    }
    Ok(sum)
  }
}

fn cell(treated: bool, post: bool, values: &[f64]) -> Result<DidCell, StatsError> {
  Ok(DidCell {
    treated,
    post,
    count: values.len(),
    mean: average(values.iter().copied())?,
  })
}

/// Jointly complete rows, retaining only units contributing on both sides
/// of the common adoption date. Both arms must overlap in each used period.
pub fn fit_did(panel: &TreatmentPanel, mode: CovarianceType) -> Result<DidResult, StatsError> {
  let candidate_group_count = panel.validate()?;
  if let CovarianceType::Cluster(name) = &mode
    && name != &panel.id_variable
  {
    return Err(invalid("cluster must name the declared panel id"));
  }
  if panel.controls.iter().any(|v| v == "did_interaction") {
    return Err(invalid(
      "did_interaction is reserved for the treatment contrast",
    ));
  }
  let mut present = BTreeMap::new();
  let mut retained = Vec::new();
  for (i, r) in panel.rows.iter().enumerate() {
    if let Some(post) = r.post
      && r.treated.is_some()
      && r.outcome.is_some()
      && r.controls.iter().all(Option::is_some)
    {
      retained.push(i);
      present.entry(&r.unit).or_insert([false; 2])[usize::from(post)] = true;
    }
  }
  let complete_observations = retained.len();
  retained.retain(|&i| present[&panel.rows[i].unit] == [true, true]);
  let n = retained.len();
  if n == 0 {
    return Err(invalid(
      "requires units with complete pre and post observations",
    ));
  }
  let mut dates = BTreeMap::new();
  let mut arms = [BTreeSet::new(), BTreeSet::new()];
  let mut cells: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::new());
  let mut ids = Vec::with_capacity(n);
  for &i in &retained {
    let row = &panel.rows[i];
    let d = usize::from(row.treated.unwrap());
    let post = row.post.unwrap();
    dates.entry(row.period).or_insert((post, [false; 2])).1[d] = true;
    arms[d].insert(&row.unit);
    cells[2 * d + usize::from(post)].push(row.outcome.unwrap());
    ids.push(row.unit.clone());
  }
  if dates.values().any(|(_, a)| *a != [true, true]) {
    return Err(invalid(
      "both treatment groups required in each retained period",
    ));
  }
  let treated_units = arms[1].len();
  let g = arms[0].len() + treated_units;
  let t = dates.len();
  let pre_period_count = dates.values().filter(|(post, _)| !*post).count();
  let visible = panel.controls.len() + 1;
  let p = visible + t - 1;
  if n <= g + p {
    return Err(StatsError::ZeroDegreesOfFreedom {
      observations: n,
      parameters: g + p,
    });
  }
  if p > 64 || n.saturating_mul(p * p) > 20_000_000 {
    return Err(invalid("two-way design exceeds work limit"));
  }
  let df = n - g - p;
  let cells = [
    cell(false, false, &cells[0])?,
    cell(false, true, &cells[1])?,
    cell(true, false, &cells[2])?,
    cell(true, true, &cells[3])?,
  ];
  let untreated_change = cells[1].mean - cells[0].mean;
  let treated_change = cells[3].mean - cells[2].mean;
  let raw_diff_in_diff = treated_change - untreated_change;
  if !raw_diff_in_diff.is_finite() {
    return Err(invalid("raw contrast overflowed"));
  }

  let mut names = panel.controls.clone();
  names.push("did_interaction".into());
  let slope_names = names.clone();
  names.extend((1..t).map(|j| format!("(time {j})")));
  let mut y = Vec::with_capacity(n);
  let mut x = Vec::with_capacity(n);
  for &i in &retained {
    let r = &panel.rows[i];
    y.push(r.outcome.unwrap());
    let mut values = Vec::with_capacity(p);
    values.extend(r.controls.iter().map(|v| v.unwrap()));
    values.push(f64::from(r.treated.unwrap() && r.post.unwrap()));
    values.extend(dates.keys().skip(1).map(|d| f64::from(*d == r.period)));
    x.push(values);
  }
  let groups = PanelGroups::new(&ids);
  let sample = EstimationSample::new(
    retained,
    panel.rows.len(),
    panel.rows.len() - n,
    None,
    Some(ids),
  )?;
  // Subtract a group reference first to preserve small contrasts at
  // large common offsets. Use the same projection for all time indicators.
  for rows in &groups.members {
    let first = rows[0];
    let base_y = y[first];
    let base_x = x[first].clone();
    let mean_y = average(rows.iter().map(|&i| y[i] - base_y))?;
    let mean_x = (0..p)
      .map(|j| average(rows.iter().map(|&i| x[i][j] - base_x[j])))
      .collect::<Result<Vec<_>, _>>()?;
    for &i in rows {
      y[i] = (y[i] - base_y) - mean_y;
      for j in 0..p {
        x[i][j] = (x[i][j] - base_x[j]) - mean_x[j];
      }
    }
  }
  let mut scale = vec![0.0_f64; p];
  for row in &x {
    for (s, v) in scale.iter_mut().zip(row) {
      *s = s.hypot(*v);
    }
  }
  if scale.iter().any(|s| !s.is_finite() || *s == 0.) {
    return Err(invalid(
      "controls and interaction require finite within-unit variation",
    ));
  }
  for row in &mut x {
    for (v, s) in row.iter_mut().zip(&scale) {
      *v /= s;
    }
  }
  let problem = EstimationProblem::new(&panel.outcome, names, y, x)?
    .with_intercept(false)
    .with_sample(sample.clone());
  let fit = fit_least_squares_with_options(
    &problem,
    &LeastSquaresOptions {
      covariance_type: mode.clone(),
    },
  )?;
  let n_f = n as f64;
  let g_f = g as f64;
  // One-way CR1 already treats the absorbed unit effects as nested.
  // Classical and HC1 must instead account for all G lost degrees of freedom.
  let (adjust, covariance_multiplier, inference_df) = match &mode {
    CovarianceType::Cluster(_) => (1., g_f / (g_f - 1.) * (n_f - 1.) / (n - p) as f64, g - 1),
    CovarianceType::RobustHc1 => ((n - p) as f64 / df as f64, n_f / df as f64, df),
    CovarianceType::NonRobust => ((n - p) as f64 / df as f64, 1., df),
  };
  let mut v = vec![vec![0.; visible]; visible];
  for (i, row) in v.iter_mut().enumerate() {
    for (j, entry) in row.iter_mut().enumerate() {
      *entry = fit.covariance.matrix[i][j] * adjust / scale[i] / scale[j];
      if !entry.is_finite() || (i == j && *entry < 0.) {
        return Err(invalid("invalid slope covariance"));
      }
    }
  }
  let covariance = CovarianceMatrix::new(slope_names.clone(), mode, v)?;
  let mut coefficients = Vec::new();
  let critical = student_t_quantile(0.975, inference_df as f64);
  for (j, name) in slope_names.into_iter().enumerate() {
    let value = fit.coefficients[j].value / scale[j];
    if !value.is_finite() {
      return Err(invalid("nonfinite did slope"));
    }
    let se = covariance.matrix[j][j].sqrt();
    let t = value / se;
    let lower = value - critical * se;
    let upper = value + critical * se;
    let available = se > 0. && [t, lower, upper].iter().all(|x| x.is_finite());
    coefficients.push(DidCoefficient {
      name,
      value,
      standard_error: se,
      statistic: available.then_some(t),
      p_value: available.then(|| student_t_pvalue(t, inference_df as f64)),
      confidence_lower: available.then_some(lower),
      confidence_upper: available.then_some(upper),
    });
  }
  Ok(DidResult {
    outcome: panel.outcome.clone(),
    controls: panel.controls.clone(),
    treatment_variable: panel.treatment_variable.clone(),
    post_variable: panel.post_variable.clone(),
    id_variable: panel.id_variable.clone(),
    time_variable: panel.time_variable.clone(),
    complete_observations,
    observation_count: n,
    candidate_group_count,
    group_count: g,
    treated_units,
    period_count: t,
    pre_period_count,
    df_residual: df,
    inference_degrees_of_freedom: inference_df,
    covariance_multiplier,
    coefficients,
    covariance,
    sample,
    cells,
    treated_change,
    untreated_change,
    raw_diff_in_diff,
  })
}
