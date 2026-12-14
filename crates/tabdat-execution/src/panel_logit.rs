use crate::*;
use tabdat_stats::{
  EstimationProblem, EstimationSample, PANEL_LOGIT_MAX_PREDICTORS, PANEL_LOGIT_MAX_ROWS,
  fit_panel_logit,
};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::XtLogitFailed(reason.to_string())
}

impl Session {
  /// A slope index uses only the current design. Fitting and conditional
  /// predictions additionally require the current observed totals by unit.
  fn visit_panel_binary(
    &self,
    predictors: &[String],
    conditioning: Option<(&str, &str)>,
    mut visit: impl FnMut(usize, &[f64], Option<(f64, String)>) -> Result<(), RuntimeError>,
  ) -> Result<usize, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "xtlogit" })?;
    if dataset.row_count > PANEL_LOGIT_MAX_ROWS as u64
      || predictors.is_empty()
      || predictors.len() > PANEL_LOGIT_MAX_PREDICTORS
    {
      return Err(failed("requires 1 to 32 predictors and at most 40000 rows"));
    }
    let columns = dataset
      .columns
      .iter()
      .map(|c| (c.name.as_str(), c.data_type.as_str()))
      .collect::<HashMap<_, _>>();
    let mut selection = Vec::new();
    for name in predictors
      .iter()
      .map(String::as_str)
      .chain(conditioning.map(|(y, _)| y))
    {
      let kind = columns
        .get(name)
        .ok_or_else(|| failed(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(kind) {
        return Err(failed(format!("numeric variable required: {name}")));
      }
      selection.push(quote_identifier(name));
    }
    if let Some((_, id)) = conditioning {
      let kind = *columns
        .get(id)
        .ok_or_else(|| failed("unknown unit identifier"))?;
      if !is_numeric_data_type(kind) && !matches!(kind, "VARCHAR" | "BOOLEAN") {
        return Err(failed("numeric, text or boolean unit identifier required"));
      }
      selection.push(quote_identifier(id));
    }
    let mut total = 0;
    let mut values = Vec::with_capacity(predictors.len());
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::BackendInitialization)?
      .visit_rows(
        &format!("SELECT {} FROM {ACTIVE_TABLE}", selection.join(", ")),
        |row| {
          let index = total;
          total += 1;
          values.clear();
          for pos in 0..predictors.len() {
            let cell = row
              .cell(pos)
              .map_err(|_| failed("could not read predictor"))?;
            let Some(v) = cell_to_f64(cell).filter(|x| x.is_finite()) else {
              return Ok(());
            };
            values.push(v);
          }
          let pair = if conditioning.is_some() {
            let y = row
              .cell(predictors.len())
              .map_err(|_| failed("could not read outcome"))?;
            let Some(v) = cell_to_f64(y).filter(|x| x.is_finite()) else {
              return Ok(());
            };
            if !crate::binary::exact_binary_outcome(y) {
              return Err(failed(
                "outcome must be exactly zero or one on complete rows",
              ));
            }
            let id = row
              .cell(predictors.len() + 1)
              .map_err(|_| failed("could not read unit identifier"))?;
            let key = cluster_key(id)
              .map_err(failed)?
              .ok_or_else(|| failed("finite unit identifiers required"))?;
            Some((f64::from(v != 0.), key))
          } else {
            None
          };
          visit(index, &values, pair)
        },
        failed,
      )?;
    Ok(total)
  }

  fn conditional_binary_problem(
    &self,
    outcome: &str,
    predictors: &[String],
    id: &str,
  ) -> Result<Option<EstimationProblem>, RuntimeError> {
    let mut design = Vec::new();
    let mut response = Vec::new();
    let mut retained = Vec::new();
    let mut keys = Vec::new();
    let total = self.visit_panel_binary(predictors, Some((outcome, id)), |index, row, pair| {
      let (y, key) = pair.expect("the conditioned query selects the outcome and unit");
      retained.push(index);
      keys.push(key);
      response.push(y);
      design.push(row.to_vec());
      Ok(())
    })?;
    if retained.is_empty() {
      return Ok(None);
    }
    let dropped = total - retained.len();
    let sample =
      EstimationSample::new(retained, total, dropped, None, Some(keys)).map_err(failed)?;
    Ok(Some(
      EstimationProblem::new(outcome, predictors.to_vec(), response, design)
        .map_err(failed)?
        .with_intercept(false)
        .with_sample(sample),
    ))
  }

  pub(crate) fn execute_xtlogit(
    &mut self,
    command: &XtLogitCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "xtlogit" })?;
    let keys = self
      .active_panel()
      .ok_or_else(|| failed("run panel id time first"))?;
    let problem = self
      .conditional_binary_problem(&command.outcome, &command.predictors, keys.id_variable())?
      .ok_or_else(|| failed("no complete rows"))?;
    let result = Box::new(
      fit_panel_logit(
        &problem,
        keys.id_variable(),
        keys.time_variable(),
        command.robust,
      )
      .map_err(failed)?,
    );
    self.estimation = Some(EstimationState::PanelLogitFit(result.clone()));
    Ok(ExecutionResult::PanelLogit(result))
  }

  pub(crate) fn execute_xtlogit_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::PanelLogitFit(fit)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    if !matches!(
      command.kind,
      PredictKind::Xb | PredictKind::Pr | PredictKind::Residuals
    ) || command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(failed(
        "predict supports only xb, pr or residuals without auxiliary options",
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
    if dataset.row_count > PANEL_LOGIT_MAX_ROWS as u64 {
      return Err(failed("at most 40000 rows supported"));
    }
    let mut values = vec![None; dataset.row_count as usize];
    if command.kind == PredictKind::Xb {
      self.visit_panel_binary(&fit.predictors, None, |index, row, _| {
        values[index] = Some(fit.index(row).map_err(failed)?);
        Ok(())
      })?;
    } else {
      if !self.active_panel().is_some_and(|p| {
        p.id_variable() == fit.id_variable && p.time_variable() == fit.time_variable
      }) {
        return Err(failed(
          "conditional prediction requires the fitted panel declaration",
        ));
      }
      if let Some(problem) =
        self.conditional_binary_problem(&fit.outcome, &fit.predictors, &fit.id_variable)?
      {
        let probabilities = fit.probabilities(&problem).map_err(failed)?;
        let sample = problem
          .sample
          .as_ref()
          .expect("complete rows keep source positions");
        for ((i, &y), p) in sample
          .retained_indices
          .iter()
          .zip(&problem.response)
          .zip(probabilities)
        {
          values[*i] = Some(if command.kind == PredictKind::Pr {
            p
          } else {
            y - p
          });
        }
      }
    }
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
