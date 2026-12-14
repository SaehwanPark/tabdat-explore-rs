use crate::*;
use tabdat_stats::{
  CovarianceType, DidResult, TREATMENT_PANEL_MAX_CONTROLS, TREATMENT_PANEL_MAX_ROWS,
  TreatmentObservation, TreatmentPanel,
};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::TreatmentFailed {
    command: "did",
    message: reason.to_string(),
  }
}

fn period(cell: &CellValue) -> Option<i128> {
  match cell {
    CellValue::SignedInteger(i) => Some(*i),
    CellValue::UnsignedInteger(i) => i128::try_from(*i).ok(),
    CellValue::Float(x)
      if x.is_finite() && x.fract() == 0. && x.abs() <= 9_007_199_254_740_991. =>
    {
      Some(*x as i128)
    }
    CellValue::Decimal { value, scale, .. } => {
      let divisor = 10_i128.checked_pow(u32::from(*scale))?;
      (value % divisor == 0).then_some(value / divisor)
    }
    _ => None,
  }
}

impl Session {
  /// Read all source rows before selecting complete comparisons. Unit keys
  /// and binary flags retain exact native identity until domain checks pass.
  pub(crate) fn treatment_panel(
    &self,
    command: &'static str,
    outcome: &str,
    controls: &[String],
    treatment: &str,
    post: &str,
  ) -> Result<TreatmentPanel, RuntimeError> {
    let error = |message: String| RuntimeError::TreatmentFailed { command, message };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?;
    if dataset.row_count > TREATMENT_PANEL_MAX_ROWS as u64
      || controls.len() > TREATMENT_PANEL_MAX_CONTROLS
    {
      return Err(error("requires at most 100000 rows and 32 controls".into()));
    }
    let panel = self
      .active_panel()
      .ok_or_else(|| error("run panel id time first".into()))?;
    let id = panel.id_variable();
    let time = panel.time_variable();
    let columns = dataset
      .columns
      .iter()
      .map(|column| (column.name.as_str(), column.data_type.as_str()))
      .collect::<HashMap<_, _>>();
    let mut names = Vec::new();
    for (j, name) in [id, time, outcome, treatment, post]
      .into_iter()
      .chain(controls.iter().map(String::as_str))
      .enumerate()
    {
      let kind = *columns
        .get(name)
        .ok_or_else(|| error(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(kind) && !(j == 0 && matches!(kind, "BOOLEAN" | "VARCHAR")) {
        return Err(error(format!(
          "expected numeric variables and numeric, text or boolean unit id: {name}"
        )));
      }
      names.push(quote_identifier(name));
    }
    let mut rows = Vec::with_capacity(dataset.row_count as usize);
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::BackendInitialization)?
      .visit_rows(
        &format!("SELECT {} FROM {ACTIVE_TABLE}", names.join(", ")),
        |row| {
          let get = |i| {
            row
              .cell(i)
              .map_err(|_| error("could not read treatment panel row".into()))
          };
          let number = |cell: &CellValue| cell_to_f64(cell).filter(|v| v.is_finite());
          let binary = |i, name: &str| -> Result<Option<bool>, RuntimeError> {
            let cell = get(i)?;
            let Some(value) = number(cell) else {
              return Ok(None);
            };
            if !crate::binary::exact_binary_outcome(cell) {
              return Err(error(format!("{name} must be exactly zero or one")));
            }
            Ok(Some(value != 0.))
          };
          let unit = cluster_key(get(0)?)
            .map_err(|m| error(m.into()))?
            .ok_or_else(|| error("unit identifiers must be complete".into()))?;
          let period =
            period(get(1)?).ok_or_else(|| error("panel time must be an exact integer".into()))?;
          rows.push(TreatmentObservation {
            unit,
            period,
            outcome: number(get(2)?),
            treated: binary(3, treatment)?,
            post: binary(4, post)?,
            controls: (5..names.len())
              .map(|i| get(i).map(number))
              .collect::<Result<Vec<_>, _>>()?,
          });
          Ok(())
        },
        error,
      )?;
    Ok(TreatmentPanel {
      id_variable: id.into(),
      time_variable: time.into(),
      outcome: outcome.into(),
      treatment_variable: treatment.into(),
      post_variable: post.into(),
      controls: controls.to_vec(),
      rows,
    })
  }

  pub(crate) fn execute_did(&mut self, c: &DidCommand) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let mode = match (&c.cluster_variable, c.robust) {
      (Some(_), true) => return Err(failed("cannot combine robust and cluster")),
      (Some(id), false) => CovarianceType::Cluster(id.clone()),
      (None, true) => CovarianceType::RobustHc1,
      (None, false) => CovarianceType::NonRobust,
    };
    let panel = self.treatment_panel(
      "did",
      &c.outcome,
      &c.controls,
      &c.treatment_variable,
      &c.post_variable,
    )?;
    let fit = Box::new(tabdat_stats::fit_did(&panel, mode).map_err(failed)?);
    self.estimation = Some(EstimationState::DidFit(fit.clone()));
    Ok(ExecutionResult::Did(fit))
  }

