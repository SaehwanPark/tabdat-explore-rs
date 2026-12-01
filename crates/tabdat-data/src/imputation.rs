use crate::*;

pub struct ImputationSummaryRow {
  pub imputation: i64,
  pub parameter: String,
  pub estimate: f64,
  pub standard_error: f64,
  pub complete_df: Option<i64>,
}

/// One ordered posterior diagnostic draw for the Gaussian imputation trace.
/// The parameter order is fixed by `tabdat_stats::GAUSSIAN_DIAGNOSTIC_PARAMETERS`.
pub struct ImputationTraceRow {
  pub chain: i64,
  pub sweep: i64,
  pub parameters: [f64; 9],
}

/// Optional trace output bundled for atomic imputation publication.
pub struct ImputationTrace<'a> {
  pub name: &'a str,
  pub rows: &'a [ImputationTraceRow],
}

impl DuckDbBackend {
  /// Publish both named tables and a new active copy in one transaction.
  pub fn create_imputation_tables(
    &mut self,
    table_names: [&str; 2],
    variables: [&str; 4],
    ids: &[i64],
    datasets: &[Vec<[f64; 3]>],
    summaries: &[ImputationSummaryRow],
  ) -> Result<(DatasetInfo, DatasetInfo), DataError> {
    let (completed, estimates, _) = self.create_imputation_tables_with_trace(
      table_names,
      variables,
      ids,
      datasets,
      summaries,
      None,
    )?;
    Ok((completed, estimates))
  }

