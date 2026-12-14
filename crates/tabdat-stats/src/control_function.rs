//! Unweighted linear control function, one endogenous variable. The generated
//! residual and its coefficient belong to different equations of one system.

use crate::{
  BinaryCluster, EstimationSample, InstrumentalVariablesProblem, NormalEstimate, StatsError,
  estimates::normal_inference,
  matrix::{
    add_compensated, joint_score_sandwich, multiply, qr_decompose_with_response,
    solve_upper_triangular, transpose, xtx_inverse_from_r,
  },
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlFunctionCovariance<'a> {
  Homoskedastic,
  Robust,
  Cluster(&'a str),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlFunctionResult {
  pub outcome: String,
  pub exogenous: Vec<String>,
  pub endogenous: String,
  pub instruments: Vec<String>,
  pub include_intercept: bool,
  pub sample: Option<EstimationSample>,
  pub observation_count: usize,
  pub first_stage_coefficients: Vec<NormalEstimate>,
  pub first_stage_r_squared: Option<f64>,
  /// Included variables, observed endogenous variable, generated residual.
  pub coefficients: Vec<NormalEstimate>,
  pub r_squared: Option<f64>,
  pub robust: bool,
  pub cluster: Option<BinaryCluster>,
  pub covariance_multiplier: f64,
  /// First stage followed by the augmented equation, in reported units.
  pub covariance_parameter_names: Vec<String>,
  pub covariance_matrix: Vec<Vec<f64>>,
}

fn invalid(reason: &str) -> StatsError {
  StatsError::InvalidEstimation(reason.into())
}

fn sum(values: impl Iterator<Item = f64>) -> f64 {
  let (mut total, mut correction) = (0.0, 0.0);
  for v in values {
    add_compensated(&mut total, &mut correction, v);
  }
  total
}

fn norm(values: impl Iterator<Item = f64>) -> Result<f64, StatsError> {
  let norm = values.fold(0.0_f64, f64::hypot);
  if !norm.is_finite() || norm == 0.0 {
    return Err(invalid("zero or nonrepresentable column norm"));
  }
  Ok(norm)
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
  sum(a.iter().zip(b).map(|(x, y)| x * y))
}

pub(crate) struct Equation {
  pub(crate) design: Vec<Vec<f64>>,
  pub(crate) coefficients: Vec<f64>,
  pub(crate) residuals: Vec<f64>,
  pub(crate) inverse: Vec<Vec<f64>>,
  pub(crate) r_squared: Option<f64>,
}

fn fit(design: Vec<Vec<f64>>, y: &[f64], intercept: bool) -> Result<Equation, StatsError> {
  let qr = qr_decompose_with_response(&design, y)?;
  let coefficients = solve_upper_triangular(&qr.r, &qr.qty)?;
  let inverse = xtx_inverse_from_r(&qr.r)?;
  let residuals: Vec<_> = design
    .iter()
    .zip(y)
    .map(|(x, y)| y - dot(x, &coefficients))
    .collect();
  // Both responses have unit norm. A perfect first stage has no usable control,
  // and a perfect augmented equation gives no reliable residual uncertainty.
  let ss = dot(&residuals, &residuals);
  if !ss.is_finite() || ss <= 1e-24 {
    return Err(invalid("perfect or numerically degenerate equation fit"));
  }
  let center = if intercept {
    sum(y.iter().copied()) / y.len() as f64
  } else {
    0.0
  };
  let total = sum(y.iter().map(|v| (v - center).powi(2)));
  let r_squared = (total > 0.0).then(|| 1.0 - ss / total);
  Ok(Equation {
    design,
    coefficients,
    residuals,
    inverse,
    r_squared,
  })
}

fn joint_covariance(
  first: &Equation,
  main: &Equation,
  robust: bool,
  groups: Option<&[String]>,
) -> Result<Vec<Vec<f64>>, StatsError> {
  let p = first.coefficients.len();
  let k = main.coefficients.len();
  let rho = main.coefficients[k - 1];
  // Scores are z*v and w*e. Both the control in w and the regression
  // residual e depend on pi. Retain the e'z derivative even for overidentified
  // IV designs where the sample cross-product need not vanish.
  let mut cross = multiply(&transpose(&main.design)?, &first.design)?;
  for (i, row) in cross.iter_mut().enumerate() {
    for (j, value) in row.iter_mut().enumerate() {
      *value *= rho;
      if i == k - 1 {
        *value -= sum(
          first
            .design
            .iter()
            .zip(&main.residuals)
            .map(|(z, e)| z[j] * e),
        );
      }
    }
  }
  let propagation = multiply(&main.inverse, &cross)?;
  let mut inverse = vec![vec![0.0; p + k]; p + k];
  for (row, b) in inverse.iter_mut().zip(&first.inverse) {
    row[..p].copy_from_slice(b);
  }
  let lower = multiply(&propagation, &first.inverse)?;
  for ((row, l), r) in inverse[p..].iter_mut().zip(&lower).zip(&main.inverse) {
    row[..p].copy_from_slice(l);
    row[p..].copy_from_slice(r);
  }
  if robust || groups.is_some() {
    let scores = first
      .design
      .iter()
      .zip(&first.residuals)
      .zip(main.design.iter().zip(&main.residuals))
      .map(|((z, v), (w, e))| {
        z.iter()
          .map(|a| a * v)
          .chain(w.iter().map(|a| a * e))
          .collect()
      })
      .collect::<Vec<Vec<_>>>();
    return Ok(joint_score_sandwich(&inverse, &scores, groups));
  }
  // Under system homoskedasticity the two score blocks are uncorrelated:
  // v'e vanishes by the second-stage normal equations. Propagate the first
  // equation through the full (generally asymmetric) empirical Jacobian.
  let n = first.residuals.len() as f64;
  let v2 = dot(&first.residuals, &first.residuals) / n;
  let e2 = dot(&main.residuals, &main.residuals) / n;
  let adjustment = multiply(&lower, &transpose(&propagation)?)?;
  for row in &mut inverse {
    for value in &mut row[..p] {
      *value *= v2;
    }
  }
  let (top, bottom) = inverse.split_at_mut(p);
  for (i, row) in bottom.iter_mut().enumerate() {
    for (col, v) in top.iter_mut().zip(&*row) {
      col[p + i] = *v;
    }
    for (j, v) in row[p..].iter_mut().enumerate() {
      *v = e2 * main.inverse[i][j] + v2 * adjustment[i][j];
    }
  }
  Ok(inverse)
}

pub(crate) fn cluster_metadata(
  problem: &InstrumentalVariablesProblem,
  covariance: ControlFunctionCovariance<'_>,
) -> Result<Option<BinaryCluster>, StatsError> {
  let n = problem.response.len();
  if let Some(s) = &problem.sample
    && (s.total_observations.checked_sub(s.dropped_observations) != Some(n)
      || s.retained_indices.windows(2).any(|p| p[0] >= p[1])
      || s
        .retained_indices
        .iter()
        .any(|i| *i >= s.total_observations))
  {
    return Err(invalid("invalid sample identity or count"));
  }
  let groups = problem
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_ref());
  match (covariance, groups) {
    (ControlFunctionCovariance::Cluster(name), Some(g))
      if !name.trim().is_empty() && g.len() == n =>
    {
      let group_count = g.iter().collect::<BTreeSet<_>>().len();
      if group_count < 2 {
        return Err(invalid("at least two clusters are required"));
      }
      Ok(Some(BinaryCluster {
        variable: name.into(),
        group_count,
      }))
    }
    (ControlFunctionCovariance::Cluster(_), _) => {
      Err(invalid("a named key is required for each retained row"))
    }
    (_, Some(_)) => Err(invalid("cluster sample requires clustered inference")),
    (_, None) => Ok(None),
  }
}

