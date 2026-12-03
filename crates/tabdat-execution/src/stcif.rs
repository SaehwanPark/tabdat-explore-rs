use crate::*;

impl Session {
  pub(crate) fn execute_stcif(
    &self,
    time_variable: &str,
    cause_variable: &str,
  ) -> Result<ExecutionResult, RuntimeError> {
    let missing_data = || RuntimeError::NoActiveDataset { command: "stcif" };
    let dataset = self.active_dataset.as_ref().ok_or_else(missing_data)?;
    for name in [time_variable, cause_variable] {
      let column = dataset
        .columns
        .iter()
        .find(|column| column.name == name)
        .ok_or_else(|| RuntimeError::StcifFailed(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(RuntimeError::StcifFailed(format!(
          "numeric variable required: {name}"
        )));
      }
    }
    let query = format!(
      "SELECT {}, {} FROM {ACTIVE_TABLE}",
      quote_identifier(time_variable),
      quote_identifier(cause_variable)
    );
    let mut candidate_rows = 0;
    let mut observations = Vec::new();
    self.backend.as_ref().ok_or_else(missing_data)?.visit_rows(
      &query,
      |row| {
        candidate_rows += 1;
        let time = row
          .cell(0)
          .map_err(|_| RuntimeError::StcifFailed("could not read time".into()))?;
        let cause = row
          .cell(1)
          .map_err(|_| RuntimeError::StcifFailed("could not read cause".into()))?;
        if matches!(time, CellValue::Null) || matches!(cause, CellValue::Null) {
          return Ok(());
        }
        let time = cell_to_f64(time)
          .filter(|&value| value.is_finite() && value >= 0.0)
          .ok_or_else(|| {
            RuntimeError::StcifFailed(format!(
              "expected a finite nonnegative time at source row {candidate_rows}"
            ))
          })?;
        let cause = row_conversion::exact_integer_code(cause)
          .filter(|&value| value >= 0)
          .ok_or_else(|| {
            RuntimeError::StcifFailed(format!(
              "expected an exact nonnegative integer cause at source row {candidate_rows}"
            ))
          })?;
        observations.push((time, cause));
        Ok(())
      },
      RuntimeError::StcifFailed,
    )?;
    let fit = tabdat_stats::competing_incidence(&observations)
      .map_err(|error| RuntimeError::StcifFailed(error.to_string()))?;
    Ok(ExecutionResult::CompetingIncidence(Box::new(
      CompetingIncidenceReport {
        time_variable: time_variable.to_owned(),
        cause_variable: cause_variable.to_owned(),
        candidate_rows,
        retained_rows: observations.len(),
        fit,
      },
    )))
  }
}
