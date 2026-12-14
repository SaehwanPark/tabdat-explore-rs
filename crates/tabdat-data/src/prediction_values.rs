use crate::*;

const PREDICTIONS_TABLE: &str = "__tabdat_prediction_values";

impl DuckDbBackend {
  /// Append finite/NULL Rust-computed predictions in current physical row order.
  /// Typed staging avoids interpolating entity identities or giant CASE expressions.
  pub fn add_numeric_prediction_column(
    &mut self,
    dataset: &DatasetInfo,
    target: &str,
    values: &[Option<f64>],
  ) -> Result<DatasetInfo, DataError> {
    self.add_numeric_prediction_columns(dataset, &[target], &[values])
  }

  /// Append an estimate and its two interval bounds in one staged publication.
  pub fn add_numeric_prediction_interval_columns(
    &mut self,
    dataset: &DatasetInfo,
    targets: [&str; 3],
    values: [&[Option<f64>]; 3],
  ) -> Result<DatasetInfo, DataError> {
    self.add_numeric_prediction_columns(dataset, &targets, &values)
  }

  /// Append one to four summaries in one publication. A collision or
  /// invalid value in any column must leave all original data untouched.
  pub fn add_numeric_prediction_columns(
    &mut self,
    dataset: &DatasetInfo,
    targets: &[&str],
    values: &[&[Option<f64>]],
  ) -> Result<DatasetInfo, DataError> {
    if targets.len() > 4 {
      return Err(DataError);
    }
    self.add_numeric_columns(dataset, targets, values)
  }

