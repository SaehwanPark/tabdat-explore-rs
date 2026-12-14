use crate::*;
use tabdat_stats::condition::{MAX_COLUMNS, MAX_ROWS, design_condition};

fn error(message: impl ToString) -> RuntimeError {
  RuntimeError::ConditionFailed {
    message: message.to_string(),
  }
}

impl Session {
  pub(crate) fn execute_condition(
    &self,
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    include_intercept: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    let missing = || RuntimeError::NoActiveDataset {
      command: "condition",
    };
    let dataset = self.active_dataset.as_ref().ok_or_else(missing)?;
    let backend = self.backend.as_ref().ok_or_else(missing)?;
    let offset = usize::from(include_intercept);
    let width = variables.len() + offset;
    if variables.is_empty() || !(2..=MAX_COLUMNS).contains(&width) {
      return Err(error("expected 2 to 64 columns including any intercept"));
    }
    if include_intercept && variables.iter().any(|name| name == "intercept") {
      return Err(error("intercept is reserved for the constant column"));
    }
    let (select, predicate) = correlate::numeric_projection(dataset, &variables, condition, error)?;
    // A WHERE clause here would lose positions for the excluded rows.
    let filter = predicate.map_or_else(String::new, |sql| format!(", ({sql})"));
    let query = format!("SELECT {select}{filter} FROM {ACTIVE_TABLE}");
    let mut columns = vec![Vec::new(); width];
    let mut values = vec![1.; width];
    let mut retained_indices = Vec::new();
    let mut total = 0;
    let mut eligible = 0;
    backend.visit_rows(
      &query,
      |row| {
        let index = total;
        total += 1;
        let read = |j| {
          row
            .cell(j)
            .map_err(|_| error("could not read numeric projection"))
        };
        if !filter.is_empty() {
          match read(variables.len())? {
            CellValue::Boolean(true) => {}
            CellValue::Boolean(false) | CellValue::Null => return Ok(()),
            _ => return Err(error("if did not produce boolean or NULL")),
          }
        }
        eligible += 1;
        for (j, value) in values[offset..].iter_mut().enumerate() {
          let Some(x) = cell_to_f64(read(j)?).filter(|x| x.is_finite()) else {
            return Ok(());
          };
          *value = x;
        }
        if retained_indices.len() >= MAX_ROWS {
          return Err(error("expected at most 100000 complete rows"));
        }
        retained_indices.push(index);
        for (xs, &x) in columns.iter_mut().zip(&values) {
          xs.push(x);
        }
        Ok(())
      },
      error,
    )?;
    let mut parameter_names = variables;
    if include_intercept {
      parameter_names.insert(0, "intercept".into());
    }
    let diagnostics = design_condition(columns, None).map_err(error)?;
    Ok(ExecutionResult::Condition(ConditionResult {
      source: ConditionSource::Current,
      estimator: None,
      weight_variable: None,
      parameter_names,
      include_intercept,
      total_observations: total,
      eligible_rows: Some(eligible),
      retained_indices,
      diagnostics,
    }))
  }

  pub(crate) fn execute_retained_condition(&self) -> Result<ExecutionResult, RuntimeError> {
    let model = self
      .linear_state()
      .ok_or_else(|| error("requires a retained linear or 2SLS fit"))?;
    let sample = model
      .result
      .sample
      .as_ref()
      .ok_or_else(|| error("requires the retained estimation sample"))?;
    let n = sample.retained_indices.len();
    let width = model.result.parameter_names.len();
    let offset = usize::from(model.include_intercept);
    if !(2..=MAX_COLUMNS).contains(&width) || n > MAX_ROWS {
      return Err(error(
        "requires 2 to 64 design columns and at most 100000 retained rows",
      ));
    }
    if model.predictor_design.len() != n
      || model.predictors.len() + offset != width
      || model.result.parameter_names[offset..] != model.predictors
      || model
        .predictor_design
        .iter()
        .any(|xs| xs.len() + offset != width)
      || model.weight_variable.is_some() != sample.weights.is_some()
      || model.estimator.is_none()
    {
      return Err(error(
        "requires a complete aligned retained design and estimator provenance",
      ));
    }
    let mut columns = vec![vec![1.; n]; width];
    for (i, xs) in model.predictor_design.iter().enumerate() {
      for (target, x) in columns[offset..].iter_mut().zip(xs) {
        target[i] = *x;
      }
    }
    let diagnostics = design_condition(columns, sample.weights.as_deref()).map_err(error)?;
    Ok(ExecutionResult::Condition(ConditionResult {
      source: ConditionSource::Retained,
      estimator: model.estimator.clone(),
      weight_variable: model.weight_variable.clone(),
      parameter_names: model.result.parameter_names.clone(),
      include_intercept: model.include_intercept,
      total_observations: sample.total_observations,
      eligible_rows: None,
      retained_indices: sample.retained_indices.clone(),
      diagnostics,
    }))
  }
}
