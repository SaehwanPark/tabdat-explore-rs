use crate::*;
use tabdat_stats::{
  ControlFunctionCovariance, ControlFunctionResult, EstimationSample, InstrumentalVariablesProblem,
};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::CfRegressFailed(reason.to_string())
}

/// The binary outcome, if present, is read last so that values outside
/// {0,1} are rejected only after the numeric design is complete.
#[derive(Clone, Copy)]
pub(crate) enum SingleEndogenousRows {
  Linear,
  Binary,
  BinaryPrediction,
}

impl SingleEndogenousRows {
  fn error(self, reason: impl ToString) -> RuntimeError {
    match self {
      Self::Linear => failed(reason),
      _ => RuntimeError::IvProbitFailed(reason.to_string()),
    }
  }
}

impl Session {
  /// Numeric inputs in positional order. Keep the cluster key in its native
  /// type until the entire numeric row has passed complete-case selection.
  pub(crate) fn visit_single_endogenous_rows(
    &self,
    mode: SingleEndogenousRows,
    names: &[&String],
    cluster: Option<&str>,
    mut visit: impl FnMut(Option<&[f64]>, Option<String>) -> Result<(), RuntimeError>,
  ) -> Result<(), RuntimeError> {
    let command = match mode {
      SingleEndogenousRows::Linear => "cfregress",
      SingleEndogenousRows::Binary => "ivprobit",
      SingleEndogenousRows::BinaryPrediction => "predict",
    };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?;
    let columns = dataset
      .columns
      .iter()
      .map(|c| (c.name.as_str(), c.data_type.as_str()))
      .collect::<HashMap<_, _>>();
    let required = names.iter().map(|v| v.as_str()).chain(cluster);
    let missing = required
      .clone()
      .filter(|v| !columns.contains_key(v))
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      if matches!(mode, SingleEndogenousRows::BinaryPrediction) {
        return Err(RuntimeError::PredictUnknownVariable {
          variables: missing.into_iter().map(str::to_owned).collect(),
        });
      }
      return Err(mode.error(format!("unknown variable: {}", missing.join(", "))));
    }
    for variable in names {
      if !is_numeric_data_type(columns[variable.as_str()]) {
        return Err(mode.error(format!("numeric variable required: {variable}")));
      }
    }
    let projection = required
      .map(quote_identifier)
      .collect::<Vec<_>>()
      .join(", ");
    let mut values = Vec::with_capacity(names.len());
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?
      .visit_rows(
        &format!("SELECT {projection} FROM {ACTIVE_TABLE}"),
        |row| {
          values.clear();
          for i in 0..names.len() {
            let cell = row
              .cell(i)
              .map_err(|_| mode.error("could not read numeric input"))?;
            let Some(v) = cell_to_f64(cell).filter(|x| x.is_finite()) else {
              return visit(None, None);
            };
            if matches!(mode, SingleEndogenousRows::Binary) && i + 1 == names.len() {
              if !crate::binary::exact_binary_outcome(cell) {
                return Err(mode.error("outcome must be exactly 0 or 1 on the estimation sample"));
              }
              values.push(if v == 0. { 0. } else { 1. });
            } else {
              values.push(v);
            }
          }
          let group = if cluster.is_some() {
            let key = row
              .cell(names.len())
              .map_err(|_| mode.error("could not read cluster key"))?;
            Some(
              cluster_key(key)
                .map_err(|reason| mode.error(reason))?
                .ok_or_else(|| mode.error("complete cluster values required on retained rows"))?,
            )
          } else {
            None
          };
          visit(Some(&values), group)
        },
        |reason| mode.error(reason),
      )
  }

  pub(crate) fn single_endogenous_problem(
    &self,
    command: &CfRegressCommand,
    mode: SingleEndogenousRows,
  ) -> Result<InstrumentalVariablesProblem, RuntimeError> {
    let mut problem = InstrumentalVariablesProblem {
      outcome: command.outcome.clone(),
      exogenous_names: command.exogenous.clone(),
      endogenous_names: vec![command.endogenous.clone()],
      instrument_names: command.instruments.clone(),
      include_intercept: command.include_intercept,
      response: vec![],
      exogenous: vec![],
      endogenous: vec![],
      instruments: vec![],
      sample: None,
    };
    let names = command
      .exogenous
      .iter()
      .chain([&command.endogenous])
      .chain(&command.instruments)
      .chain([&command.outcome])
      .collect::<Vec<_>>();
    let x = command.exogenous.len();
    let y = names.len() - 1;
    let mut total = 0;
    let mut retained = Vec::new();
    let mut groups = Vec::new();
    self.visit_single_endogenous_rows(
      mode,
      &names,
      command.cluster_variable.as_deref(),
      |row, group| {
        if let Some(row) = row {
          retained.push(total);
          problem.exogenous.push(row[..x].to_vec());
          problem.endogenous.push(vec![row[x]]);
          problem.instruments.push(row[x + 1..y].to_vec());
          problem.response.push(row[y]);
          groups.extend(group);
        }
        total += 1;
        Ok(())
      },
    )?;
    let dropped = total - retained.len();
    problem.sample = Some(
      EstimationSample::new(
        retained,
        total,
        dropped,
        None,
        command.cluster_variable.is_some().then_some(groups),
      )
      .map_err(|reason| mode.error(reason))?,
    );
    Ok(problem)
  }

  pub(crate) fn execute_cfregress(
    &mut self,
    command: &CfRegressCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let mode = match (command.robust, command.cluster_variable.as_deref()) {
      (true, Some(_)) => return Err(failed("cannot combine robust and cluster")),
      (false, Some(name)) => ControlFunctionCovariance::Cluster(name),
      (true, None) => ControlFunctionCovariance::Robust,
      (false, None) => ControlFunctionCovariance::Homoskedastic,
    };
    let problem = self.single_endogenous_problem(command, SingleEndogenousRows::Linear)?;
    let result = Box::new(tabdat_stats::fit_control_function(&problem, mode).map_err(failed)?);
    self.estimation = Some(EstimationState::ControlFunctionFit(result.clone()));
    Ok(ExecutionResult::ControlFunction(result))
  }

  pub(crate) fn execute_cf_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::ControlFunctionFit(fit)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    if !matches!(command.kind, PredictKind::Xb | PredictKind::Residuals)
      || command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(failed(
        "predict supports only xb or residuals without auxiliary options",
      ));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    if let Some(existing) = dataset
      .columns
      .iter()
      .find(|c| c.name.eq_ignore_ascii_case(&command.target_variable))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: existing.name.clone(),
      });
    }
    let residuals = command.kind == PredictKind::Residuals;
    let names = fit
      .exogenous
      .iter()
      .chain([&fit.endogenous])
      .chain(&fit.instruments)
      .chain(residuals.then_some(&fit.outcome))
      .collect::<Vec<_>>();
    let x = fit.exogenous.len();
    let width = x + 1 + fit.instruments.len();
    let mut values = Vec::new();
    self.visit_single_endogenous_rows(SingleEndogenousRows::Linear, &names, None, |row, _| {
      let Some(row) = row else {
        values.push(None);
        return Ok(());
      };
      let xb = fit
        .predict(&row[..x], row[x], &row[x + 1..width])
        .map_err(failed)?;
      let value = if residuals { row[width] - xb } else { xb };
      if !value.is_finite() {
        return Err(failed("prediction overflowed"));
      }
      values.push(Some(value));
      Ok(())
    })?;
    let added = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(dataset, &command.target_variable, &values)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(added)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}