/// Shared one-endogenous Gaussian reduced form. Columns of Z and x
/// have unit norm. Validate names, rank requirements and sample first.
pub(crate) struct ScaledFirstStage {
  pub(crate) first: Equation,
  pub(crate) scales: Vec<f64>,
  pub(crate) sx: f64,
  pub(crate) x: Vec<f64>,
}

pub(crate) fn scaled_first_stage(
  problem: &InstrumentalVariablesProblem,
) -> Result<ScaledFirstStage, StatsError> {
  let intercept = problem.include_intercept;
  let p = problem.exogenous_names.len() + problem.instrument_names.len() + usize::from(intercept);
  let mut z: Vec<Vec<f64>> = problem
    .exogenous
    .iter()
    .zip(&problem.instruments)
    .map(|(exog, iv)| {
      intercept
        .then_some(1.0)
        .into_iter()
        .chain(exog.iter().chain(iv).copied())
        .collect()
    })
    .collect();
  let scales = (0..p)
    .map(|j| norm(z.iter().map(|row| row[j])))
    .collect::<Result<Vec<_>, _>>()?;
  for row in &mut z {
    for (a, s) in row.iter_mut().zip(&scales) {
      *a /= s;
    }
  }
  let sx = norm(problem.endogenous.iter().map(|x| x[0]))?;
  let x = problem
    .endogenous
    .iter()
    .map(|x| x[0] / sx)
    .collect::<Vec<_>>();
  let first = fit(z, &x, intercept)?;
  Ok(ScaledFirstStage {
    first,
    scales,
    sx,
    x,
  })
}

