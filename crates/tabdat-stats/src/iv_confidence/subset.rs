//! Subset Anderson–Rubin inference after classical linear IV.
//! See Guggenberger, Kleibergen, Mavroeidis and Chen (2012), Theorem 1.
//! The reference df remove the number of unrestricted endogenous slopes.
use super::{
  ArConfidenceInterval, ArConfidenceSetShape, InstrumentalVariablesProblem, StatsError,
  cholesky_solve, dot, interval, invalid, positive_definite_factor, quadratic_set,
  robust_multi::chi_square_critical_value,
};
use crate::{
  distributions::chi_square_tail,
  iv::{minimum_ratio, partial_ratio_columns},
  matrix::{multiply_vector, qr_decompose_with_response, solve_upper_triangular},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubsetArDesign {
  pub tested_endogenous: Vec<String>,
  pub nuisance_endogenous: Vec<String>,
  pub excluded_instruments: Vec<String>,
  pub observation_count: usize,
  pub auxiliary_parameter_count: usize,
  pub auxiliary_residual_df: usize,
  pub degrees_of_freedom: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubsetAndersonRubinResult {
  #[serde(flatten)]
  pub design: SubsetArDesign,
  pub null_values: Vec<f64>,
  pub statistic: f64,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubsetAndersonRubinConfidenceSet {
  #[serde(flatten)]
  pub design: SubsetArDesign,
  pub confidence_level: f64,
  pub critical_chi_square: f64,
  pub shape: ArConfidenceSetShape,
  pub intervals: Vec<ArConfidenceInterval>,
  pub all_real_conservative_fallback: bool,
}

struct Design {
  meta: SubsetArDesign,
  targets: Vec<usize>,
  // Normalized [C, Z, W], with C the included instruments (including any
  // constant), Z the excluded instruments and W the nuisance endogenous block.
  design: Vec<Vec<f64>>,
}

struct Coordinates {
  h: Vec<f64>,
  e: Vec<f64>,
  scale: f64,
}

fn normalize(values: &mut [f64]) -> Result<f64, StatsError> {
  if values.iter().any(|x| !x.is_finite()) {
    return Err(invalid("nonfinite subset AR input or adjusted response"));
  }
  let scale = values.iter().fold(0_f64, |m, x| m.max(x.abs()));
  if scale == 0. {
    return Err(invalid("zero subset AR response or target column"));
  }
  for x in values {
    *x /= scale;
  }
  Ok(scale)
}

impl Design {
  fn new(p: &InstrumentalVariablesProblem, names: &[String]) -> Result<Self, StatsError> {
    p.validate()?;
    let m = p.endogenous_names.len();
    if names.is_empty() || names.len() >= m {
      return Err(invalid(
        "subset AR requires at least one tested and one unrestricted endogenous coefficient",
      ));
    }
    let mut targets = Vec::with_capacity(names.len());
    for name in names {
      let j = p
        .endogenous_names
        .iter()
        .position(|x| x == name)
        .ok_or_else(|| invalid("subset AR names must be retained endogenous variables"))?;
      if targets.contains(&j) {
        return Err(invalid("repeated subset AR coefficient"));
      }
      targets.push(j);
    }
    let nuisance = (0..m).filter(|i| !targets.contains(i)).collect::<Vec<_>>();
    let q = p.instrument_names.len();
    let k = usize::from(p.include_intercept) + p.exogenous_names.len() + q;
    let n = p.response.len();
    if n <= k + nuisance.len() {
      return Err(invalid(
        "subset AR needs residual df after the full instrument and nuisance design",
      ));
    }
    let meta = SubsetArDesign {
      tested_endogenous: names.to_vec(),
      nuisance_endogenous: nuisance
        .iter()
        .map(|&i| p.endogenous_names[i].clone())
        .collect(),
      excluded_instruments: p.instrument_names.clone(),
      observation_count: n,
      auxiliary_parameter_count: k,
      auxiliary_residual_df: n - k,
      degrees_of_freedom: q - nuisance.len(),
    };
    let mut design = (0..n)
      .map(|i| {
        p.include_intercept
          .then_some(1.)
          .into_iter()
          .chain(p.exogenous[i].iter().copied())
          .chain(p.instruments[i].iter().copied())
          .chain(nuisance.iter().map(|&j| p.endogenous[i][j]))
          .collect::<Vec<_>>()
      })
      .collect::<Vec<_>>();
    for j in 0..design[0].len() {
      let norm = design.iter().fold(0_f64, |v, row| v.hypot(row[j]));
      if !norm.is_finite() || norm <= 0. {
        return Err(invalid("invalid subset AR design column norm"));
      }
      for row in &mut design {
        row[j] /= norm;
      }
    }
    Ok(Self {
      meta,
      targets,
      design,
    })
  }

  // With Q_Z and Q_W orthogonalized in that order after C, let
  // U = R_ZW R_WW^-1, h = Q_Z'a - U Q_W'a and e = M_[C Z W] a.
  // Every nuisance choice has projected and residual sums of squares
  // ||h + U g||² and ||e||² + ||g||² for a freely varying g.
  fn coordinates(&self, mut a: Vec<f64>) -> Result<(Vec<Vec<f64>>, Coordinates), StatsError> {
    let scale = normalize(&mut a)?;
    let qr = qr_decompose_with_response(&self.design, &a).map_err(|_| {
      invalid("subset AR needs full-rank instruments and independent nuisance innovations")
    })?;
    let k = self.meta.auxiliary_parameter_count;
    let q = self.meta.excluded_instruments.len();
    let columns = partial_ratio_columns(&qr.r, k, q).map_err(invalid)?;
    let mut h = qr.qty[k - q..k].to_vec();
    for (column, b) in columns.iter().zip(&qr.qty[k..]) {
      for (value, x) in h.iter_mut().zip(column) {
        *value -= x * b;
      }
    }
    let beta = solve_upper_triangular(&qr.r, &qr.qty)?;
    let fitted = multiply_vector(&self.design, &beta)?;
    let e: Vec<_> = a.iter().zip(&fitted).map(|(y, m)| y - m).collect();
    if h.iter().chain(&e).any(|v| !v.is_finite()) {
      return Err(invalid("nonfinite subset AR coordinates"));
    }
    Ok((columns, Coordinates { h, e, scale }))
  }
}

/// Minimize the homoskedastic AR ratio over all untested endogenous
/// coefficients. The chi-square tail is an asymptotic upper bound.
pub fn subset_anderson_rubin_test(
  p: &InstrumentalVariablesProblem,
  names: &[String],
  null: &[f64],
) -> Result<SubsetAndersonRubinResult, StatsError> {
  let design = Design::new(p, names)?;
  if null.len() != names.len() || null.iter().any(|v| !v.is_finite()) {
    return Err(invalid(
      "subset AR requires one finite null value per tested coefficient",
    ));
  }
  let adjusted = p
    .response
    .iter()
    .zip(&p.endogenous)
    .map(|(&y, x)| {
      design
        .targets
        .iter()
        .zip(null)
        .fold(y, |a, (&j, b)| a - x[j] * b)
    })
    .collect();
  let (mut columns, reduced) = design.coordinates(adjusted)?;
  let norm = dot(&reduced.e, &reduced.e).sqrt();
  if !norm.is_finite() || norm <= 1e-12 {
    return Err(invalid(
      "subset AR adjusted response has degenerate conditional residuals",
    ));
  }
  columns.push(reduced.h.into_iter().map(|x| x / norm).collect());
  let statistic =
    minimum_ratio(columns).map_err(invalid)? * design.meta.auxiliary_residual_df as f64;
  let p_value = chi_square_tail(statistic, design.meta.degrees_of_freedom);
  if !statistic.is_finite() || !p_value.is_finite() {
    return Err(invalid("nonfinite subset AR statistic or probability"));
  }
  Ok(SubsetAndersonRubinResult {
    design: design.meta,
    null_values: null.to_vec(),
    statistic,
    p_value,
  })
}

fn degenerate_at_some_null(y: &[f64], x: &[f64]) -> bool {
  let yy = dot(y, y);
  if yy <= 1e-24 {
    return true;
  }
  // A target can lie exactly in span(C,Z,W), e.g. schooling when
  // experience = age - schooling - 6. Then e does not depend on b.
  let xx = dot(x, x);
  if xx <= 1e-24 {
    return false;
  }
  let slope = dot(x, y) / xx;
  y.iter()
    .zip(x)
    .map(|(y, x)| (y - slope * x).powi(2))
    .sum::<f64>()
    <= 1e-24 * yy
}

/// Invert the reduced-df subset statistic for one named coefficient. The
/// older projection of a joint finite-sample F region is a separate command.
pub fn subset_anderson_rubin_confidence_set(
  p: &InstrumentalVariablesProblem,
  name: &str,
  level: f64,
) -> Result<SubsetAndersonRubinConfidenceSet, StatsError> {
  if !level.is_finite() || level <= 0. || level >= 100. {
    return Err(invalid(
      "subset AR level must be strictly between zero and 100",
    ));
  }
  let design = Design::new(p, &[name.into()])?;
  let alpha = 1. - level / 100.;
  if alpha <= 0. || alpha >= 1. {
    return Err(invalid(
      "subset AR probability is outside numerical resolution",
    ));
  }
  let critical = chi_square_critical_value(alpha, design.meta.degrees_of_freedom)?;
  let t = critical / design.meta.auxiliary_residual_df as f64;
  if !t.is_finite() || t <= 0. {
    return Err(invalid("unavailable subset AR critical value"));
  }
  let (u, y) = design.coordinates(p.response.clone())?;
  let (_, x) = design.coordinates(
    p.endogenous
      .iter()
      .map(|row| row[design.targets[0]])
      .collect(),
  )?;
  if degenerate_at_some_null(&y.e, &x.e) {
    return Err(invalid(
      "subset AR residual variance degenerates along the tested coefficient",
    ));
  }
  let mut result = SubsetAndersonRubinConfidenceSet {
    design: design.meta,
    confidence_level: level,
    critical_chi_square: critical,
    shape: ArConfidenceSetShape::AllReal,
    intervals: vec![interval(None, None)],
    all_real_conservative_fallback: false,
  };
  // If some nuisance direction has a strictly negative quadratic,
  // every proposed coefficient is accepted in the limit along it.
  let min = minimum_ratio(u.clone()).map_err(invalid)?;
  if min < t * (1. - 1e-12) {
    return Ok(result);
  }
  let curvature = u
    .iter()
    .enumerate()
    .map(|(i, a)| {
      u.iter()
        .enumerate()
        .map(|(j, b)| dot(a, b) - if i == j { t } else { 0. })
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  let Some((scales, lower)) = positive_definite_factor(&curvature) else {
    result.all_real_conservative_fallback = true;
    return Ok(result);
  };
  if min <= t * (1. + 1e-12) {
    result.all_real_conservative_fallback = true;
    return Ok(result);
  }
  // Evaluate the minimized quadratic using the profiled residuals.
  // Subtracting two nearly equal large squared norms can lose precision.
  let profile = |mut v: Coordinates| -> Result<Coordinates, StatsError> {
    let rhs = u
      .iter()
      .zip(&scales)
      .map(|(col, s)| dot(col, &v.h) / s)
      .collect::<Vec<_>>();
    let solution = cholesky_solve(&lower, &rhs)
      .ok_or_else(|| invalid("nonfinite subset AR nuisance solution"))?;
    for ((col, value), scale) in u.iter().zip(solution).zip(&scales) {
      let g = value / scale;
      for (h, x) in v.h.iter_mut().zip(col) {
        *h -= x * g;
      }
      v.e.push(g);
    }
    Ok(v)
  };
  let x = profile(x)?;
  let y = profile(y)?;
  let bilinear = |v: &Coordinates, w: &Coordinates| dot(&v.h, &w.h) - t * dot(&v.e, &w.e);
  let (shape, mut intervals) =
    quadratic_set(bilinear(&x, &x), -2. * bilinear(&x, &y), bilinear(&y, &y))?;
  for part in &mut intervals {
    for b in [&mut part.lower, &mut part.upper].into_iter().flatten() {
      let before = *b;
      *b *= y.scale / x.scale;
      if !b.is_finite() || (before != 0. && *b == 0.) {
        return Err(invalid("subset AR endpoint exceeds numerical resolution"));
      }
    }
  }
  if shape == ArConfidenceSetShape::Bounded && intervals[0].lower >= intervals[0].upper
    || shape == ArConfidenceSetShape::Disjoint && intervals[0].upper >= intervals[1].lower
  {
    return Err(invalid("subset AR endpoints collapsed"));
  }
  result.shape = shape;
  result.intervals = intervals;
  Ok(result)
}
