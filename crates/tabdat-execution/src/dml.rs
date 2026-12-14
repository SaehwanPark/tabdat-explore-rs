use crate::*;
use tabdat_stats::{DmlOptions, DmlResult, EstimationProblem, EstimationSample, fit_linear_dml};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::TreatmentFailed {
    command: "dml",
    message: reason.to_string(),
  }
}

impl Session {
  /// Complete numeric rows in source order. Validate treatment from the
  /// original cells, before an exact decimal can round to 0 or 1.
  fn dml_input(&self, c: &DmlCommand) -> Result<(EstimationProblem, Vec<f64>), RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "dml" })?;
    if data.row_count > 100_000 || c.controls.is_empty() || c.controls.len() > 128 {
      return Err(failed("requires 1 to 128 controls and at most 100000 rows"));
    }
    let columns = data
      .columns
      .iter()
      .map(|v| (v.name.as_str(), v.data_type.as_str()))
      .collect::<HashMap<_, _>>();
    let mut projection = Vec::new();
    for name in [&c.outcome, &c.treatment_variable]
      .into_iter()
      .chain(&c.controls)
    {
      let kind = columns
        .get(name.as_str())
        .ok_or_else(|| failed(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(kind) {
        return Err(failed(format!("numeric variable required: {name}")));
      }
      projection.push(quote_identifier(name));
    }
    let mut y = Vec::new();
    let mut treatment = Vec::new();
    let mut x = Vec::new();
    let mut total = 0;
    let mut used = Vec::new();
    let mut values = Vec::with_capacity(projection.len());
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::BackendInitialization)?
      .visit_rows(
        &format!("SELECT {} FROM {ACTIVE_TABLE}", projection.join(", ")),
        |row| {
          let position = total;
          total += 1;
          values.clear();
          let mut binary = false;
          for j in 0..projection.len() {
            let cell = row
              .cell(j)
              .map_err(|_| failed("could not read numeric input"))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              return Ok(());
            };
            if j == 1 {
              binary = crate::binary::exact_binary_outcome(cell);
            }
            values.push(value);
          }
          if !binary {
            return Err(failed(
              "treatment must be exactly zero or one on complete rows",
            ));
          }
          used.push(position);
          y.push(values[0]);
          treatment.push(values[1]);
          x.push(values[2..].to_vec());
          Ok(())
        },
        failed,
      )?;
    let sample = EstimationSample::new(used, total, total - y.len(), None, None).map_err(failed)?;
    let problem = EstimationProblem::new(&c.outcome, c.controls.clone(), y, x)
      .map_err(failed)?
      .with_intercept(c.include_intercept)
      .with_sample(sample);
    Ok((problem, treatment))
  }

  pub(crate) fn execute_dml(&mut self, c: &DmlCommand) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let (problem, treatment) = self.dml_input(c)?;
    let opt = DmlOptions {
      folds: usize::try_from(c.folds).map_err(|_| failed("invalid fold count"))?,
      seed: u32::try_from(c.seed.unwrap_or(0))
        .map_err(|_| failed("seed must be between 0 and 4294967295"))?,
      alpha: c.alpha.parse().map_err(|_| failed("invalid alpha"))?,
      robust: c.robust,
    };
    let fit =
      Box::new(fit_linear_dml(&problem, &c.treatment_variable, &treatment, &opt).map_err(failed)?);
    self.estimation = Some(EstimationState::DmlFit(fit.clone()));
    Ok(ExecutionResult::Dml(fit))
  }
}

pub(crate) fn diagnostics(r: &DmlResult) -> ExecutionResult {
  let mut rows = Vec::new();
  let mut metric = |label: &str, value: String| {
    rows.push(vec![CellValue::Text(label.into()), CellValue::Text(value)])
  };
  metric("Estimation Method", "PARTIAL_LINEAR_DML".into());
  metric("Cross-Fit Folds", r.folds.to_string());
  metric("Alpha", format!("{:.6}", r.alpha));
  metric("Treated Observations", r.count_treated.to_string());
  metric("Control Observations", r.count_control.to_string());
  metric("Complete Observations", r.observation_count.to_string());
  metric(
    "Nuisance Treatment Fit Min",
    format!("{:.6}", r.clipped_min),
  );
  metric(
    "Nuisance Treatment Fit Max",
    format!("{:.6}", r.clipped_max),
  );
  metric(
    "Nuisance Treatment Fit Mean",
    format!("{:.6}", r.clipped_mean),
  );
  let screen = if r.clipped_min > 1e-4 && r.clipped_max < 1. - 1e-4 {
    "Yes"
  } else {
    "Warning (Extreme nuisance treatment fit detected)"
  };
  metric("Common Support / Overlap Check Passed", screen.into());
  metric("Split Seed", r.seed.to_string());
  metric("Outcome RMSE", format!("{:.6}", r.outcome_rmse));
  metric("Treatment RMSE", format!("{:.6}", r.treatment_rmse));
  metric("Raw Treatment Fit Min", format!("{:.6}", r.raw_min));
  metric("Raw Treatment Fit Max", format!("{:.6}", r.raw_max));
  metric("Raw Treatment Fit Mean", format!("{:.6}", r.raw_mean));
  metric("Treatment Fits Outside [0,1]", r.outside.to_string());
  metric(
    "Single-Group Training Folds",
    r.one_arm_training_folds.to_string(),
  );
  ExecutionResult::Table(TableResult {
    headers: vec!["Diagnostic Metric".into(), "Value".into()],
    rows,
  })
}
