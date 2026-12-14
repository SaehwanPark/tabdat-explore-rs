use crate::*;

fn sk_error(message: impl ToString) -> RuntimeError {
  RuntimeError::SkTestFailed {
    message: message.to_string(),
  }
}

impl Session {
  pub(crate) fn execute_sktest(
    &self,
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    adjust: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    let missing = || RuntimeError::NoActiveDataset { command: "sktest" };
    let dataset = self.active_dataset.as_ref().ok_or_else(missing)?;
    let backend = self.backend.as_ref().ok_or_else(missing)?;
    if !(1..=64).contains(&variables.len()) {
      return Err(sk_error("requires 1 to 64 variables"));
    }
    let (select, predicate) =
      correlate::numeric_projection(dataset, &variables, condition, sk_error)?;
    let mut query = format!("SELECT {select} FROM {ACTIVE_TABLE}");
    if let Some(sql) = predicate {
      query.push_str(&format!(" WHERE ({sql})"));
    }
    let mut eligible_rows = 0u64;
    let mut columns = vec![Vec::new(); variables.len()];
    let mut origins = vec![None; variables.len()];
    backend.visit_rows(
      &query,
      |row| {
        eligible_rows += 1;
        // These are marginal tests. Missing observations in one variable
        // must not change the distribution tested in a different column.
        for (j, xs) in columns.iter_mut().enumerate() {
          let cell = row
            .cell(j)
            .map_err(|_| sk_error("could not read numeric projection"))?;
          if matches!(cell, CellValue::Null) || matches!(cell,CellValue::Float(x) if !x.is_finite())
          {
            continue;
          }
          if xs.len() >= 100_000 {
            return Err(sk_error(format!(
              "{} exceeds 100000 finite values",
              variables[j]
            )));
          }
          let origin = origins[j].get_or_insert_with(|| cell.clone());
          xs.push(correlate::offset(cell, origin).map_err(sk_error)?);
        }
        Ok(())
      },
      sk_error,
    )?;
    let mut rows = Vec::with_capacity(variables.len());
    for (variable, xs) in variables.into_iter().zip(columns) {
      let test = tabdat_stats::sktest::sktest(&xs, adjust)
        .map_err(|e| sk_error(format!("{variable}: {e}")))?;
      rows.push(SkTestRow {
        variable,
        excluded_incomplete: eligible_rows - xs.len() as u64,
        test,
      });
    }
    Ok(ExecutionResult::SkTest(SkTestResult {
      total_rows: dataset.row_count,
      eligible_rows,
      adjusted: adjust,
      degrees_of_freedom: 2,
      rows,
    }))
  }

  pub(crate) fn execute_hettest(
    &self,
    rhs: bool,
    method: HetMethod,
  ) -> Result<ExecutionResult, RuntimeError> {
    let unsupported = || RuntimeError::HetTestFailed {
      message: "requires a retained unweighted, nonrobust OLS fit with an intercept".into(),
    };
    let Some(EstimationState::Linear(model)) = &self.estimation else {
      return Err(unsupported());
    };
    let fit = &model.result;
    let sample = fit.sample.as_ref().ok_or_else(unsupported)?;
    if model.estimator.as_deref() != Some("ols")
      || !model.include_intercept
      || model.weight_variable.is_some()
      || sample.weights.is_some()
      || sample.cluster_groups.is_some()
      || fit.covariance.covariance_type != CovarianceType::NonRobust
      || sample.retained_indices.len() != fit.residuals.len()
      || model.predictors.is_empty()
      || fit.parameter_names.get(1..) != Some(model.predictors.as_slice())
      || model.predictor_design.len() != fit.residuals.len()
      || model
        .predictor_design
        .iter()
        .any(|row| row.len() != model.predictors.len())
    {
      return Err(unsupported());
    }
    let design = rhs.then_some(model.predictor_design.as_slice());
    let test = tabdat_stats::hettest::hettest(&fit.residuals, &fit.fitted_values, design, method)
      .map_err(|e| RuntimeError::HetTestFailed {
      message: e.to_string(),
    })?;
    let directions = if rhs {
      model.predictors.clone()
    } else {
      vec!["fitted".into()]
    };
    Ok(ExecutionResult::HetTest(HetTestResult {
      outcome: model.outcome.clone(),
      sample: sample.clone(),
      rhs,
      directions,
      test,
    }))
  }
}
