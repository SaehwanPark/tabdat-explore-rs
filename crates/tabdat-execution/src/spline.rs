use crate::*;

const MAX_SPLINE_CELLS: u64 = 2_000_000;

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::MksplineFailed(message.to_string())
}

impl Session {
  pub(crate) fn execute_mkspline(
    &mut self,
    c: &MksplineCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "mkspline",
      })?
      .clone();
    if !MksplineCommand::valid_stub(&c.stub) {
      return Err(failed("a valid new column stub is required"));
    }
    let x = data
      .columns
      .iter()
      .find(|col| col.name == c.source)
      .ok_or_else(|| failed(format!("unknown source variable: {}", c.source)))?;
    if !is_numeric_data_type(&x.data_type) {
      return Err(failed("source must be numeric"));
    }
    let spline = c.basis().map_err(failed)?;
    let knots = spline.knots();
    let generated = (1..knots.len())
      .map(|i| format!("{}{i}", c.stub))
      .collect::<Vec<_>>();
    if let Some(name) = generated.iter().find(|name| {
      data
        .columns
        .iter()
        .any(|col| col.name.eq_ignore_ascii_case(name))
    }) {
      return Err(failed(format!("target already exists: {name}")));
    }
    if data.row_count.saturating_mul(generated.len() as u64) > MAX_SPLINE_CELLS {
      return Err(failed(format!(
        "at most {MAX_SPLINE_CELLS} basis cells are supported"
      )));
    }
    let mut columns = (0..generated.len())
      .map(|_| Vec::with_capacity(data.row_count as usize))
      .collect::<Vec<_>>();
    let (mut finite_rows, mut missing_rows, mut below_first, mut above_last) =
      (0_u64, 0_u64, 0_u64, 0_u64);
    let query = format!("SELECT {} FROM {ACTIVE_TABLE}", quote_identifier(&c.source));
    self
      .backend
      .as_ref()
      .ok_or_else(|| failed("data backend unavailable"))?
      .visit_rows(
        &query,
        |row| {
          let cell = row.cell(0).map_err(|_| failed("cannot read source cell"))?;
          if let Some(v) = cell_to_f64(cell).filter(|x| x.is_finite()) {
            let values = spline.evaluate(v).map_err(failed)?;
            for (col, value) in columns.iter_mut().zip(values) {
              col.push(Some(value));
            }
            finite_rows += 1;
            below_first += u64::from(v < knots[0]);
            above_last += u64::from(v > knots[knots.len() - 1]);
          } else {
            for col in &mut columns {
              col.push(None);
            }
            missing_rows += 1;
          }
          Ok(())
        },
        failed,
      )?;
    let names = generated.iter().map(String::as_str).collect::<Vec<_>>();
    let values = columns.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let next = self
      .backend
      .as_mut()
      .ok_or_else(|| failed("data backend unavailable"))?
      .add_numeric_columns(&data, &names, &values)
      .map_err(|_| failed("could not publish spline columns"))?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::Mkspline(Box::new(MksplineResult {
      dataset,
      source: c.source.clone(),
      generated,
      knots: knots.to_vec(),
      finite_rows,
      missing_rows,
      below_first,
      above_last,
    })))
  }
}
