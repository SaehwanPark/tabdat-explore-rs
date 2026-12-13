use crate::*;
use tabdat_reporting::histogram_svg::{
  HISTOGRAM_HEIGHT, HISTOGRAM_WIDTH, render_histogram_with_overlay,
};

const DEFAULT_BINS: i64 = 10;
const MAX_BINS: i64 = 512;
const MAX_KERNEL_VALUES: usize = 100_000;

fn discrete_edges(lower: f64, upper: f64) -> Result<Vec<f64>, RuntimeError> {
  // Adjacent half-integers cease to be distinct at 2^52 in binary64.
  if lower.abs().max(upper.abs()) >= 2.0_f64.powi(52) {
    return Err(failure("discrete values must have magnitude below 2^52"));
  }
  if upper - lower >= MAX_BINS as f64 {
    return Err(failure(format!(
      "discrete range exceeds {MAX_BINS} unit bins"
    )));
  }
  let bins = (upper - lower) as usize + 1;
  Ok((0..=bins).map(|i| lower - 0.5 + i as f64).collect())
}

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
    if command.discrete && command.bins.is_some() {
      return Err(failure("discrete cannot be combined with bins"));
    }
    let bins = command.bins.unwrap_or(DEFAULT_BINS);
    if !(1..=MAX_BINS).contains(&bins) {
      return Err(failure(format!("bins must be between 1 and {MAX_BINS}")));
    }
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
    // Reject fractional DECIMALs before conversion could round them to integers.
    let expression = if command.discrete {
      format!(
        "CASE WHEN {numeric} <> floor({numeric}) THEN error('discrete requires integer observations') ELSE CAST(floor({numeric}) AS DOUBLE) END"
      )
    } else {
      format!("CAST({numeric} AS DOUBLE)")
    };
    let sample = format!(
      "SELECT v FROM (SELECT {expression} AS v FROM {ACTIVE_TABLE}) sample WHERE isfinite(v)"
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
    let edges = if command.discrete {
      discrete_edges(lower, upper)?
    } else {
      bin_edges(lower, upper, bins as usize)?
    };
    let bin_count = edges.len() - 1;
    let mut counts = vec![0usize; bin_count];
    // Density needs exact values. Group ties in DuckDB and keep the ordinary
    // histogram on its original streaming path without materializing rows.
    let mut support = Vec::new();
    let query = if command.kdensity {
      format!(
        "SELECT v, count(*) FROM ({sample}) sample GROUP BY v ORDER BY v LIMIT {}",
        MAX_KERNEL_VALUES + 1
      )
    } else {
      sample
    };
    backend.visit_rows(
      &query,
      |row| {
        let value = row
          .cell(0)
          .ok()
          .and_then(cell_to_f64)
          .ok_or_else(|| failure("could not read a finite observation"))?;
        if !value.is_finite() || value < lower || value > upper {
          return Err(failure("the numeric sample changed while binning"));
        }
        let count = if command.kdensity {
          if support.len() == MAX_KERNEL_VALUES {
            return Err(failure(format!(
              "kdensity supports at most {MAX_KERNEL_VALUES} distinct values"
            )));
          }
          let Ok(CellValue::SignedInteger(n)) = row.cell(1) else {
            return Err(failure("could not read the value frequency"));
          };
          let count =
            usize::try_from(*n).map_err(|_| failure("value frequency is unrepresentable"))?;
          support.push((value, count));
          count
        } else {
          1
        };
        let index = edges.partition_point(|edge| *edge <= value);
        counts[(index - 1).min(bin_count - 1)] += count;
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
    let density = command.density || command.kdensity;
    let kernel_density = if command.kdensity {
      let alignment = if command.discrete { bin_count } else { 1 };
      Some(
        tabdat_stats::epanechnikov_density(&support, edges[0], edges[bin_count], alignment)
          .map_err(|error| failure(error.to_string()))?,
      )
    } else {
      None
    };
    let svg = render_histogram_with_overlay(
      label,
      &bins,
      density,
      command.discrete,
      kernel_density.as_ref(),
    );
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
      density,
      discrete: command.discrete,
      kernel_density,
      bins,
    }))
  }
}
