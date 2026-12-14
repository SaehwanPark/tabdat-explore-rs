use crate::*;

impl DuckDbBackend {
  /// Both passes read the same active rows in physical order. Keep native
  /// values and the cursor inside this adapter.
  pub fn save_active_stata(
    &self,
    path: &Path,
    replace: bool,
    dataset: &DatasetInfo,
    labels: &LabelMetadata,
  ) -> Result<Vec<ColumnInfo>, RuntimeError> {
    tabdat_io::publish_stata(path, replace, dataset, labels, |visit| {
      let mut statement = self
        .connection
        .prepare(&format!("SELECT * FROM {ACTIVE_TABLE}"))
        .map_err(|e| e.to_string())?;
      let mut rows = statement.query([]).map_err(|e| e.to_string())?;
      let mut cells = Vec::with_capacity(dataset.columns.len());
      while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        cells.clear();
        for (i, column) in dataset.columns.iter().enumerate() {
          let value = row.get_ref(i).map_err(|e| e.to_string())?;
          cells.push(
            cell_value_from_ref(value)
              .map_err(|_| format!("cannot read {} as a supported scalar", column.name))?,
          );
        }
        visit(&cells)?;
      }
      Ok(())
    })
  }
}
