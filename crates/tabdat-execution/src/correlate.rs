use crate::*;
use tabdat_stats::correlation::Scatter;

fn error(message: impl ToString) -> RuntimeError {
  RuntimeError::CorrelateFailed {
    message: message.to_string(),
  }
}

// Form integer and fixed-point differences before the float conversion.
// Adjacent large integers must not collapse into a constant column.
pub(super) fn offset(cell: &CellValue, first: &CellValue) -> Result<f64, &'static str> {
  let signed = |x: i128, y: i128| {
    if x < y {
      -(x.abs_diff(y) as f64)
    } else {
      x.abs_diff(y) as f64
    }
  };
  match (cell, first) {
    (CellValue::SignedInteger(x), CellValue::SignedInteger(y)) => Ok(signed(*x, *y)),
    (CellValue::UnsignedInteger(x), CellValue::UnsignedInteger(y)) => Ok(if x < y {
      -(x.abs_diff(*y) as f64)
    } else {
      x.abs_diff(*y) as f64
    }),
    (
      CellValue::Decimal {
        value: x, scale, ..
      },
      CellValue::Decimal {
        value: y, scale: t, ..
      },
    ) if scale == t => Ok(signed(*x, *y) / 10f64.powi(i32::from(*scale))),
    // The kernel handles float offsets including opposite sign extrema.
    (CellValue::Float(x), CellValue::Float(_)) => Ok(*x),
    _ => Err("expected a stable numeric column type"),
  }
}

/// Validate a numeric list and optional boolean predicate before building
/// a read-only projection. Callers choose whether to retain candidate positions.
pub(super) fn numeric_projection(
  dataset: &DatasetInfo,
  variables: &[String],
  condition: Option<GenerateExpression>,
  error: fn(String) -> RuntimeError,
) -> Result<(String, Option<String>), RuntimeError> {
  let mut seen = BTreeSet::new();
  for name in variables {
    if !seen.insert(name) {
      return Err(error(format!("repeated variable {name}")));
    }
    let column = dataset
      .columns
      .iter()
      .find(|c| &c.name == name)
      .ok_or_else(|| error(format!("unknown variable {name}")))?;
    if !is_numeric_data_type(&column.data_type) {
      return Err(error(format!("requires a numeric variable: {name}")));
    }
  }
  let select = variables
    .iter()
    .map(|name| quote_identifier(name))
    .collect::<Vec<_>>()
    .join(", ");
  let predicate = if let Some(condition) = condition {
    let predicate = bounded_expression_to_assert(&condition)
      .ok_or_else(|| error("unsupported if expression".into()))?;
    for name in expression_identifiers(&predicate) {
      if !dataset.columns.iter().any(|c| c.name == name) {
        return Err(error(format!("unknown variable {name}")));
      }
    }
    if !matches!(
      expression_domain(&predicate, dataset).map_err(|e| error(e.to_string()))?,
      ExpressionDomain::Boolean | ExpressionDomain::Null
    ) {
      return Err(error("if requires a boolean expression".into()));
    }
    let sql = compile_assert_expression(&predicate, dataset)
      .map_err(|_| error("could not compile if expression".into()))?;
    Some(sql)
  } else {
    None
  };
  Ok((select, predicate))
}

impl Session {
  pub(crate) fn execute_correlate(
    &self,
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    covariance: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "correlate",
      })?;
    let mut scatter = Scatter::new(variables.len()).map_err(error)?;
    let (select, predicate) = numeric_projection(dataset, &variables, condition, error)?;
    let mut query = format!("SELECT {select} FROM {ACTIVE_TABLE}");
    if let Some(sql) = predicate {
      query.push_str(&format!(" WHERE ({sql})"));
    }
    let mut eligible = 0u64;
    let k = variables.len();
    let mut origin = Vec::with_capacity(k);
    let mut values = vec![0.0; k];
    let backend = self.backend.as_ref().ok_or(RuntimeError::NoActiveDataset {
      command: "correlate",
    })?;
    backend.visit_rows(
      &query,
      |row| {
        eligible += 1;
        let read = |j| {
          row
            .cell(j)
            .map_err(|_| error("could not read numeric cell"))
        };
        for j in 0..k {
          let cell = read(j)?;
          if matches!(cell, CellValue::Null) || matches!(cell,CellValue::Float(x) if !x.is_finite())
          {
            return Ok(());
          }
        }
        if origin.is_empty() {
          for j in 0..k {
            origin.push(read(j)?.clone());
          }
        }
        for j in 0..k {
          values[j] = offset(read(j)?, &origin[j]).map_err(error)?;
        }
        scatter.push(&values).map_err(error)
      },
      error,
    )?;
    let observation_count = scatter.count() as u64;
    let matrix = scatter.finish(covariance).map_err(error)?;
    Ok(ExecutionResult::Correlate(CorrelateResult {
      variables,
      covariance,
      total_rows: dataset.row_count,
      eligible_rows: eligible,
      observation_count,
      excluded_incomplete: eligible - observation_count,
      degrees_of_freedom: observation_count - 1,
      matrix,
    }))
  }
}
