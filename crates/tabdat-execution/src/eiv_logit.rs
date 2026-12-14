use crate::*;
use tabdat_stats::{eiv_logit_prediction, fit_eiv_logit};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::EivLogitFailed(message.to_string())
}

impl Session {
  pub(crate) fn execute_eiv_logit(
    &mut self,
    c: &EivLogitCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let problem = self.numeric_linear_sample(
      "eivlogit",
      &c.outcome,
      std::slice::from_ref(&c.proxy),
      true,
      true,
      failed,
    )?;
    let ratio = c
      .ratio
      .parse::<f64>()
      .map_err(|_| failed("invalid ratio"))?;
    let fit = fit_eiv_logit(&problem, ratio, c.robust).map_err(failed)?;
    self.estimation = Some(EstimationState::EivLogitFit(Box::new(fit.clone())));
    Ok(ExecutionResult::EivLogit(Box::new(fit)))
  }

  pub(crate) fn execute_eiv_prediction(
    &mut self,
    c: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::EivLogitFit(fit)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    if !matches!(c.kind, PredictKind::Pr | PredictKind::PrStandardError)
      || (c.interval && c.kind != PredictKind::Pr)
      || c.std
      || c.saving.is_some()
      || c.count_cutoff_variable.is_some()
    {
      return Err(failed(
        "use predict name, pr, pr se or pr interval [level(95)]",
      ));
    }
    let level = if c.interval {
      let value = c
        .level
        .parse::<f64>()
        .map_err(|_| failed("invalid level"))?;
      if !(value > 0. && value < 100.) {
        return Err(failed("level must be between 0 and 100"));
      }
      Some(value)
    } else {
      None
    };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    if dataset.row_count > 100_000 {
      return Err(failed("at most 100000 prediction rows supported"));
    }
    let mut targets = vec![c.target_variable.clone()];
    if c.interval {
      targets.extend(["_lower", "_upper"].map(|suffix| format!("{}{suffix}", c.target_variable)));
    }
    for target in targets {
      if let Some(col) = dataset
        .columns
        .iter()
        .find(|col| col.name.eq_ignore_ascii_case(&target))
      {
        return Err(RuntimeError::PredictTargetExists {
          variable: col.name.clone(),
        });
      }
    }
    let Some(col) = dataset.columns.iter().find(|col| col.name == fit.proxy) else {
      return Err(RuntimeError::PredictUnknownVariable {
        variables: vec![fit.proxy.clone()],
      });
    };
    if !is_numeric_data_type(&col.data_type) {
      return Err(failed("current proxy must be numeric"));
    }
    let mut values = Vec::with_capacity(dataset.row_count as usize);
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &format!(
          "SELECT {} FROM {ACTIVE_TABLE}",
          quote_identifier(&fit.proxy)
        ),
        |row| {
          let cell = row
            .cell(0)
            .map_err(|_| failed("could not read current proxy"))?;
          let value = if let Some(w) = cell_to_f64(cell).filter(|v| v.is_finite()) {
            let p = eiv_logit_prediction(fit, w, level).map_err(failed)?;
            let point = if c.kind == PredictKind::Pr {
              p.estimate
            } else {
              p.standard_error
            };
            (Some(point), p.lower, p.upper)
          } else {
            (None, None, None)
          };
          values.push(value);
          Ok(())
        },
        failed,
      )?;
    self.publish_probability_prediction(c, dataset, values)
  }
}
