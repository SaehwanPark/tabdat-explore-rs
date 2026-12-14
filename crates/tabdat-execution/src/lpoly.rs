use crate::*;
use tabdat_stats::{MAX_LOCAL_ROWS, local_polynomial};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::LpolyFailed(message.to_string())
}

impl Session {
  pub(crate) fn execute_lpoly(
    &mut self,
    c: &LpolyCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "lpoly" })?
      .clone();
    let h = c.checked_bandwidth().map_err(failed)?;
    if data.row_count > MAX_LOCAL_ROWS as u64 {
      return Err(failed(format!(
        "at most {MAX_LOCAL_ROWS} current rows are supported"
      )));
    }
    let at = c.at.as_ref().unwrap_or(&c.predictor);
    for name in [&c.outcome, &c.predictor, at] {
      let col = data
        .columns
        .iter()
        .find(|col| &col.name == name)
        .ok_or_else(|| failed(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&col.data_type) {
        return Err(failed(format!("numeric variable required: {name}")));
      }
    }
    let names = c.targets();
    if let Some(name) = names.iter().find(|name| {
      data
        .columns
        .iter()
        .any(|col| col.name.eq_ignore_ascii_case(name))
    }) {
      return Err(failed(format!("target already exists: {name}")));
    }
    let mut retained = Vec::new();
    let mut training = Vec::new();
    let mut positions = Vec::new();
    let mut grid = Vec::new();
    let mut total = 0;
    let query = format!(
      "SELECT {},{},{} FROM {ACTIVE_TABLE}",
      quote_identifier(&c.predictor),
      quote_identifier(&c.outcome),
      quote_identifier(at)
    );
    self
      .backend
      .as_ref()
      .ok_or_else(|| failed("data backend unavailable"))?
      .visit_rows(
        &query,
        |row| {
          if total >= MAX_LOCAL_ROWS {
            return Err(failed("too many rows"));
          }
          let value = |i| {
            let cell = row
              .cell(i)
              .map_err(|_| failed("cannot read numeric cell"))?;
            Ok::<_, RuntimeError>(cell_to_f64(cell).filter(|x| x.is_finite()))
          };
          if let (Some(x), Some(y)) = (value(0)?, value(1)?) {
            training.push((x, y));
            retained.push(total);
          }
          if let Some(t) = value(2)? {
            positions.push(total);
            grid.push(t);
          }
          total += 1;
          Ok(())
        },
        failed,
      )?;
    let fits = local_polynomial(&training, &grid, h, c.degree).map_err(failed)?;
    let sample =
      tabdat_stats::EstimationSample::new(retained, total, total - training.len(), None, None)
        .map_err(failed)?;
    // Match LpolyCommand::targets order even when only some outputs are requested.
    let mut columns = vec![vec![None; total]; names.len()];
    for (i, fit) in positions.iter().zip(&fits) {
      let fields = [
        Some(fit.mean),
        c.se.as_ref().map(|_| fit.se),
        c.slope.as_ref().map(|_| fit.slope),
        c.slope_se.as_ref().map(|_| fit.slope_se),
        c.neighbors.as_ref().map(|_| Some(fit.neighbors as f64)),
      ];
      for (column, value) in columns.iter_mut().zip(fields.into_iter().flatten()) {
        column[*i] = value;
      }
    }
    let values = columns.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let next = self
      .backend
      .as_mut()
      .ok_or_else(|| failed("data backend unavailable"))?
      .add_numeric_columns(&data, &names, &values)
      .map_err(|_| failed("could not publish local regression columns"))?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::Lpoly(Box::new(LpolyResult {
      dataset,
      command: c.clone(),
      bandwidth: h,
      sample,
      evaluation_rows: fits.len(),
      fitted_rows: fits.iter().filter(|f| f.mean.is_some()).count(),
      se_rows: fits.iter().filter(|f| f.se.is_some()).count(),
      empty_windows: fits.iter().filter(|f| f.neighbors == 0).count(),
      singular_windows: fits
        .iter()
        .filter(|f| f.neighbors > 0 && f.mean.is_none())
        .count(),
      min_neighbors: fits.iter().map(|f| f.neighbors).min().unwrap_or(0),
      max_neighbors: fits.iter().map(|f| f.neighbors).max().unwrap_or(0),
    })))
  }
}
