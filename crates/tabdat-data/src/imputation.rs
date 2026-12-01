use crate::*;

pub struct ImputationSummaryRow {
  pub imputation: i64,
  pub parameter: String,
  pub estimate: f64,
  pub standard_error: f64,
  pub complete_df: Option<i64>,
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
    if datasets.iter().any(|draw| draw.len() != ids.len()) || summaries.len() != datasets.len() * 3
    {
      return Err(DataError);
    }
    let [completed_name, estimates_name] = table_names;
    let completed = named_table_identifier(completed_name);
    let estimates = named_table_identifier(estimates_name);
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
    let ddl = |columns: &[(&str, &str)]| {
      columns
        .iter()
        .map(|(name, data_type)| format!("{} {data_type}", quote_identifier(name)))
        .collect::<Vec<_>>()
        .join(", ")
    };
    let transaction = self.connection.transaction().map_err(|_| DataError)?;
    transaction
      .execute_batch(&format!(
        "CREATE TEMP TABLE {completed} ({});
         CREATE TEMP TABLE {estimates} ({});",
        ddl(&completed_columns),
        ddl(&estimate_columns),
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
    Ok((
      describe(
        completed_name,
        &completed_columns,
        datasets.len() * ids.len(),
      ),
      describe(estimates_name, &estimate_columns, summaries.len()),
    ))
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
}
