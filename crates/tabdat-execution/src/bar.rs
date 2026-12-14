use crate::*;
use tabdat_reporting::bar_svg::{MAX_CATEGORIES, render_bar_svg};

fn failed(message: impl Into<String>) -> RuntimeError {
  RuntimeError::BarFailed {
    message: message.into(),
  }
}

impl Session {
  pub(crate) fn execute_bar(&self, command: &BarCommand) -> Result<ExecutionResult, RuntimeError> {
    let path = command
      .saving
      .as_deref()
      .map(Path::new)
      .ok_or_else(|| failed("requires saving(\"file.svg\") noopen"))?;
    if command.open_artifact {
      return Err(failed("automatic opening is unavailable, add noopen"));
    }
    tabdat_io::validate_svg_path(path)?;
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "bar" })?;
    if !dataset.columns.iter().any(|c| c.name == command.variable) {
      return Err(failed(format!("unknown variable: {}", command.variable)));
    }
    // Group and break ties on the native value. Casting earlier would order
    // 10 before 2 and could collapse distinct values with equal display text.
    let col = quote_identifier(&command.variable);
    let filter = if command.include_missing {
      String::new()
    } else {
      format!("WHERE {col} IS NOT NULL")
    };
    let query = format!(
      // Return one character beyond the limit to reject rather than silently
      // truncating an oversized category. Never copy a giant string into Rust.
      "SELECT left(CAST({col} AS VARCHAR),81),COUNT(*) FROM {ACTIVE_TABLE} {filter} \
       GROUP BY {col} ORDER BY ({col} IS NULL),COUNT(*) DESC,{col} ASC NULLS LAST LIMIT {}",
      MAX_CATEGORIES + 1
    );
    let mut rows = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "bar" })?
      .visit_rows(
        &query,
        |row| {
          if rows.len() == MAX_CATEGORIES {
            return Err(failed(format!(
              "exceeds {MAX_CATEGORIES} categories, group or filter first"
            )));
          }
          let value = match row.cell(0) {
            Ok(CellValue::Null) => None,
            Ok(CellValue::Text(text)) => Some(text.clone()),
            _ => return Err(failed("could not read a category")),
          };
          let Ok(CellValue::SignedInteger(n)) = row.cell(1) else {
            return Err(failed("could not read a count"));
          };
          rows.push((
            value,
            u64::try_from(*n).map_err(|_| failed("invalid category count"))?,
          ));
          Ok(())
        },
        |_| failed("could not group plotting data"),
      )?;
    let variable_label = self
      .label_metadata
      .variable_labels
      .iter()
      .find(|(name, _)| name == &command.variable)
      .map_or_else(|| command.variable.clone(), |(_, label)| label.clone());
    let plot = render_bar_svg(&variable_label, dataset.row_count, rows).map_err(failed)?;
    tabdat_io::publish_svg(path, &plot.svg)?;
    Ok(ExecutionResult::BarPlot(BarPlotResult {
      path: path.to_owned(),
      format: "svg".into(),
      width: plot.width,
      height: plot.height,
      variable: command.variable.clone(),
      variable_label,
      include_missing: command.include_missing,
      candidate_rows: dataset.row_count,
      plotted_rows: plot.plotted_rows,
      omitted_rows: dataset.row_count - plot.plotted_rows,
      categories: plot.categories,
    }))
  }
}
