use crate::*;
use tabdat_reporting::histogram_svg::{HISTOGRAM_HEIGHT, HISTOGRAM_WIDTH, render_histogram_svg};

const DEFAULT_BINS: i64 = 10;
const MAX_BINS: i64 = 512;

fn failure(message: impl Into<String>) -> RuntimeError {
  RuntimeError::HistogramFailed {
    message: message.into(),
  }
}

fn publication_error(error: RuntimeError) -> RuntimeError {
  match error {
    RuntimeError::PlotWriteFailed { path, message } => {
      failure(format!("could not publish {}: {message}", path.display()))
    }
    other => other,
  }
}

fn bin_edges(mut lower: f64, mut upper: f64, count: usize) -> Result<Vec<f64>, RuntimeError> {
  if lower == upper {
    let half_width = (0.05 * lower.abs()).max(0.5);
    lower -= half_width;
    upper += half_width;
  }
  let span = upper - lower;
  if !span.is_finite() || span <= 0.0 {
    return Err(failure(
      "the numeric range is too wide for equal-width bins",
    ));
  }
  let edges: Vec<_> = (0..count)
    .map(|index| lower + span * (index as f64 / count as f64))
    .chain(std::iter::once(upper))
    .collect();
  if edges.windows(2).any(|pair| pair[0] >= pair[1]) {
    return Err(failure("bin edges are indistinguishable; use fewer bins"));
  }
  Ok(edges)
}

impl Session {
  pub(crate) fn execute_histogram(
    &self,
    command: &HistogramCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let path = command
      .saving
      .as_deref()
      .map(Path::new)
      .ok_or_else(|| failure("requires explicit saving(\"file.svg\") noopen"))?;
    if command.open_artifact {
      return Err(failure("automatic opening is unavailable; add noopen"));
    }
    tabdat_io::validate_svg_path(path).map_err(publication_error)?;
    let bins = command.bins.unwrap_or(DEFAULT_BINS);
    if !(1..=MAX_BINS).contains(&bins) {
      return Err(failure(format!("bins must be between 1 and {MAX_BINS}")));
    }
    let bin_count = bins as usize;
    let no_data = || RuntimeError::NoActiveDataset {
      command: "histogram",
    };
    let dataset = self.active_dataset.as_ref().ok_or_else(no_data)?;
    let backend = self.backend.as_ref().ok_or_else(no_data)?;
    let column = dataset
      .columns
      .iter()
      .find(|column| column.name == command.variable)
      .ok_or_else(|| failure(format!("unknown variable: {}", command.variable)))?;
    if !is_numeric_data_type(&column.data_type) {
      return Err(failure(format!(
        "requires a numeric variable; {} has type {}",
        column.name, column.data_type
      )));
    }
    let candidate_rows = usize::try_from(dataset.row_count)
      .map_err(|_| failure("the candidate row count is unrepresentable"))?;
    let numeric = quote_identifier(&command.variable);
    let sample = format!(
      "SELECT v FROM (SELECT CAST({numeric} AS DOUBLE) AS v FROM {ACTIVE_TABLE}) sample WHERE isfinite(v)"
    );
    let mut bounds = None;
    backend.visit_rows(
      &format!("SELECT MIN(v), MAX(v) FROM ({sample}) sample"),
      |row| {
        let lower = row.cell(0).ok().and_then(cell_to_f64);
        let upper = row.cell(1).ok().and_then(cell_to_f64);
        bounds = lower.zip(upper);
        Ok(())
      },
      |error| failure(format!("could not read the sample range: {error}")),
    )?;
    let (lower, upper) =
      bounds.ok_or_else(|| failure("requires at least one finite observation"))?;
    let edges = bin_edges(lower, upper, bin_count)?;
    let mut counts = vec![0; bin_count];
    // Count against the reported floating-point edges, including the maximum
    // in the final bin. A second scan avoids buffering the active column.
    backend.visit_rows(
      &sample,
      |row| {
        let value = row
          .cell(0)
          .ok()
          .and_then(cell_to_f64)
          .ok_or_else(|| failure("could not read a finite observation"))?;
        if !value.is_finite() || value < lower || value > upper {
          return Err(failure("the numeric sample changed while binning"));
        }
        let index = edges.partition_point(|edge| *edge <= value);
        counts[(index - 1).min(bin_count - 1)] += 1;
        Ok(())
      },
      |error| failure(format!("could not count observations: {error}")),
    )?;
    let finite_rows: usize = counts.iter().sum();
    let omitted_rows = candidate_rows
      .checked_sub(finite_rows)
      .filter(|_| finite_rows > 0)
      .ok_or_else(|| failure("the numeric sample changed while binning"))?;
    let bins = edges
      .windows(2)
      .zip(counts)
      .map(|(edge, count)| {
        let density = (count as f64 / finite_rows as f64) / (edge[1] - edge[0]);
        if !density.is_finite() {
          return Err(failure("bin density is unrepresentable; use fewer bins"));
        }
        Ok(HistogramBinResult {
          lower: edge[0],
          upper: edge[1],
          count,
          density,
        })
      })
      .collect::<Result<Vec<_>, _>>()?;
    let label = self
      .label_metadata
      .variable_labels
      .iter()
      .find(|(name, _)| name == &command.variable)
      .map_or(command.variable.as_str(), |(_, label)| label.as_str());
    let svg = render_histogram_svg(label, &bins, command.density);
    tabdat_io::publish_svg(path, &svg).map_err(publication_error)?;
    Ok(ExecutionResult::Histogram(HistogramArtifactResult {
      path: path.to_owned(),
      format: "svg".into(),
      width: HISTOGRAM_WIDTH,
      height: HISTOGRAM_HEIGHT,
      variable: command.variable.clone(),
      candidate_rows,
      finite_rows,
      omitted_rows,
      density: command.density,
      bins,
    }))
  }
}
