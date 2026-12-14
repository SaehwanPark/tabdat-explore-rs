use crate::*;
use tabdat_stats::{EstimationProblem, EstimationSample, fit_bayesian_ridge};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::BayesLinearFailed {
    message: message.to_string(),
  }
}

impl Session {
  /// Read literal numeric columns in source order. No factor expansion,
  /// implicit weights or predictor deletion is appropriate for a prior
  /// defined in the supplied units.
  pub(crate) fn numeric_linear_sample(
    &self,
    command: &'static str,
    outcome: &str,
    predictors: &[String],
    include_intercept: bool,
    binary: bool,
    fail: impl Fn(String) -> RuntimeError,
  ) -> Result<EstimationProblem, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?;
    if dataset.row_count > 100_000 || predictors.is_empty() || predictors.len() > 64 {
      return Err(fail(
        "requires at most 100000 rows and 1..64 predictors".into(),
      ));
    }
    let mut projection = Vec::new();
    for name in std::iter::once(outcome).chain(predictors.iter().map(String::as_str)) {
      let Some(column) = dataset.columns.iter().find(|c| c.name == name) else {
        return Err(fail(format!("unknown variable: {name}")));
      };
      if !is_numeric_data_type(&column.data_type) {
        return Err(fail(format!("numeric variable required: {name}")));
      }
      projection.push(quote_identifier(name));
    }
    let mut y = Vec::new();
    let mut x = Vec::new();
    let mut total = 0;
    let mut retained = Vec::new();
    let mut cells = Vec::with_capacity(projection.len());
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::BackendInitialization)?
      .visit_rows(
        &format!("SELECT {} FROM {ACTIVE_TABLE}", projection.join(", ")),
        |row| {
          let i = total;
          total += 1;
          cells.clear();
          let mut exact = true;
          for j in 0..projection.len() {
            let value = row
              .cell(j)
              .map_err(|_| fail("could not read numeric input".into()))?;
            if binary && j == 0 {
              exact = crate::binary::exact_binary_outcome(value);
            }
            let Some(v) = cell_to_f64(value).filter(|v| v.is_finite()) else {
              return Ok(());
            };
            cells.push(v);
          }
          if !exact {
            return Err(fail(
              "logit requires binary responses coded as 0 or 1".into(),
            ));
          }
          retained.push(i);
          y.push(cells[0]);
          x.push(cells[1..].to_vec());
          Ok(())
        },
        &fail,
      )?;
    let sample = EstimationSample::new(retained, total, total - y.len(), None, None)
      .map_err(|e| fail(e.to_string()))?;
    let problem = EstimationProblem::new(outcome, predictors.to_vec(), y, x)
      .map_err(|e| fail(e.to_string()))?;
    Ok(
      problem
        .with_intercept(include_intercept)
        .with_sample(sample),
    )
  }

  pub(crate) fn execute_bayesian_linear(
    &mut self,
    c: &BayesCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let problem = self.numeric_linear_sample(
      "bayes",
      &c.outcome,
      &c.predictors,
      c.include_intercept,
      false,
      failed,
    )?;
    let max = usize::try_from(c.n_iter).map_err(|_| failed("invalid iteration limit"))?;
    let tol = c
      .tol
      .parse::<f64>()
      .map_err(|_| failed("invalid tolerance"))?;
    let fit = fit_bayesian_ridge(&problem, max, tol).map_err(failed)?;
    self.estimation = Some(EstimationState::BayesLinearFit(Box::new(fit.clone())));
    Ok(ExecutionResult::BayesLinear(Box::new(fit)))
  }

  pub(crate) fn execute_shrinkage_prediction(
    &mut self,
    c: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let (model, outcome, names, coefficients, constant) = match self.estimation.as_ref() {
      Some(EstimationState::BayesLinearFit(fit)) => (
        "bayes linear",
        &fit.outcome,
        fit.predictors.as_slice(),
        &fit.coefficients,
        fit.include_intercept,
      ),
      Some(EstimationState::RegularizedCvFit(result)) => (
        result.estimator.name(),
        &result.fit.outcome,
        result.fit.prediction_names(),
        &result.fit.coefficients,
        result.fit.include_intercept,
      ),
      Some(EstimationState::RegularizedFit(fit)) => (
        fit.estimator.name(),
        &fit.outcome,
        fit.prediction_names(),
        &fit.coefficients,
        fit.include_intercept,
      ),
      _ => return Err(RuntimeError::PredictRequiresPriorRegression),
    };
    let failure = |message: String| {
      if model == "bayes linear" {
        failed(message)
      } else {
        RuntimeError::RegularizedFailed {
          command: model,
          message,
        }
      }
    };
    if !matches!(c.kind, PredictKind::Xb | PredictKind::Residuals)
      || c.std
      || c.interval
      || c.saving.is_some()
      || c.count_cutoff_variable.is_some()
    {
      return Err(failure(format!(
        "predict only supports xb and residuals after {model}"
      )));
    }
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    if let Some(existing) = data
      .columns
      .iter()
      .find(|col| col.name.eq_ignore_ascii_case(&c.target_variable))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: existing.name.clone(),
      });
    }
    let residuals = c.kind == PredictKind::Residuals;
    for name in names.iter().chain(residuals.then_some(outcome)) {
      let Some(col) = data.columns.iter().find(|v| v.name == *name) else {
        return Err(RuntimeError::PredictUnknownVariable {
          variables: vec![name.clone()],
        });
      };
      if !is_numeric_data_type(&col.data_type) {
        return Err(failure(format!("numeric variable required: {name}")));
      }
    }
    let slopes = coefficients
      .iter()
      .skip(usize::from(constant))
      .map(|b| b.value)
      .collect::<Vec<_>>();
    let prediction = LinearPrediction {
      target_variable: &c.target_variable,
      predictor_names: names,
      predictor_coefficients: &slopes,
      exposure_variable: None,
      intercept: constant.then(|| coefficients[0].value),
      outcome_variable: outcome,
      residuals,
    };
    let added = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_finite_linear_prediction_column(data, &prediction)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(added)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}
