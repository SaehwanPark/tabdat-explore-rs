//! One row per primary coefficient in a requested comparison.
//! Append values as data. Neither fit-time identifiers nor labels enter SQL.

use crate::*;

const COLUMNS: &[(&str, &str)] = &[
  ("model_index", "BIGINT"),
  ("model", "VARCHAR"),
  ("estimator", "VARCHAR"),
  ("outcome", "VARCHAR"),
  ("covariance", "VARCHAR"),
  ("reference_distribution", "VARCHAR"),
  ("cluster_variable", "VARCHAR"),
  ("cluster_count", "BIGINT"),
  ("observation_count", "BIGINT"),
  ("inference_df", "BIGINT"),
  ("residual_df", "BIGINT"),
  ("coefficient_index", "BIGINT"),
  ("term", "VARCHAR"),
  ("estimate", "DOUBLE"),
  ("standard_error", "DOUBLE"),
  ("statistic", "DOUBLE"),
  ("p_value", "DOUBLE"),
  ("ss_basis", "VARCHAR"),
  ("ss_count", "BIGINT"),
  ("r_squared", "DOUBLE"),
  ("root_mse", "DOUBLE"),
  ("total_ss", "DOUBLE"),
  ("residual_ss", "DOUBLE"),
];

fn count(n: usize) -> Result<i64, DataError> {
  i64::try_from(n).map_err(|_| DataError)
}

fn finite(value: Option<f64>) -> Option<f64> {
  value.filter(|x| x.is_finite())
}

impl DuckDbBackend {
  /// Create a fresh inactive table. Failure, including a later malformed
  /// coefficient or a name conflict, leaves no partial output.
  pub fn create_estimate_table(
    &mut self,
    name: &str,
    models: &[EstimateSnapshot],
  ) -> Result<DatasetInfo, DataError> {
    if models.is_empty() || models.len() > MAX_COMPARISON_MODELS {
      return Err(DataError);
    }
    let ddl = COLUMNS
      .iter()
      .map(|(key, ty)| format!("{} {ty}", quote_identifier(key)))
      .collect::<Vec<_>>()
      .join(", ");
    let table = named_table_identifier(name);
    let tx = self.connection.transaction().map_err(|_| DataError)?;
    tx.execute_batch(&format!("CREATE TEMP TABLE {table} ({ddl})"))
      .map_err(|_| DataError)?;
    let mut row_count = 0;
    {
      let mut appender = tx.appender(&table).map_err(|_| DataError)?;
      for (i, m) in models.iter().enumerate() {
        if m.coefficients.is_empty() || m.coefficients.len() > MAX_COMPARISON_TERMS {
          return Err(DataError);
        }
        // Between stores retained person-years separately from the means.
        // Never substitute raw outcome variation for the within denominator.
        let n = count(m.observation_count)?;
        let (basis, rows, r2, rmse, total, residual) = match m.linear_panel_statistics {
          Some(LinearPanelStatistics::Between {
            fit_count,
            r_squared,
            root_mse,
            total_sum_of_squares,
            residual_sum_of_squares,
          }) => (
            Some("between"),
            Some(count(fit_count)?),
            r_squared,
            Some(root_mse),
            Some(total_sum_of_squares),
            Some(residual_sum_of_squares),
          ),
          Some(LinearPanelStatistics::Within {
            r_squared,
            root_mse,
            total_sum_of_squares,
            residual_sum_of_squares,
          }) => (
            Some("within"),
            Some(n),
            r_squared,
            Some(root_mse),
            Some(total_sum_of_squares),
            Some(residual_sum_of_squares),
          ),
          _ => {
            let sums = m.linear_sums_of_squares;
            (
              sums.map(|_| "linear"),
              sums.map(|_| n),
              m.r_squared,
              m.root_mse,
              sums.map(|s| s.total),
              sums.map(|s| s.residual),
            )
          }
        };
        for (j, c) in m.coefficients.iter().enumerate() {
          if !c.value.is_finite() {
            return Err(DataError);
          }
          appender
            .append_row(params![
              count(i)?,
              &m.name,
              &m.estimator,
              &m.outcome,
              &m.covariance,
              &m.reference_distribution,
              &m.cluster_variable,
              m.cluster_count.map(count).transpose()?,
              n,
              m.inference_degrees_of_freedom.map(count).transpose()?,
              m.df_residual.map(count).transpose()?,
              count(j)?,
              &c.name,
              c.value,
              finite(c.standard_error),
              finite(c.statistic),
              finite(c.p_value),
              basis,
              rows,
              finite(r2),
              finite(rmse),
              finite(total),
              finite(residual)
            ])
            .map_err(|_| DataError)?;
          row_count += 1;
        }
      }
      appender.flush().map_err(|_| DataError)?;
    }
    tx.commit().map_err(|_| DataError)?;
    Ok(DatasetInfo {
      source: PathBuf::from(name),
      row_count,
      columns: COLUMNS
        .iter()
        .map(|&(name, data_type)| ColumnInfo {
          name: name.into(),
          data_type: data_type.into(),
        })
        .collect(),
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    })
  }
}
