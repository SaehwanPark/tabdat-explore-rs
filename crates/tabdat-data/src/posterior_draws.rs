use crate::*;

const DRAWS_TABLE: &str = "__tabdat_posterior_draws";

impl DuckDbBackend {
  /// Write to a fresh private path supplied by the I/O adapter. Values are
  /// indexed by the original row, then by chain and retained iteration.
  pub fn stage_posterior_draws(
    &mut self,
    path: &Path,
    chains: usize,
    draws: usize,
    rows: &[(usize, Vec<f64>)],
  ) -> Result<(), DataError> {
    let width = chains.checked_mul(draws).ok_or(DataError)?;
    if width == 0
      || width > 40_000
      || rows.windows(2).any(|w| w[0].0 >= w[1].0)
      || rows.iter().any(|(index, row)| {
        i64::try_from(*index).is_err() || row.len() != width || row.iter().any(|v| !v.is_finite())
      })
    {
      return Err(DataError);
    }
    let path = path.to_str().ok_or(DataError)?;
    let transaction = self.connection.transaction().map_err(|_| DataError)?;
    transaction.execute_batch(&format!(
      "CREATE TEMP TABLE {DRAWS_TABLE} (observation_index BIGINT, chain BIGINT, draw BIGINT, value DOUBLE)"
    )).map_err(|_| DataError)?;
    {
      let mut appender = transaction.appender(DRAWS_TABLE).map_err(|_| DataError)?;
      for k in 0..width {
        let chain = (k / draws) as i64;
        let draw = (k % draws) as i64;
        for (index, values) in rows {
          appender
            .append_row(params![*index as i64, chain, draw, values[k]])
            .map_err(|_| DataError)?;
        }
      }
      appender.flush().map_err(|_| DataError)?;
    }
    transaction.execute(
      &format!("COPY (SELECT * FROM {DRAWS_TABLE} ORDER BY chain, draw, observation_index) TO ? (FORMAT PARQUET)"),
      [path],
    ).map_err(|_| DataError)?;
    // COPY has materialized the output. Keep the staging table transaction-local.
    transaction.rollback().map_err(|_| DataError)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn malformed_predictive_draws_never_create_staging_tables_or_files() {
    let mut db = DuckDbBackend::new().unwrap();
    let path = std::env::temp_dir().join(format!(
      "tabdat-invalid-pred-{}.parquet",
      std::process::id()
    ));
    assert!(!path.exists());
    for rows in [
      vec![(0, vec![1.])],
      vec![(2, vec![1., f64::INFINITY])],
      vec![(1, vec![1., 2.]), (1, vec![1., 2.])],
    ] {
      assert!(db.stage_posterior_draws(&path, 1, 2, &rows).is_err());
      assert!(!path.exists());
      assert!(db.run_sql(&format!("SELECT * FROM {DRAWS_TABLE}")).is_err());
    }
  }
}
