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
      || width > 100_000
      || rows.len() > 2_000_000 / width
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
  fn long_system_chains_preserve_iteration_keys_and_values() {
    let mut db = DuckDbBackend::new().unwrap();
    let path =
      std::env::temp_dir().join(format!("tabdat-long-pred-{}.parquet", std::process::id()));
    assert!(!path.exists());
    assert!(db.stage_posterior_draws(&path, 1, 100_001, &[]).is_err());
    assert!(db.stage_posterior_draws(&path, usize::MAX, 2, &[]).is_err());
    let values = (0..100_000).map(|i| i as f64 / 4.).collect::<Vec<_>>();
    db.stage_posterior_draws(&path, 2, 50_000, &[(7, values)])
      .unwrap();
    let count:i64=db.connection.query_row(
      "SELECT count(*) FROM read_parquet(?) WHERE observation_index=7 AND value*4 = chain*50000+draw AND draw BETWEEN 0 AND 49999 AND chain IN (0,1)",
      [path.to_str().unwrap()],|row|row.get(0)).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(count, 100_000);
    assert!(db.run_sql(&format!("SELECT * FROM {DRAWS_TABLE}")).is_err());
  }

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
