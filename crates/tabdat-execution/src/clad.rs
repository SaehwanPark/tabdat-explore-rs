use super::*;
use crate::regress_design::{RegressTerm, parse_regress_terms};

fn invalid(message: String) -> RuntimeError {
  RuntimeError::CladFailed { message }
}

impl Session {
  pub(crate) fn execute_clad(
    &mut self,
    command: &CladCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "clad" })?;
    if dataset.row_count > 10_000 {
      return Err(invalid("requires at most 10000 candidate rows".into()));
    }
    let predictors = vec![command.predictor.clone()];
    if !matches!(
      parse_regress_terms(&predictors)
        .map_err(|e| invalid(e.to_string()))?
        .as_slice(),
      [RegressTerm::Continuous { .. }]
    ) {
      return Err(invalid(
        "requires one numeric predictor without factor or interaction terms".into(),
      ));
    }
    let rule = RegressCommand {
      outcome: command.outcome.clone(),
      predictors,
      include_intercept: true,
      estimator: RegressEstimator::Ols,
      weight_variable: None,
      robust: false,
      cluster_variable: None,
    };
    let problem = self
      .prepare_regression_problem(&rule, None, false)
      .map_err(|e| invalid(e.to_string()))?;
    let ll = command
      .lower_limit
      .parse::<f64>()
      .map_err(|_| invalid("requires a finite ll(number)".into()))?;
    let result = tabdat_stats::fit_clad(
      &problem,
      ll,
      command.seed,
      command.replications,
      command.drop_boundary,
    )
    .map_err(|e| invalid(e.to_string()))?;
    self.estimation = Some(EstimationState::CladFit {
      predictor: result.predictor.clone(),
      intercept: result.fitted.intercept,
      slope: result.fitted.slope,
      lower_limit: ll,
    });
    Ok(ExecutionResult::Clad(Box::new(result)))
  }

  pub(crate) fn execute_clad_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::CladFit {
      predictor,
      intercept,
      slope,
      lower_limit,
    }) = &self.estimation
    else {
      return Err(invalid(
        "predict median requires a successful clad fit".into(),
      ));
    };
    if !matches!(command.kind, PredictKind::Xb | PredictKind::CensoredMedian)
      || command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
      || command.level.parse::<f64>().ok() != Some(95.0)
    {
      return Err(invalid(
        "predict after clad supports only xb and median without auxiliary options".into(),
      ));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    if dataset.row_count > 10_000 {
      return Err(invalid(
        "prediction requires at most 10000 current rows".into(),
      ));
    }
    let target = &command.target_variable;
    if dataset.columns.iter().any(|c| c.name == *target) {
      return Err(RuntimeError::PredictTargetExists {
        variable: target.clone(),
      });
    }
    let column = dataset
      .columns
      .iter()
      .find(|c| c.name == *predictor)
      .ok_or_else(|| RuntimeError::PredictUnknownVariable {
        variables: vec![predictor.clone()],
      })?;
    if !is_numeric_data_type(&column.data_type) {
      return Err(invalid(format!("numeric predictor required: {predictor}")));
    }
    let mut values = Vec::new();
    let query = format!("SELECT {} FROM {ACTIVE_TABLE}", quote_identifier(predictor));
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          let cell = row.cell(0).map_err(|_| RuntimeError::PredictFailed)?;
          let Some(x) = cell_to_f64(cell).filter(|x| x.is_finite()) else {
            values.push(None);
            return Ok(());
          };
          let xb = slope.mul_add(x, *intercept);
          if !xb.is_finite() {
            return Err(invalid("nonfinite prediction".into()));
          }
          values.push(Some(if command.kind == PredictKind::CensoredMedian {
            xb.max(*lower_limit)
          } else {
            xb
          }));
          Ok(())
        },
        invalid,
      )?;
    let next = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(&dataset, target, &values)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}
