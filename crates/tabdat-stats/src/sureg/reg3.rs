//! Three-stage least squares on a common, unweighted estimation sample.
//! Use the full system instrument list for each first stage. Only endogenous
//! regressors are replaced in the GLS design. Residuals always use actual X.
use super::*;
use crate::{FirstStageDiagnostic, InstrumentalVariablesProblem};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reg3Spec {
  pub equations: Vec<SurEquation>,
  /// Additional endogenous regressors, in addition to all equation outcomes.
  pub endogenous: Vec<String>,
  /// Additional excluded instruments, absent from the structural equations.
  pub exogenous: Vec<String>,
  pub ireg3: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reg3Design {
  /// Unique input columns in first appearance order, then extra instruments.
  pub columns: Vec<String>,
  pub endogenous: Vec<String>,
  /// Common instruments excluding the implicit intercept.
  pub instruments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquationFirstStage {
  pub outcome: String,
  pub diagnostics: Vec<FirstStageDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reg3Iteration {
  pub iterations: usize,
  pub tolerance: f64,
  pub max_relative_step: f64,
  pub max_covariance_change: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reg3Fit {
  #[serde(flatten)]
  pub model: LinearSystemFit,
  pub endogenous: Vec<String>,
  pub instruments: Vec<String>,
  pub first_stage: Vec<EquationFirstStage>,
  /// Structural coefficients in the same order as the joint estimates.
  pub two_stage_coefficients: Vec<f64>,
  pub initial_residual_covariance: Vec<Vec<f64>>,
  /// Weighting covariance used by the final GLS solve, divisor N.
  pub residual_covariance: Vec<Vec<f64>>,
  pub residual_correlation: Vec<Vec<f64>>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub iteration: Option<Reg3Iteration>,
}

fn problem(reason: &str) -> StatsError {
  StatsError::InvalidEstimation(reason.into())
}

fn system_error(e: StatsError) -> StatsError {
  if let StatsError::InvalidEstimation(text) = &e
    && let Some(reason) = text.strip_prefix("sureg: ")
  {
    return problem(reason);
  }
  e
}

impl Reg3Spec {
  pub fn design(&self, n: usize) -> Result<Reg3Design, StatsError> {
    validate_sur_design(&self.equations, n).map_err(system_error)?;
    let mut columns = Vec::new();
    let mut aliases = BTreeMap::new();
    let mut endogenous = self
      .equations
      .iter()
      .map(|eq| eq.outcome.clone())
      .collect::<Vec<_>>();
    for name in self
      .equations
      .iter()
      .flat_map(|eq| std::iter::once(&eq.outcome).chain(&eq.predictors))
    {
      if let Some(old) = aliases.insert(name.to_ascii_lowercase(), name) {
        if old != name {
          return Err(problem(
            "use consistent column capitalization across equations",
          ));
        }
      } else {
        columns.push(name.clone());
      }
    }
    for name in &self.endogenous {
      if !columns.contains(name) || endogenous.contains(name) {
        return Err(problem(
          "endog() must name distinct additional structural regressors",
        ));
      }
      endogenous.push(name.clone());
    }
    for name in &self.exogenous {
      if name.trim().is_empty()
        || name.eq_ignore_ascii_case("intercept")
        || aliases.insert(name.to_ascii_lowercase(), name).is_some()
      {
        return Err(problem(
          "exog() must name distinct instruments outside the equations",
        ));
      }
      columns.push(name.clone());
    }
    let instruments = columns
      .iter()
      .filter(|name| !endogenous.contains(name))
      .cloned()
      .collect::<Vec<_>>();
    let q = instruments.len() + 1;
    if q > 32 {
      return Err(problem("at most 31 system instruments plus the intercept"));
    }
    let mut targets = 0;
    for eq in &self.equations {
      let count = eq
        .predictors
        .iter()
        .filter(|name| endogenous.contains(name))
        .count();
      let included = eq.predictors.len() - count;
      let excluded = instruments.len() - included;
      if count > excluded {
        return Err(StatsError::Underidentified {
          endogenous_regressors: count,
          excluded_instruments: excluded,
        });
      }
      targets += count;
    }
    if targets == 0 {
      return Err(problem(
        "reg3 requires an endogenous regressor. Use sureg for exogenous equations",
      ));
    }
    if (n as u64) * (q as u64).pow(2) * targets as u64 > 100_000_000 {
      return Err(problem(
        "first stages exceed 100000000 input rows times squared instrument width times endogenous terms",
      ));
    }
    Ok(Reg3Design {
      columns,
      endogenous,
      instruments,
    })
  }
}

struct Inputs<'a> {
  data: &'a [Vec<f64>],
  index: BTreeMap<&'a str, usize>,
  scale: Vec<f64>,
  roles: &'a Reg3Design,
}

impl Inputs<'_> {
  fn normalized(&self, names: &[String]) -> Vec<Vec<f64>> {
    let positions = names
      .iter()
      .map(|s| self.index[s.as_str()])
      .collect::<Vec<_>>();
    self
      .data
      .iter()
      .map(|row| positions.iter().map(|&j| row[j] / self.scale[j]).collect())
      .collect()
  }

  fn equation(
    &self,
    eq: &SurEquation,
    rows: &[Vec<f64>],
    projected: &mut [Vec<f64>],
    start: usize,
  ) -> Result<(Stage, Vec<FirstStageDiagnostic>), StatsError> {
    let (endogenous_names, exogenous_names): (Vec<_>, Vec<_>) = eq
      .predictors
      .iter()
      .cloned()
      .partition(|name| self.roles.endogenous.contains(name));
    let width = eq.predictors.len() + 1;
    if endogenous_names.is_empty() {
      return Ok((initial_ols(rows, start, width)?, Vec::new()));
    }
    let instrument_names = self
      .roles
      .instruments
      .iter()
      .filter(|v| !exogenous_names.contains(v))
      .cloned()
      .collect::<Vec<_>>();
    let y_scale = self.scale[self.index[eq.outcome.as_str()]];
    let iv = InstrumentalVariablesProblem {
      outcome: eq.outcome.clone(),
      response: rows.iter().map(|row| row[start] / y_scale).collect(),
      exogenous: self.normalized(&exogenous_names),
      endogenous: self.normalized(&endogenous_names),
      instruments: self.normalized(&instrument_names),
      exogenous_names,
      endogenous_names,
      instrument_names,
      include_intercept: true,
      sample: None,
    };
    let first = crate::iv::system_projection(&iv)?;
    let mut scales = vec![1.];
    let mut b = vec![0.; start];
    b.push(first.coefficients[0]);
    for (j, name) in eq.predictors.iter().enumerate() {
      let pos = iv
        .exogenous_names
        .iter()
        .chain(&iv.endogenous_names)
        .position(|v| v == name)
        .ok_or_else(|| problem("missing structural term in the first stage"))?
        + 1;
      let scale = self.scale[self.index[name.as_str()]];
      scales.push(scale);
      b.push(first.coefficients[pos]);
      if pos > iv.exogenous_names.len() {
        for (dest, src) in projected.iter_mut().zip(&first.design) {
          dest[start + 1 + j] = finite(src[pos] * scale)?;
        }
      }
    }
    // These are the 2SLS estimates in normalized units. Reconstruct
    // residuals on the observed structural rows before estimating Sigma.
    let mut stage = Stage {
      start,
      scales,
      y_scale,
      coefficients: vec![0.; width],
      residual: vec![0.; rows.len()],
      rms: 1.,
    };
    iterated::update(&mut stage, rows, &b)?;
    Ok((stage, first.diagnostics))
  }
}

/// Complete rows follow [Reg3Design::columns] in the original data order.
pub fn fit_reg3(spec: &Reg3Spec, data: &[Vec<f64>]) -> Result<Reg3Fit, StatsError> {
  fit(spec, data).map_err(system_error)
}

fn fit(spec: &Reg3Spec, data: &[Vec<f64>]) -> Result<Reg3Fit, StatsError> {
  let n = data.len();
  let roles = spec.design(n)?;
  if n <= roles.instruments.len() + 1 {
    return Err(problem(
      "more complete rows than first-stage parameters are required",
    ));
  }
  let mut scale = vec![0_f64; roles.columns.len()];
  for row in data {
    if row.len() != scale.len() || row.iter().any(|x| !x.is_finite()) {
      return Err(problem(
        "complete finite rows must follow the unique system columns",
      ));
    }
    for (s, &x) in scale.iter_mut().zip(row) {
      *s = s.max(x.abs());
    }
  }
  if scale.contains(&0.) {
    return Err(problem("all-zero system variable"));
  }
  let input = Inputs {
    data,
    scale,
    roles: &roles,
    index: roles
      .columns
      .iter()
      .enumerate()
      .map(|(j, k)| (k.as_str(), j))
      .collect(),
  };
  let order = spec
    .equations
    .iter()
    .flat_map(|eq| std::iter::once(&eq.outcome).chain(&eq.predictors))
    .map(|name| input.index[name.as_str()])
    .collect::<Vec<_>>();
  let rows = data
    .iter()
    .map(|row| order.iter().map(|&j| row[j]).collect())
    .collect::<Vec<Vec<f64>>>();
  let mut projected = rows.clone();
  let mut stages = Vec::new();
  let mut first_stage = Vec::new();
  let mut two_stage_coefficients = Vec::new();
  for eq in &spec.equations {
    let (stage, diagnostics) =
      input.equation(eq, &rows, &mut projected, two_stage_coefficients.len())?;
    for (&b, &scale) in stage.coefficients.iter().zip(&stage.scales) {
      two_stage_coefficients.push(finite(b * stage.y_scale / scale)?);
    }
    stages.push(stage);
    first_stage.push(EquationFirstStage {
      outcome: eq.outcome.clone(),
      diagnostics,
    });
  }
  let initial = residual_system(&stages, n)?;
  let solution = solve_system(
    &rows,
    Some(&projected),
    &mut stages,
    &initial,
    order.len(),
    spec.ireg3,
  )?;
  let model = report_system(&spec.equations, &rows, &stages, &solution)?;
  let (residual_covariance, residual_correlation, iteration) = match solution.iteration {
    None => (initial.covariance.clone(), initial.correlation, None),
    Some(it) => (
      it.residual_covariance,
      it.residual_correlation,
      Some(Reg3Iteration {
        iterations: it.iterations,
        tolerance: it.tolerance,
        max_relative_step: it.max_relative_step,
        max_covariance_change: it.max_covariance_change,
      }),
    ),
  };
  Ok(Reg3Fit {
    model,
    endogenous: roles.endogenous,
    instruments: roles.instruments,
    first_stage,
    two_stage_coefficients,
    initial_residual_covariance: initial.covariance,
    residual_covariance,
    residual_correlation,
    iteration,
  })
}
