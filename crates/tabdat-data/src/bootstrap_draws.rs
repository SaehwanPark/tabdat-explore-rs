use crate::*;
use tabdat_stats::BootstrapCoefficientDraws;

impl DuckDbBackend {
  /// Append one row per replication and coefficient, atomically. Names are
  /// values, so a predictor called "replicate" cannot replace the copy key.
  /// Never replace a named table or change the active relation.
  pub fn create_bootstrap_draws(
    &mut self,
    name: &str,
    parameters: &[String],
    draws: &BootstrapCoefficientDraws,
  ) -> Result<DatasetInfo, DataError> {
    let reps = draws.observation_counts.len();
    if parameters.is_empty()
      || reps < 2
      || parameters.len() != draws.columns.len()
      || draws.columns.iter().any(|v| v.len() != reps)
    {
      return Err(DataError);
    }
    let row_count = parameters
      .len()
      .checked_mul(reps)
      .and_then(|n| u64::try_from(n).ok())
      .ok_or(DataError)?;
    let fields = [
      ("replicate", "BIGINT"),
      ("observation_count", "BIGINT"),
      ("coefficient_index", "BIGINT"),
      ("term", "VARCHAR"),
      ("estimate", "DOUBLE"),
    ];
    let ddl = fields
      .iter()
      .map(|(key, ty)| format!("{} {ty} NOT NULL", quote_identifier(key)))
      .collect::<Vec<_>>()
      .join(", ");
    let table = named_table_identifier(name);
    let transaction = self.connection.transaction().map_err(|_| DataError)?;
    transaction
      .execute_batch(&format!("CREATE TEMP TABLE {table} ({ddl})"))
      .map_err(|_| DataError)?;
    {
      let mut appender = transaction.appender(&table).map_err(|_| DataError)?;
      for (i, &n) in draws.observation_counts.iter().enumerate() {
        let replicate = i64::try_from(i + 1).map_err(|_| DataError)?;
        let count = i64::try_from(n).map_err(|_| DataError)?;
        for (j, term) in parameters.iter().enumerate() {
          let index = i64::try_from(j).map_err(|_| DataError)?;
          let value = draws.columns[j][i];
          if count <= 0 || !value.is_finite() {
            return Err(DataError);
          }
          appender
            .append_row(params![replicate, count, index, term, value])
            .map_err(|_| DataError)?;
        }
      }
      appender.flush().map_err(|_| DataError)?;
    }
    transaction.commit().map_err(|_| DataError)?;
    Ok(DatasetInfo {
      source: PathBuf::from(name),
      row_count,
      columns: fields
        .into_iter()
        .map(|(key, ty)| ColumnInfo {
          name: key.to_owned(),
          data_type: ty.to_owned(),
        })
        .collect(),
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn failed_append_rolls_back_and_existing_tables_survive_collisions() {
    let mut db = DuckDbBackend::new().unwrap();
    db.execute_batch(&format!(
      "CREATE TEMP TABLE {ACTIVE_TABLE} AS SELECT 9 AS x"
    ))
    .unwrap();
    let terms = ["intercept".to_owned(), "한글 ' replicate".to_owned()];
    let mut draws = BootstrapCoefficientDraws {
      observation_counts: vec![4, 6],
      columns: vec![vec![2.25, -3.0], vec![0.75, f64::INFINITY]],
    };
    assert!(db.create_bootstrap_draws("fits", &terms, &draws).is_err());
    draws.columns[1][1] = 1.25;
    let dataset = db.create_bootstrap_draws("fits", &terms, &draws).unwrap();
    assert_eq!(dataset.row_count, 4);
    draws.columns[0][0] = 9.0;
    assert!(db.create_bootstrap_draws("fits", &terms, &draws).is_err());
    assert_eq!(
      db.run_sql("SELECT x FROM active").unwrap().1[0][0],
      CellValue::SignedInteger(9)
    );
    assert_eq!(db.activate_named_table("fits").unwrap(), dataset);
    let rows = db.run_sql("SELECT * FROM active").unwrap().1;
    assert_eq!(rows[0][4], CellValue::Float(2.25));
    assert_eq!(rows[3][3], CellValue::Text(terms[1].clone()));
    assert_eq!(rows[3][4], CellValue::Float(1.25));
  }
}
