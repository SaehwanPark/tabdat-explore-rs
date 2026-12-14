//! Declared keys remain in DuckDB's native comparison domain. Do not
//! materialize wide DECIMAL or integer identifiers as floating-point values.

use crate::*;

impl DuckDbBackend {
  pub fn panel_summary(
    &self,
    dataset: &DatasetInfo,
    keys: &PanelMetadata,
  ) -> Result<PanelStructureSummary, RuntimeError> {
    self.check_panel(ACTIVE_TABLE, dataset, keys)
  }

  fn check_panel(
    &self,
    relation: &str,
    dataset: &DatasetInfo,
    keys: &PanelMetadata,
  ) -> Result<PanelStructureSummary, RuntimeError> {
    let mut invalid = Vec::new();
    for key in [keys.id_variable(), keys.time_variable()] {
      let Some(column) = dataset.columns.iter().find(|c| c.name == key) else {
        return Err(RuntimeError::PanelFailed(format!(
          "unknown variable: {key}"
        )));
      };
      let quoted = quote_identifier(key);
      let check = if is_numeric_data_type(&column.data_type) {
        format!("{quoted} IS NULL OR NOT isfinite(CAST({quoted} AS DOUBLE))")
      } else {
        format!("{quoted} IS NULL")
      };
      invalid.push(check);
    }
    let id = quote_identifier(keys.id_variable());
    let time = quote_identifier(keys.time_variable());
    let invalid = invalid.join(" OR ");
    // Query native keys together. The aggregate on an empty input has zero
    // entities and both min and max are defined as zero for panel reporting.
    let sql = format!(
      "WITH per_id AS (
       SELECT count(*) AS n FROM {relation} GROUP BY {id}
     )
     SELECT count(*), count(DISTINCT {id}), count(DISTINCT {time}),
            (SELECT coalesce(min(n),0) FROM per_id),
            (SELECT coalesce(max(n),0) FROM per_id),
            count(*) FILTER (WHERE {invalid}) > 0,
            count(*) <> count(DISTINCT ({id},{time}))
       FROM {relation}"
    );
    let (summary, missing, duplicates) = self
      .connection
      .query_row(&sql, [], |row| {
        Ok((
          PanelStructureSummary {
            observation_count: row.get::<_, i64>(0)? as u64,
            entity_count: row.get::<_, i64>(1)? as u64,
            time_count: row.get::<_, i64>(2)? as u64,
            min_observations_per_entity: row.get::<_, i64>(3)? as u64,
            max_observations_per_entity: row.get::<_, i64>(4)? as u64,
          },
          row.get::<_, bool>(5)?,
          row.get::<_, bool>(6)?,
        ))
      })
      .map_err(|_| RuntimeError::PanelFailed("could not inspect key pairs".into()))?;
    if missing {
      return Err(RuntimeError::PanelFailed(
        "panel variables cannot contain missing or nonfinite values".into(),
      ));
    }
    if duplicates {
      return Err(RuntimeError::PanelFailed(
        "panel id/time pairs must be unique".into(),
      ));
    }
    Ok(summary)
  }

  /// Validate the actual transformed values before either relation changes.
  pub(super) fn publish_checked(
    &mut self,
    dataset: DatasetInfo,
    keys: Option<&PanelMetadata>,
    failure: RuntimeError,
  ) -> Result<DatasetInfo, RuntimeError> {
    if let Some(keys) = keys
      && let Err(error) = self.check_panel(STAGING_TABLE, &dataset, keys)
    {
      self.drop_staging();
      return Err(error);
    }
    if self.publish_staging().is_err() {
      self.drop_staging();
      return Err(failure);
    }
    Ok(dataset)
  }

  pub fn xtdata(
    &mut self,
    dataset: &DatasetInfo,
    keys: &PanelMetadata,
    variables: &[String],
    transform: XtDataTransform,
  ) -> Result<DatasetInfo, RuntimeError> {
    let mut order = "__tabdat_xtdata_order".to_owned();
    let mut used: HashSet<_> = dataset
      .columns
      .iter()
      .map(|c| c.name.to_ascii_lowercase())
      .collect();
    let mut derived = Vec::new();
    let mut targets = Vec::new();
    let id = quote_identifier(keys.id_variable());
    for variable in variables {
      let Some(column) = dataset.columns.iter().find(|c| c.name == *variable) else {
        return Err(RuntimeError::XtDataFailed(format!(
          "unknown variable: {variable}"
        )));
      };
      if !is_numeric_data_type(&column.data_type) {
        return Err(RuntimeError::XtDataFailed(format!(
          "numeric variable required: {variable}"
        )));
      }
      let target = format!("{}_{}", variable, transform.suffix());
      if !used.insert(target.to_ascii_lowercase()) {
        return Err(RuntimeError::XtDataFailed(format!(
          "target already exists: {target}"
        )));
      }
      let value = format!("CAST({} AS DOUBLE)", quote_identifier(variable));
      let mean = format!("avg({value}) OVER (PARTITION BY {id})");
      let expr = match transform {
        XtDataTransform::Within => format!("{value} - {mean}"),
        XtDataTransform::Between => mean,
      };
      derived.push(format!("{expr} AS {}", quote_identifier(&target)));
      targets.push(target);
    }
    if derived.is_empty() {
      return Err(RuntimeError::XtDataFailed(
        "at least one numeric variable required".into(),
      ));
    }
    while used.contains(&order) {
      order.push('_');
    }
    // Window partitions may reorder the input. Capture the physical ordinal
    // before partitioning and remove it after restoring the original order.
    let sql = format!(
      "CREATE TEMP TABLE {STAGING_TABLE} AS
      SELECT * EXCLUDE ({order}), {} FROM
        (SELECT row_number() OVER () AS {order}, * FROM {ACTIVE_TABLE}) AS src
      ORDER BY {order}",
      derived.join(", ")
    );
    self.drop_staging();
    let stage = (|| {
      self.connection.execute_batch(&sql).map_err(|_| DataError)?;
      let columns = self.staged_columns()?;
      let names = dataset.columns.iter().map(|c| &c.name).chain(&targets);
      if columns.iter().map(|c| &c.name).ne(names) || self.staged_row_count()? != dataset.row_count
      {
        return Err(DataError);
      }
      let invalid = targets
        .iter()
        .map(|v| format!("NOT isfinite({})", quote_identifier(v)))
        .collect::<Vec<_>>()
        .join(" OR ");
      let overflow = self
        .connection
        .query_row(
          &format!("SELECT count(*)>0 FROM {STAGING_TABLE} WHERE {invalid}"),
          [],
          |r| r.get::<_, bool>(0),
        )
        .map_err(|_| DataError)?;
      if overflow {
        return Err(DataError);
      }
      Ok(DatasetInfo {
        columns,
        ..dataset.clone()
      })
    })();
    let failure =
      || RuntimeError::XtDataFailed("transformation failed or produced a nonfinite value".into());
    match stage {
      Ok(next) => self.publish_checked(next, None, failure()),
      Err(DataError) => {
        self.drop_staging();
        Err(failure())
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn source() -> (DuckDbBackend, DatasetInfo, PanelMetadata) {
    let db = DuckDbBackend::new().unwrap();
    db.connection
      .execute_batch(&format!(
        "CREATE TEMP TABLE {ACTIVE_TABLE} AS
       SELECT i AS __tabdat_xtdata_order, CAST('9007199254740993.0'||g AS DECIMAL(38,2)) AS unit,
              yr,amount, CASE WHEN i=3 THEN 'Inf'::DOUBLE ELSE 0 END AS bad
       FROM (VALUES (1,1,2021,2),(2,2,2024,NULL),(3,1,2020,6),(4,2,2021,1)) AS v(i,g,yr,amount)"
      ))
      .unwrap();
    let info = DatasetInfo {
      source: "panel.csv".into(),
      row_count: 4,
      columns: db.table_columns(ACTIVE_TABLE).unwrap(),
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    (db, info, PanelMetadata::new("unit", "yr").unwrap())
  }

  #[test]
  fn panel_groups_exact_decimals_and_restores_order_for_both_transforms() {
    let (mut db, info, keys) = source();
    let summary = db.panel_summary(&info, &keys).unwrap();
    assert_eq!((summary.entity_count, summary.time_count), (2, 3));
    assert!(summary.is_balanced());
    let vars = ["amount".into()];
    let within = db
      .xtdata(&info, &keys, &vars, XtDataTransform::Within)
      .unwrap();
    let next = db
      .xtdata(&within, &keys, &vars, XtDataTransform::Between)
      .unwrap();
    assert_eq!(&next.columns[..5], info.columns);
    let (_, rows) = db
      .run_sql("SELECT __tabdat_xtdata_order,amount_within,amount_between FROM active")
      .unwrap();
    for (i, (actual, (w, b))) in rows
      .iter()
      .zip([(Some(-2.), 4.), (None, 1.), (Some(2.), 4.), (Some(0.), 1.)])
      .enumerate()
    {
      assert_eq!(
        actual,
        &[
          CellValue::SignedInteger((i + 1) as i128),
          w.map_or(CellValue::Null, CellValue::Float),
          CellValue::Float(b)
        ]
      );
    }
  }

  #[test]
  fn panel_rejects_invalid_staged_key_mutations_and_nonfinite_derived_values() {
    let (mut db, info, keys) = source();
    let query = "SELECT unit, yr, amount FROM active";
    let before = db.run_sql(query).unwrap();
    for expr in [AssertExpression::Null, AssertExpression::Number("2".into())] {
      let err = db
        .replace_column_checked(&info, "yr", "INTEGER", &expr, None, Some(&keys))
        .unwrap_err();
      assert!(matches!(err, RuntimeError::PanelFailed(_)));
    }
    let rule = RecodeRule {
      inputs: vec![RecodeInput::Value(RecodeValue::Number("2021".into()))],
      output: RecodeValue::Number("2020".into()),
    };
    assert!(matches!(
      db.recode_columns_checked(
        &info,
        &["yr".into()],
        &[rule],
        &RecodeTarget::Replace,
        Some(&keys)
      ),
      Err(RuntimeError::PanelFailed(_))
    ));
    assert!(
      db.xtdata(
        &info,
        &keys,
        &["amount".into(), "bad".into()],
        XtDataTransform::Within
      )
      .is_err()
    );
    assert_eq!(db.run_sql(query).unwrap(), before);
    assert_eq!(db.table_columns(ACTIVE_TABLE).unwrap(), info.columns);
    assert!(db.staged_columns().is_err());
    assert!(db.panel_summary(&info, &keys).is_ok());
  }
}