/// One endogenous variable, one or more excluded instruments. Sample and
/// cluster indices refer to the common complete cases in original row order.
pub fn fit_control_function(
  problem: &InstrumentalVariablesProblem,
  covariance: ControlFunctionCovariance<'_>,
) -> Result<ControlFunctionResult, StatsError> {
  problem.validate()?;
  if problem.endogenous_names.len() != 1 {
    return Err(invalid("expected exactly one endogenous regressor"));
  }
  let cluster = cluster_metadata(problem, covariance)?;
  let robust = covariance == ControlFunctionCovariance::Robust;
  let n = problem.response.len();
  let intercept = problem.include_intercept;
  let common = problem.exogenous_names.len() + usize::from(intercept);
  let p = common + problem.instrument_names.len();
  let k = common + 2;
  if n <= p.max(k) {
    return Err(StatsError::ZeroDegreesOfFreedom {
      observations: n,
      parameters: p.max(k),
    });
  }
  let ScaledFirstStage {
    first,
    scales,
    sx,
    x,
  } = scaled_first_stage(problem)?;
  // The control shares x's scale, so its derivative with respect to scaled pi remains -z.
  let sy = norm(problem.response.iter().copied())?;
  let y = problem.response.iter().map(|u| u / sy).collect::<Vec<_>>();
  let w = first
    .design
    .iter()
    .zip(&x)
    .zip(&first.residuals)
    .map(|((z, x), v)| z[..common].iter().copied().chain([*x, *v]).collect())
    .collect();
  let main = fit(w, &y, intercept)?;
  let groups = problem
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_deref());
  let mut matrix = joint_covariance(&first, &main, robust, groups)?;
  let multipliers = scales
    .iter()
    .map(|a| sx / a)
    .chain(scales[..common].iter().map(|a| sy / a))
    .chain([sy / sx; 2])
    .collect::<Vec<_>>();
  for i in 0..matrix.len() {
    for j in 0..=i {
      let v = matrix[i][j].midpoint(matrix[j][i]) * multipliers[i] * multipliers[j];
      if !v.is_finite() {
        return Err(invalid("nonfinite joint covariance"));
      }
      matrix[i][j] = v;
      matrix[j][i] = v;
    }
  }
  let reserved = problem
    .exogenous_names
    .iter()
    .chain(&problem.endogenous_names)
    .chain(&problem.instrument_names)
    .collect::<BTreeSet<_>>();
  let unique = |base: &str| {
    let mut name = base.to_owned();
    let mut i = 1;
    while reserved.contains(&name) {
      i += 1;
      name = format!("{base}_{i}");
    }
    name
  };
  let included = intercept
    .then(|| unique("intercept"))
    .into_iter()
    .chain(problem.exogenous_names.iter().cloned());
  let names = included
    .clone()
    .chain(problem.instrument_names.iter().cloned())
    .chain(included)
    .chain(problem.endogenous_names.iter().cloned())
    .chain([unique("cf_residual")]);
  let mut first_stage_coefficients = names
    .zip(first.coefficients.iter().chain(&main.coefficients))
    .enumerate()
    .map(|(i, (name, v))| {
      normal_inference(name, v * multipliers[i], matrix[i][i])
        .ok_or_else(|| invalid("invalid coefficient or variance"))
    })
    .collect::<Result<Vec<_>, _>>()?;
  let coefficients = first_stage_coefficients.split_off(p);
  let covariance_parameter_names = first_stage_coefficients
    .iter()
    .map(|b| format!("first:{}", b.name))
    .chain(coefficients.iter().map(|b| format!("main:{}", b.name)))
    .collect();
  let units = cluster.as_ref().map_or(n, |group| group.group_count);
  Ok(ControlFunctionResult {
    outcome: problem.outcome.clone(),
    exogenous: problem.exogenous_names.clone(),
    endogenous: problem.endogenous_names[0].clone(),
    instruments: problem.instrument_names.clone(),
    include_intercept: intercept,
    sample: problem.sample.clone(),
    observation_count: n,
    first_stage_coefficients,
    first_stage_r_squared: first.r_squared,
    coefficients,
    r_squared: main.r_squared,
    covariance_multiplier: if robust || cluster.is_some() {
      units as f64 / (units - 1) as f64
    } else {
      1.0
    },
    robust,
    cluster,
    covariance_parameter_names,
    covariance_matrix: matrix,
  })
}

impl ControlFunctionResult {
  /// Augmented index with a freshly computed control, in original input units.
  pub fn predict(
    &self,
    exogenous: &[f64],
    endogenous: f64,
    instruments: &[f64],
  ) -> Result<f64, StatsError> {
    let common = exogenous.len() + usize::from(self.include_intercept);
    if exogenous.len() != self.exogenous.len()
      || instruments.len() != self.instruments.len()
      || self.first_stage_coefficients.len() != common + instruments.len()
      || self.coefficients.len() != common + 2
    {
      return Err(invalid(
        "prediction design does not match the fitted equations",
      ));
    }
    let included = self
      .include_intercept
      .then_some(1.0)
      .into_iter()
      .chain(exogenous.iter().copied());
    let first = sum(
      included
        .clone()
        .chain(instruments.iter().copied())
        .zip(&self.first_stage_coefficients)
        .map(|(x, b)| x * b.value),
    );
    let fitted = sum(
      included
        .chain([endogenous, endogenous - first])
        .zip(&self.coefficients)
        .map(|(x, b)| x * b.value),
    );
    if !fitted.is_finite() {
      return Err(invalid("nonfinite control-function prediction"));
    }
    Ok(fitted)
  }
}