  /// Publish completed data, estimates, an optional posterior trace and a new
  /// active copy in one transaction. A trace collision rolls back all outputs
  /// and leaves the active relation unchanged.
  pub fn create_imputation_tables_with_trace(
    &mut self,
    table_names: [&str; 2],
    variables: [&str; 4],
    ids: &[i64],
    datasets: &[Vec<[f64; 3]>],
    summaries: &[ImputationSummaryRow],
    trace: Option<ImputationTrace<'_>>,
  ) -> Result<(DatasetInfo, DatasetInfo, Option<DatasetInfo>), DataError> {
    let (trace_name, traces) =
      trace.map_or((None, &[][..]), |trace| (Some(trace.name), trace.rows));
    if datasets.iter().any(|draw| draw.len() != ids.len()) || summaries.len() != datasets.len() * 3
    {
      return Err(DataError);
    }
    if traces.iter().any(|row| {
      row.chain < 1 || row.sweep < 1 || row.parameters.iter().any(|value| !value.is_finite())
    }) {
      return Err(DataError);
    }
    let [completed_name, estimates_name] = table_names;
    let completed = named_table_identifier(completed_name);
    let estimates = named_table_identifier(estimates_name);
    let trace = trace_name.map(named_table_identifier);
    let completed_columns = [
      ("imputation", "BIGINT"),
      (variables[0], "BIGINT"),
      (variables[1], "DOUBLE"),
      (variables[2], "DOUBLE"),
      (variables[3], "DOUBLE"),
    ];
    let estimate_columns = [
      ("imputation", "BIGINT"),
      ("parameter", "VARCHAR"),
      ("estimate", "DOUBLE"),
      ("standard_error", "DOUBLE"),
      ("complete_df", "BIGINT"),
    ];
    let trace_columns = [
      ("chain", "BIGINT"),
      ("sweep", "BIGINT"),
      ("mean_y", "DOUBLE"),
      ("mean_x1", "DOUBLE"),
      ("mean_x2", "DOUBLE"),
      ("sd_y", "DOUBLE"),
      ("sd_x1", "DOUBLE"),
      ("sd_x2", "DOUBLE"),
      ("cor_y_x1", "DOUBLE"),
      ("cor_y_x2", "DOUBLE"),
      ("cor_x1_x2", "DOUBLE"),
    ];
    let ddl = |columns: &[(&str, &str)]| {
      columns
        .iter()
        .map(|(name, data_type)| format!("{} {data_type}", quote_identifier(name)))
        .collect::<Vec<_>>()
        .join(", ")
    };
    let trace_ddl = trace
      .as_ref()
      .map(|trace| format!(" CREATE TEMP TABLE {trace} ({});", ddl(&trace_columns)))
      .unwrap_or_default();
    let transaction = self.connection.transaction().map_err(|_| DataError)?;
    transaction
      .execute_batch(&format!(
        "CREATE TEMP TABLE {completed} ({});
         CREATE TEMP TABLE {estimates} ({});{}",
        ddl(&completed_columns),
        ddl(&estimate_columns),
        trace_ddl,
      ))
      .map_err(|_| DataError)?;
    {
      let mut appender = transaction.appender(&completed).map_err(|_| DataError)?;
      for (index, draw) in datasets.iter().enumerate() {
        let imputation = i64::try_from(index + 1).map_err(|_| DataError)?;
        for (id, [y, x1, x2]) in ids.iter().zip(draw) {
          appender
            .append_row(params![imputation, id, y, x1, x2])
            .map_err(|_| DataError)?;
        }
      }
      appender.flush().map_err(|_| DataError)?;
    }
    if let Some(trace) = &trace {
      let mut appender = transaction.appender(trace).map_err(|_| DataError)?;
      for row in traces {
        appender
          .append_row(params![
            row.chain,
            row.sweep,
            row.parameters[0],
            row.parameters[1],
            row.parameters[2],
            row.parameters[3],
            row.parameters[4],
            row.parameters[5],
            row.parameters[6],
            row.parameters[7],
            row.parameters[8],
          ])
          .map_err(|_| DataError)?;
      }
      appender.flush().map_err(|_| DataError)?;
    }
    {
      let mut appender = transaction.appender(&estimates).map_err(|_| DataError)?;
      for summary in summaries {
        appender
          .append_row(params![
            summary.imputation,
            &summary.parameter,
            summary.estimate,
            summary.standard_error,
            summary.complete_df,
          ])
          .map_err(|_| DataError)?;
      }
      appender.flush().map_err(|_| DataError)?;
    }
    transaction
      .execute_batch(&format!(
        "CREATE OR REPLACE TEMP TABLE {ACTIVE_TABLE} AS
         SELECT * FROM {completed} ORDER BY imputation, {}",
        quote_identifier(variables[0]),
      ))
      .map_err(|_| DataError)?;
    transaction.commit().map_err(|_| DataError)?;
    let describe = |name: &str, columns: &[(&str, &str)], rows: usize| DatasetInfo {
      source: PathBuf::from(name),
      row_count: rows as u64,
      columns: columns
        .iter()
        .map(|(name, data_type)| ColumnInfo {
          name: (*name).to_owned(),
          data_type: (*data_type).to_owned(),
        })
        .collect(),
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    let completed_info = describe(
      completed_name,
      &completed_columns,
      datasets.len() * ids.len(),
    );
    let estimates_info = describe(estimates_name, &estimate_columns, summaries.len());
    let trace_info = trace_name.map(|name| describe(name, &trace_columns, traces.len()));
    Ok((completed_info, estimates_info, trace_info))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn second_table_collision_rolls_back_both_outputs_and_keeps_active() {
    let mut backend = DuckDbBackend::new().unwrap();
    let taken = named_table_identifier("taken");
    let planned = named_table_identifier("planned");
    backend
      .execute_batch(&format!(
        "CREATE TEMP TABLE {ACTIVE_TABLE} AS SELECT 17::BIGINT AS owner;
         CREATE TEMP TABLE {taken} AS SELECT 29::BIGINT AS owner;"
      ))
      .unwrap();
    let rows = (0..3)
      .map(|index| ImputationSummaryRow {
        imputation: 1,
        parameter: format!("term{index}"),
        estimate: 1.0,
        standard_error: 0.5,
        complete_df: Some(2),
      })
      .collect::<Vec<_>>();
    assert!(
      backend
        .create_imputation_tables(
          ["planned", "taken"],
          ["source_row", "y", "x1", "x2"],
          &[1],
          &[vec![[1.0, 2.0, 3.0]]],
          &rows,
        )
        .is_err()
    );
    assert_eq!(
      backend
        .query_i64(&format!("SELECT owner FROM {ACTIVE_TABLE}"))
        .unwrap(),
      17
    );
    assert_eq!(
      backend
        .query_i64(&format!("SELECT owner FROM {taken}"))
        .unwrap(),
      29
    );
    assert!(backend.table_columns(&planned).is_err());
  }

  #[test]
  fn trace_collision_rolls_back_all_outputs_and_keeps_active() {
    let mut backend = DuckDbBackend::new().unwrap();
    let taken = named_table_identifier("taken_trace");
    let planned = named_table_identifier("planned_trace");
    let estimates = named_table_identifier("estimates_trace");
    backend
      .execute_batch(&format!(
        "CREATE TEMP TABLE {ACTIVE_TABLE} AS SELECT 17::BIGINT AS owner;
         CREATE TEMP TABLE {taken} AS SELECT 29::BIGINT AS owner;"
      ))
      .unwrap();
    let summaries = (0..3)
      .map(|index| ImputationSummaryRow {
        imputation: 1,
        parameter: format!("term{index}"),
        estimate: 1.0,
        standard_error: 0.5,
        complete_df: Some(2),
      })
      .collect::<Vec<_>>();
    let trace = [ImputationTraceRow {
      chain: 1,
      sweep: 1,
      parameters: [0.0; 9],
    }];
    assert!(
      backend
        .create_imputation_tables_with_trace(
          ["planned_trace", "estimates_trace"],
          ["source_row", "y", "x1", "x2"],
          &[1],
          &[vec![[1.0, 2.0, 3.0]]],
          &summaries,
          Some(ImputationTrace {
            name: "taken_trace",
            rows: &trace,
          }),
        )
        .is_err()
    );
    assert_eq!(
      backend
        .query_i64(&format!("SELECT owner FROM {ACTIVE_TABLE}"))
        .unwrap(),
      17
    );
    assert_eq!(
      backend
        .query_i64(&format!("SELECT owner FROM {taken}"))
        .unwrap(),
      29
    );
    assert!(backend.table_columns(&planned).is_err());
    assert!(backend.table_columns(&estimates).is_err());
  }
}
