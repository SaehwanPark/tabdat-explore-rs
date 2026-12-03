use duckdb::appender_params_from_iter;
use tabdat_io::{StataInput, StataStorage};

use crate::*;

impl DuckDbBackend {
  pub(crate) fn load_eager_stata(
    &mut self,
    path: &Path,
  ) -> Result<(DatasetInfo, LabelMetadata), RuntimeError> {
    let fail = |message| RuntimeError::StataRead {
      path: path.to_owned(),
      message,
    };
    let mut input = StataInput::open(path).map_err(fail)?;
    let definitions = input
      .columns()
      .iter()
      .map(|column| {
        let declaration = match column.storage {
          StataStorage::Byte => "TINYINT",
          StataStorage::Short => "SMALLINT",
          StataStorage::Integer => "INTEGER",
          StataStorage::Float => "FLOAT",
          StataStorage::Double => "DOUBLE",
          StataStorage::Text => "VARCHAR",
        };
        format!("{} {declaration}", quote_identifier(&column.name))
      })
      .collect::<Vec<_>>()
      .join(", ");

    self.drop_staging();
    let result = (|| {
      self
        .connection
        .execute_batch(&format!(
          "CREATE TEMP TABLE {STAGING_TABLE} ({definitions})"
        ))
        .map_err(|error| fail(error.to_string()))?;
      {
        let mut appender = self
          .connection
          .appender(STAGING_TABLE)
          .map_err(|error| fail(error.to_string()))?;
        while let Some(row) = input.read_row().map_err(fail)? {
          let values = row
            .into_iter()
            .map(|cell| match cell {
              CellValue::Null => Ok(Value::Null),
              CellValue::SignedInteger(value) => i64::try_from(value)
                .map(Value::BigInt)
                .map_err(|_| fail("Stata integer exceeded the database range".into())),
              CellValue::Float(value) => Ok(Value::Double(value)),
              CellValue::Text(value) => Ok(Value::Text(value)),
              _ => Err(fail("unsupported Stata value".into())),
            })
            .collect::<Result<Vec<_>, _>>()?;
          appender
            .append_row(appender_params_from_iter(values))
            .map_err(|error| fail(error.to_string()))?;
        }
        appender.flush().map_err(|error| fail(error.to_string()))?;
      }
      let labels = input.finish().map_err(fail)?;
      let columns = self
        .staged_columns()
        .map_err(|_| fail("could not inspect the staged Stata columns".into()))?;
      let row_count = self
        .staged_row_count()
        .map_err(|_| fail("could not count the staged Stata rows".into()))?;
      self
        .publish_staging()
        .map_err(|_| fail("could not publish the staged Stata data".into()))?;
      Ok((
        DatasetInfo {
          source: path.to_owned(),
          row_count,
          columns,
          execution_mode: ExecutionMode::Eager,
          lazy_engine: None,
        },
        labels,
      ))
    })();
    if result.is_err() {
      self.drop_staging();
    }
    result
  }
}