pub(crate) fn first_stage(fit: &ControlFunctionResult) -> ExecutionResult {
  use CellValue::{Float, Null, SignedInteger, Text};
  let mut rows = Vec::new();
  for b in &fit.first_stage_coefficients {
    for (metric, value) in [
      ("coefficient", Some(b.value)),
      ("std_error", Some(b.standard_error)),
      ("statistic", b.statistic),
      ("p_value", b.p_value),
    ] {
      rows.push(vec![
        Text(b.name.clone()),
        Text(metric.into()),
        value.map_or(Null, Float),
      ]);
    }
  }
  for (metric, value) in [
    (
      "observation_count",
      SignedInteger(fit.observation_count as i128),
    ),
    ("r_squared", fit.first_stage_r_squared.map_or(Null, Float)),
  ] {
    rows.push(vec![Text("first_stage".into()), Text(metric.into()), value]);
  }
  ExecutionResult::Table(TableResult {
    headers: vec!["Variable".into(), "Metric".into(), "Value".into()],
    rows,
  })
}

pub(crate) fn endogenous(fit: &ControlFunctionResult) -> Result<ExecutionResult, RuntimeError> {
  use CellValue::{Float, Text};
  let unavailable =
    || RuntimeError::EstatEndogenousFailed("control residual inference unavailable".into());
  let b = fit.coefficients.last().ok_or_else(unavailable)?;
  let rows = [
    ("test", Text(b.name.clone())),
    ("estimate", Float(b.value)),
    ("std_error", Float(b.standard_error)),
    ("statistic", Float(b.statistic.ok_or_else(unavailable)?)),
    ("p_value", Float(b.p_value.ok_or_else(unavailable)?)),
    ("ci_level", Float(95.0)),
    (
      "ci_lower",
      Float(b.confidence_lower.ok_or_else(unavailable)?),
    ),
    (
      "ci_upper",
      Float(b.confidence_upper.ok_or_else(unavailable)?),
    ),
    ("distribution", Text("normal".into())),
    ("df", Text("not_available".into())),
  ]
  .into_iter()
  .map(|(metric, value)| {
    vec![
      Text("control_function_residual".into()),
      Text(metric.into()),
      value,
    ]
  })
  .collect();
  Ok(ExecutionResult::Table(TableResult {
    headers: vec!["Test".into(), "Metric".into(), "Value".into()],
    rows,
  }))
}
