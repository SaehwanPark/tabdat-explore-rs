use crate::*;
use tabdat_reporting::scatter_svg::{
  MAX_SCATTER_ROWS, ScatterSvgData, ScatterSvgRow, render_line_svg, render_scatter_svg,
};

fn scatter_error(message: impl Into<String>) -> RuntimeError {
  RuntimeError::ScatterFailed {
    message: message.into(),
  }
}

impl Session {
  pub(crate) fn execute_scatter(
    &self,
    command: &ScatterCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let path = command.saving.as_deref().map(Path::new).ok_or_else(|| {
      scatter_error(
        "requires explicit saving(\"file.svg\") noopen; automatic paths/opening are not installed",
      )
    })?;
    if command.open_artifact {
      return Err(scatter_error(
        "automatic opening is not installed; add noopen",
      ));
    }
    tabdat_io::validate_svg_path(path)?;
    if command.line_variables.len() > 3 {
      return Err(scatter_error("lines accepts at most three variables"));
    }
    let jitter_y = command
      .jitter_y
      .as_deref()
      .unwrap_or("0")
      .parse::<f64>()
      .ok()
      .filter(|v| v.is_finite() && *v >= 0.0)
      .ok_or_else(|| scatter_error("jitter must be finite and nonnegative"))?;
    let (plot, scatter_points) = self.publish_xy(
      path,
      &command.x_variable,
      Some((&command.y_variable, jitter_y)),
      &command.line_variables,
      command.title.as_deref(),
    )?;
    Ok(ExecutionResult::Plot(PlotArtifactResult {
      path: plot.path,
      format: plot.format,
      width: plot.width,
      height: plot.height,
      candidate_rows: plot.candidate_rows,
      x_variable: plot.x_variable,
      scatter: PlotSeriesSummary {
        variable: command.y_variable.clone(),
        point_count: scatter_points,
        omitted_rows: plot.candidate_rows - scatter_points,
      },
      lines: plot.lines,
      jitter_y,
      jitter_convention: "deterministic_row_index_pattern_outcome_units".into(),
      coordinate_precision: plot.coordinate_precision,
    }))
  }

  pub(crate) fn execute_line(
    &self,
    command: &LineCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let path = Path::new(&command.saving);
    tabdat_io::validate_svg_path(path)?;
    if !(1..=4).contains(&command.line_variables.len())
      || command.line_variables.iter().collect::<BTreeSet<_>>().len()
        != command.line_variables.len()
    {
      return Err(RuntimeError::LineFailed {
        message: "requires one to four unique y variables".into(),
      });
    }
    let (plot, _) = self.publish_xy(
      path,
      &command.x_variable,
      None,
      &command.line_variables,
      command.title.as_deref(),
    )?;
    Ok(ExecutionResult::LinePlot(plot))
  }

  /// Read the current numeric columns once. Only publication has a side effect.
  fn publish_xy(
    &self,
    path: &Path,
    x: &str,
    scatter: Option<(&str, f64)>,
    lines: &[String],
    title: Option<&str>,
  ) -> Result<(LinePlotResult, usize), RuntimeError> {
    let kind = if scatter.is_some() { "scatter" } else { "line" };
    let error = |message: String| {
      if scatter.is_some() {
        scatter_error(message)
      } else {
        RuntimeError::LineFailed { message }
      }
    };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: kind })?;
    let variables: Vec<&str> = std::iter::once(x)
      .chain(scatter.map(|(y, _)| y))
      .chain(lines.iter().map(String::as_str))
      .collect();
    let line_start = 1 + usize::from(scatter.is_some());
    for variable in &variables {
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == *variable)
        .ok_or_else(|| error(format!("unknown variable: {variable}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(error(format!(
          "requires numeric coordinates; {variable} has type {}",
          column.data_type
        )));
      }
    }
    if dataset.row_count > MAX_SCATTER_ROWS as u64 {
      return Err(error(
        "exceeds 10000 candidate rows; select an explicit plotting cohort first".into(),
      ));
    }
    let mut rows = Vec::with_capacity(dataset.row_count as usize);
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE} LIMIT {}",
      variables
        .iter()
        .map(|s| quote_identifier(s))
        .collect::<Vec<_>>()
        .join(", "),
      MAX_SCATTER_ROWS + 1
    );
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: kind })?
      .visit_rows(
        &query,
        |row| {
          if rows.len() == MAX_SCATTER_ROWS {
            return Err(error("exceeds 10000 candidate rows".into()));
          }
          let values = (0..variables.len())
            .map(|i| {
              row
                .cell(i)
                .map(cell_to_f64)
                .map_err(|_| error("could not read numeric coordinates".into()))
            })
            .collect::<Result<Vec<_>, _>>()?;
          rows.push(ScatterSvgRow {
            x: values[0],
            y: scatter.and_then(|_| values[1]),
            lines: values[line_start..].to_vec(),
          });
          Ok(())
        },
        |_| error("could not read plotting data".into()),
      )?;
    let display_label = |variable: &str| {
      self
        .label_metadata
        .variable_labels
        .iter()
        .find(|(name, _)| name == variable)
        .map_or_else(|| variable.to_owned(), |(_, text)| text.clone())
    };
    let y_label = match scatter {
      Some((y, _)) => display_label(y),
      None if lines.len() == 1 => display_label(&lines[0]),
      None => "Value".into(),
    };
    let data = ScatterSvgData {
      x_variable: x.to_owned(),
      y_variable: scatter.map_or("", |(y, _)| y).to_owned(),
      x_label: display_label(x),
      y_label,
      title: title.map(str::to_owned),
      line_variables: lines.to_vec(),
      line_labels: lines.iter().map(|s| display_label(s)).collect(),
      jitter_y: scatter.map_or(0.0, |(_, value)| value),
      rows,
    };
    let rendered = if scatter.is_some() {
      render_scatter_svg(&data)
    } else {
      render_line_svg(&data)
    }
    .map_err(error)?;
    tabdat_io::publish_svg(path, &rendered.svg)?;
    let candidate_rows = data.rows.len();
    let summaries = lines
      .iter()
      .zip(rendered.line_points)
      .map(|(variable, count)| PlotSeriesSummary {
        variable: variable.clone(),
        point_count: count,
        omitted_rows: candidate_rows - count,
      })
      .collect();
    let result = LinePlotResult {
      path: path.to_owned(),
      format: "svg".into(),
      width: rendered.width,
      height: rendered.height,
      candidate_rows,
      x_variable: x.to_owned(),
      lines: summaries,
      coordinate_precision: "float64".into(),
    };
    Ok((result, rendered.scatter_points))
  }
}