  pub(crate) fn execute_did_prediction(
    &mut self,
    c: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::DidFit(fit)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    if c.kind != PredictKind::Xb
      || c.interval
      || c.std
      || c.saving.is_some()
      || c.count_cutoff_variable.is_some()
    {
      return Err(failed("predict supports only xb without auxiliary options"));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    if let Some(col) = dataset
      .columns
      .iter()
      .find(|col| col.name.eq_ignore_ascii_case(&c.target_variable))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: col.name.clone(),
      });
    }
    if !self
      .active_panel()
      .is_some_and(|p| p.id_variable() == fit.id_variable && p.time_variable() == fit.time_variable)
    {
      return Err(failed("prediction requires the fitted panel declaration"));
    }
    let panel = self.treatment_panel(
      "did",
      &fit.outcome,
      &fit.controls,
      &fit.treatment_variable,
      &fit.post_variable,
    )?;
    let mut values = Vec::with_capacity(panel.rows.len());
    for row in panel.rows {
      let x = row.controls.into_iter().collect::<Option<Vec<_>>>();
      let value = match (x, row.treated, row.post) {
        (Some(x), Some(d), Some(post)) => Some(fit.index(&x, d, post).map_err(failed)?),
        _ => None,
      };
      values.push(value);
    }
    let added = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(dataset, &c.target_variable, &values)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(added)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}

pub(crate) fn diagnostics(fit: &DidResult) -> ExecutionResult {
  use CellValue::{Float, Null, Text};
  let b = fit
    .coefficients
    .last()
    .expect("did includes a treatment contrast");
  let mut rows = Vec::new();
  let mut metric = |name: &str, value: Option<f64>| {
    rows.push(vec![
      Text("did_interaction".into()),
      Text(name.into()),
      value.map_or(Null, Float),
    ])
  };
  metric("coefficient", Some(b.value));
  metric("std_error", Some(b.standard_error));
  metric("statistic", b.statistic);
  metric("p_value", b.p_value);
  metric("observation_count", Some(fit.observation_count as f64));
  for suffix in ["count", "mean"] {
    for cell in fit.cells.iter().rev() {
      let group = if cell.treated { "treated" } else { "untreated" };
      let date = if cell.post { "post" } else { "pre" };
      metric(
        &format!("{group}_{date}_{suffix}"),
        Some(if suffix == "count" {
          cell.count as f64
        } else {
          cell.mean
        }),
      );
    }
  }
  metric("treated_change", Some(fit.treated_change));
  metric("untreated_change", Some(fit.untreated_change));
  metric("raw_diff_in_diff", Some(fit.raw_diff_in_diff));
  ExecutionResult::Table(TableResult {
    headers: vec!["Test".into(), "Metric".into(), "Value".into()],
    rows,
  })
}