  /// Append a rectangular set of finite DOUBLE/NULL columns in one publication.
  /// Transformations may have more columns than a prediction summary.
  pub fn add_numeric_columns(
    &mut self,
    dataset: &DatasetInfo,
    targets: &[&str],
    values: &[&[Option<f64>]],
  ) -> Result<DatasetInfo, DataError> {
    let rows = usize::try_from(dataset.row_count).map_err(|_| DataError)?;
    if targets.is_empty()
      || targets.len() != values.len()
      || targets.iter().enumerate().any(|(i, name)| {
        name.is_empty()
          || targets[..i]
            .iter()
            .any(|prior| name.eq_ignore_ascii_case(prior))
          || dataset
            .columns
            .iter()
            .any(|col| name.eq_ignore_ascii_case(&col.name))
      })
      || values
        .iter()
        .any(|col| col.len() != rows || col.iter().flatten().any(|v| !v.is_finite()))
      || self.table_row_count(ACTIVE_TABLE)? != dataset.row_count
    {
      return Err(DataError);
    }
    let ddl = (0..targets.len())
      .map(|i| format!("v{i} DOUBLE"))
      .collect::<Vec<_>>()
      .join(", ");
    let projection = targets
      .iter()
      .enumerate()
      .map(|(i, name)| format!("predictions.v{i} AS {}", quote_identifier(name)))
      .collect::<Vec<_>>()
      .join(", ");
    self.drop_staging();
    let result = (|| {
      self
        .connection
        .execute_batch(&format!(
          "DROP TABLE IF EXISTS {PREDICTIONS_TABLE}; CREATE TEMP TABLE {PREDICTIONS_TABLE}({ddl})"
        ))
        .map_err(|_| DataError)?;
      {
        let mut appender = self
          .connection
          .appender(PREDICTIONS_TABLE)
          .map_err(|_| DataError)?;
        for row in 0..rows {
          appender
            .append_row(duckdb::appender_params_from_iter(
              values.iter().map(|col| col[row]),
            ))
            .map_err(|_| DataError)?;
        }
        appender.flush().map_err(|_| DataError)?;
      }
      self
        .connection
        .execute_batch(&format!(
          "CREATE TEMP TABLE {STAGING_TABLE} AS SELECT source.*, {projection} FROM {ACTIVE_TABLE} AS source POSITIONAL JOIN {PREDICTIONS_TABLE} AS predictions"
        ))
        .map_err(|_| DataError)?;
      let columns = self.staged_columns()?;
      let expected_names = dataset
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .chain(targets.iter().copied());
      if columns
        .iter()
        .map(|column| column.name.as_str())
        .ne(expected_names)
        || columns.len() < targets.len()
        || columns[columns.len() - targets.len()..]
          .iter()
          .any(|column| column.data_type != "DOUBLE")
      {
        return Err(DataError);
      }
      let row_count = self.staged_row_count()?;
      if row_count != dataset.row_count {
        return Err(DataError);
      }
      self.publish_staging()?;
      Ok(DatasetInfo {
        source: dataset.source.clone(),
        row_count,
        columns,
        execution_mode: dataset.execution_mode,
        lazy_engine: dataset.lazy_engine,
      })
    })();
    let _ = self
      .connection
      .execute_batch(&format!("DROP TABLE IF EXISTS {PREDICTIONS_TABLE}"));
    if result.is_err() {
      self.drop_staging();
    }
    result
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  fn metadata(backend: &DuckDbBackend) -> DatasetInfo {
    DatasetInfo {
      source: "input.csv".into(),
      row_count: backend.table_row_count(ACTIVE_TABLE).unwrap(),
      columns: backend.table_columns(ACTIVE_TABLE).unwrap(),
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    }
  }
  #[test]
  fn typed_positional_predictions_preserve_wide_ids_order_nulls_and_atomic_refusals() {
    let mut backend = DuckDbBackend::new().unwrap();
    backend.connection.execute_batch(&format!("CREATE TEMP TABLE {ACTIVE_TABLE}(id UBIGINT, label VARCHAR, x DECIMAL(12,2)); INSERT INTO {ACTIVE_TABLE} VALUES (18446744073709551614,'b',1.20),(9223372036854775809,NULL,2.30),(4,'a',NULL)")).unwrap();
    let dataset = metadata(&backend);
    let original = backend
      .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
      .unwrap();
    for (target, values) in [
      ("x", vec![Some(1.0); 3]),
      // A case-insensitive DuckDB collision must fail before publication.
      ("X", vec![Some(1.0); 3]),
      ("bad", vec![Some(1.0)]),
      ("bad", vec![Some(f64::INFINITY); 3]),
      ("bad", vec![Some(f64::NAN); 3]),
    ] {
      assert!(
        backend
          .add_numeric_prediction_column(&dataset, target, &values)
          .is_err()
      );
      assert_eq!(
        backend
          .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
          .unwrap(),
        original
      );
      assert_eq!(backend.query_i64(&format!("SELECT COUNT(*) FROM duckdb_tables() WHERE table_name IN ('{PREDICTIONS_TABLE}', '{STAGING_TABLE}')")).unwrap(), 0);
    }
    for count in [2, 4] {
      let mut stale = dataset.clone();
      stale.row_count = count;
      assert!(
        backend
          .add_numeric_prediction_column(&stale, "bad", &vec![Some(1.0); count as usize])
          .is_err()
      );
      assert_eq!(
        backend
          .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
          .unwrap(),
        original
      );
    }
    let next = backend
      .add_numeric_prediction_column(&dataset, "fitted \" value", &[Some(1.0), None, Some(-2.0)])
      .unwrap();
    assert_eq!(&next.columns[..3], dataset.columns);
    assert_eq!(next.columns[3].data_type, "DOUBLE");
    assert_eq!(next.source, dataset.source);
    assert_eq!(next.row_count, 3);
    let (_, rows) = backend
      .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
      .unwrap();
    for (i, row) in rows.iter().enumerate() {
      assert_eq!(&row[..3], original.1[i]);
    }
    assert_eq!(rows[0][3], CellValue::Float(1.0));
    assert_eq!(rows[1][3], CellValue::Null);
    assert_eq!(rows[2][3], CellValue::Float(-2.0));
    let helpers: i64 = backend
      .connection
      .query_row(
        "SELECT COUNT(*) FROM duckdb_tables() WHERE table_name = ?",
        [PREDICTIONS_TABLE],
        |r| r.get(0),
      )
      .unwrap();
    assert_eq!(helpers, 0);
    backend
      .connection
      .execute_batch(&format!("DELETE FROM {ACTIVE_TABLE}"))
      .unwrap();
    let empty = metadata(&backend);
    let next = backend
      .add_numeric_prediction_column(&empty, "empty", &[])
      .unwrap();
    assert_eq!(next.row_count, 0);
    assert_eq!(next.columns.last().unwrap().data_type, "DOUBLE");
  }

  #[test]
  fn simultaneous_summaries_validate_all_columns_before_publication() {
    let mut db = DuckDbBackend::new().unwrap();
    db.connection
      .execute_batch(&format!(
        "CREATE TEMP TABLE {ACTIVE_TABLE} AS SELECT 11 AS id"
      ))
      .unwrap();
    let data = metadata(&db);
    let x: &[Option<f64>] = &[Some(1.)];
    let y: &[Option<f64>] = &[None];
    let z: &[Option<f64>] = &[Some(2.)];
    let names = ["p", "lo", "hi", "p std"];
    for (targets, values) in [
      (vec![], vec![]),
      (names.to_vec(), vec![x, x, y]),
      (vec!["p", "lo", "hi", "ID"], vec![x, y, z, z]),
      (names.to_vec(), vec![x, y, z, &[Some(f64::NAN)]]),
      (vec!["p", "lo", "hi", "std", "v"], vec![x, x, x, x, x]),
    ] {
      assert!(
        db.add_numeric_prediction_columns(&data, &targets, &values)
          .is_err()
      );
      assert_eq!(metadata(&db), data);
    }
    let next = db
      .add_numeric_prediction_columns(&data, &names, &[x, y, z, x])
      .unwrap();
    assert_eq!(next.columns.len(), 5);
    assert_eq!(
      db.run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
        .unwrap()
        .1,
      vec![vec![
        CellValue::SignedInteger(11),
        CellValue::Float(1.),
        CellValue::Null,
        CellValue::Float(2.),
        CellValue::Float(1.),
      ]]
    );
  }

  #[test]
  fn generated_columns_can_be_wider_than_a_prediction_but_publish_only_complete_rows() {
    let mut db = DuckDbBackend::new().unwrap();
    db.connection
      .execute_batch(&format!(
        "CREATE TEMP TABLE {ACTIVE_TABLE}(id BIGINT); INSERT INTO {ACTIVE_TABLE} VALUES (8),(1)"
      ))
      .unwrap();
    let data = metadata(&db);
    let targets = ["x1", "x2", "x3", "x4", "x5", "x6"];
    let values: &[Option<f64>] = &[Some(7.), None];
    for last in [&values[..1], &[Some(0.), Some(f64::INFINITY)][..]] {
      let mut partial = [values; 6];
      partial[5] = last;
      assert!(db.add_numeric_columns(&data, &targets, &partial).is_err());
      assert_eq!(metadata(&db), data);
    }
    let mut names = targets;
    names[5] = "X1";
    assert!(db.add_numeric_columns(&data, &names, &[values; 6]).is_err());
    assert_eq!(metadata(&db), data);
    let next = db
      .add_numeric_columns(&data, &targets, &[values; 6])
      .unwrap();
    assert_eq!(next.columns.len(), 7);
    let rows = db
      .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
      .unwrap()
      .1;
    assert_eq!(rows[0][0], CellValue::SignedInteger(8));
    assert_eq!(rows[0][1..], vec![CellValue::Float(7.); 6]);
    assert_eq!(rows[1][0], CellValue::SignedInteger(1));
    assert_eq!(rows[1][1..], vec![CellValue::Null; 6]);
  }

  #[test]
  fn interval_columns_publish_together_and_preserve_order_and_nulls() {
    let mut backend = DuckDbBackend::new().unwrap();
    backend
      .connection
      .execute_batch(&format!(
        "CREATE TEMP TABLE {ACTIVE_TABLE}(id UBIGINT, x DOUBLE); INSERT INTO {ACTIVE_TABLE} VALUES (9,1.0),(3,NULL),(7,2.0)"
      ))
      .unwrap();
    let dataset = metadata(&backend);
    let original = backend
      .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
      .unwrap();
    let mut stale = dataset.clone();
    stale.row_count += 1;
    for (target, lower, upper, estimates, lowers, uppers, metadata) in [
      (
        "x",
        "lower",
        "upper",
        vec![Some(1.0); 3],
        vec![Some(0.5); 3],
        vec![Some(1.5); 3],
        dataset.clone(),
      ),
      (
        "p",
        "P",
        "p_upper",
        vec![Some(1.0); 3],
        vec![Some(0.5); 3],
        vec![Some(1.5); 3],
        dataset.clone(),
      ),
      (
        "p",
        "p_lower",
        "p_upper",
        vec![Some(1.0); 3],
        vec![Some(0.5); 3],
        vec![Some(1.5); 3],
        stale.clone(),
      ),
      (
        "p",
        "p_lower",
        "p_upper",
        vec![Some(1.0); 3],
        vec![Some(f64::INFINITY); 3],
        vec![Some(1.5); 3],
        dataset.clone(),
      ),
    ] {
      assert!(
        backend
          .add_numeric_prediction_interval_columns(
            &metadata,
            [target, lower, upper],
            [&estimates, &lowers, &uppers],
          )
          .is_err()
      );
      assert_eq!(
        backend
          .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
          .unwrap(),
        original
      );
    }
    let added = backend
      .add_numeric_prediction_interval_columns(
        &dataset,
        ["p", "p_lower", "p_upper"],
        [
          &[Some(0.7), None, Some(0.9)],
          &[Some(0.4), None, Some(0.8)],
          &[Some(0.9), None, Some(0.95)],
        ],
      )
      .unwrap();
    assert_eq!(added.row_count, 3);
    assert_eq!(
      added
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<Vec<_>>(),
      ["id", "x", "p", "p_lower", "p_upper"]
    );
    let (columns, rows) = backend
      .run_sql(&format!("SELECT * FROM {ACTIVE_TABLE}"))
      .unwrap();
    assert_eq!(columns, ["id", "x", "p", "p_lower", "p_upper"]);
    assert_eq!(
      rows,
      vec![
        vec![
          CellValue::UnsignedInteger(9),
          CellValue::Float(1.0),
          CellValue::Float(0.7),
          CellValue::Float(0.4),
          CellValue::Float(0.9),
        ],
        vec![
          CellValue::UnsignedInteger(3),
          CellValue::Null,
          CellValue::Null,
          CellValue::Null,
          CellValue::Null,
        ],
        vec![
          CellValue::UnsignedInteger(7),
          CellValue::Float(2.0),
          CellValue::Float(0.9),
          CellValue::Float(0.8),
          CellValue::Float(0.95),
        ],
      ]
    );
  }
}
