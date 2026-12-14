//! Gaussian probabilities for binary predictions and quantiles for SQL simulation.
//!
//! DuckDB ships its own built-in normal CDF, but the capability contract for
//! binary results requires probabilities to come from the same validated
//! function the estimators use — `tabdat_stats::normal_cdf`, checked against
//! R to machine precision, mapping extreme tails exactly onto 0/1, and
//! keeping `p + q` exactly one through complementary half-tails. The
//! `tabdat_gauss_phi(double) -> double` scalar function delegates every call
//! to that function, so a `predict` probability column agrees bit-for-bit
//! with the fitted probabilities under the same linear index.
//!
//! The arrow-scalar path is chosen over the data-chunk path because pointer
//! access to DuckDB vectors needs `unsafe`, while arrow's typed arrays are
//! safe; `duckdb`'s re-exported arrow keeps the version aligned.

use std::error::Error;
use std::sync::Arc;

use duckdb::arrow::array::{Array, Float64Array, RecordBatch};
use duckdb::arrow::datatypes::DataType;
use duckdb::vscalar::arrow::{ArrowFunctionSignature, VArrowScalar};

/// The standard normal CDF exposed to DuckDB as `tabdat_gauss_phi`.
pub struct GaussPhi;

impl VArrowScalar for GaussPhi {
  type State = ();

  /// Per chunk: read the double-precision values (validity rides along;
  /// null maps to null) and emit `normal_cdf` for the rest.
  fn invoke(_: &Self::State, input: RecordBatch) -> Result<Arc<dyn Array>, Box<dyn Error>> {
    let Some(values) = input.column(0).as_any().downcast_ref::<Float64Array>() else {
      return Err("tabdat_gauss_phi requires a double precision argument".into());
    };
    let phi = values
      .iter()
      .map(|value| value.map(tabdat_stats::normal_cdf));
    Ok(Arc::new(Float64Array::from_iter(phi)) as Arc<dyn Array>)
  }

  fn signatures() -> Vec<ArrowFunctionSignature> {
    vec![ArrowFunctionSignature::exact(
      vec![DataType::Float64],
      DataType::Float64,
    )]
  }
}

/// Standard normal quantiles for SQL simulation designs.
pub struct GaussQuantile;

fn quantile(p: f64) -> Option<f64> {
  if !(f64::MIN_POSITIVE..1.0).contains(&p) {
    return None;
  }
  // Reflect the smaller tail before inversion. Bisection on a CDF very
  // close to one would lose precision from rounding large probabilities.
  let q = if p == 0.5 {
    0.0
  } else if p > 0.5 {
    -tabdat_stats::normal_quantile(1.0 - p)
  } else {
    tabdat_stats::normal_quantile(p)
  };
  q.is_finite().then_some(q)
}

impl VArrowScalar for GaussQuantile {
  type State = ();

  fn invoke(_: &Self::State, input: RecordBatch) -> Result<Arc<dyn Array>, Box<dyn Error>> {
    let values = input
      .columns()
      .first()
      .and_then(|column| column.as_any().downcast_ref::<Float64Array>())
      .ok_or("tabdat_gauss_quantile requires a double precision argument")?;
    let output = values.iter().map(|p| p.and_then(quantile));
    Ok(Arc::new(Float64Array::from_iter(output)))
  }

  fn signatures() -> Vec<ArrowFunctionSignature> {
    GaussPhi::signatures()
  }
}

#[cfg(test)]
mod tests {
  use duckdb::Connection;

  use super::{GaussPhi, GaussQuantile};

  fn registered() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .register_scalar_function::<GaussPhi>("tabdat_gauss_phi")
      .unwrap();
    connection
      .register_scalar_function::<GaussQuantile>("tabdat_gauss_quantile")
      .unwrap();
    connection
  }

  #[test]
  fn gaussian_quantiles_match_r_in_both_tails_and_at_the_median() {
    let connection = registered();
    // R 4.6.2 qnorm(p) rounded to the nearest representable Rust literal.
    let mut statement = connection
      .prepare("SELECT tabdat_gauss_quantile(?::DOUBLE)")
      .unwrap();
    for (p, expected) in [
      (f64::MIN_POSITIVE, -37.51937934714449),
      (1e-200, -30.20559417957964),
      (1e-100, -21.273453560965322),
      (2_f64.powi(-32), -6.230260137989042),
      (0.025, -1.9599639845400538),
      (0.125, -1.150349380376008),
      (0.5, 0.0),
      (0.9, 1.2815515655446006),
      (1.0 - 2_f64.powi(-32), 6.230260137989042),
      (1.0 - 2_f64.powi(-53), 8.209536151601386),
    ] {
      let actual: f64 = statement.query_row([p], |r| r.get(0)).unwrap();
      assert!(
        (actual - expected).abs() < 5e-13,
        "p={p} actual={actual} expected={expected}"
      );
      if p == 0.5 {
        assert_eq!(actual, 0.0);
      }
    }
    for p in [
      None,
      Some(f64::NAN),
      Some(-1.0),
      Some(f64::NEG_INFINITY),
      Some(0.0),
      Some(f64::MIN_POSITIVE / 2.0),
      Some(1.0),
      Some(1.05),
      Some(f64::INFINITY),
    ] {
      let actual: Option<f64> = statement.query_row([p], |r| r.get(0)).unwrap();
      assert_eq!(actual, None, "p={p:?}");
    }
  }

  #[test]
  fn gaussian_quantile_validity_and_order_survive_chunk_boundaries() {
    for _ in 0..2 {
      let conn = registered();
      let mismatch:i64=conn.query_row(
        "WITH input AS (SELECT i, CASE WHEN i%3=0 THEN NULL ELSE i/6002.0 END p FROM range(1, 6002) t(i)),
          q AS (SELECT i, p, tabdat_gauss_quantile(p) AS z FROM input)
          SELECT count(*) FROM q WHERE (z IS NULL) != (i%3=0) OR abs(tabdat_gauss_phi(z)-p)>2e-14",
        [],|r|r.get(0)
      ).unwrap();
      assert_eq!(mismatch, 0);
    }
  }

  #[test]
  fn delegates_bit_for_bit_to_the_validated_engine_function() {
    let connection = registered();
    // 6001 rows cross several default-sized chunks, forcing multi-chunk
    // invocation; every value must match the engine function exactly, and
    // complementary tails must sum to exactly one (the probit convention).
    let mut statement = connection
      .prepare(
        "SELECT tabdat_gauss_phi(x), tabdat_gauss_phi(-x)
         FROM range(-3000, 3001) t(x)",
      )
      .unwrap();
    let mut index = -3000_i64;
    statement
      .query_map([], |row| {
        let p: f64 = row.get(0)?;
        let q: f64 = row.get(1)?;
        let x = index as f64;
        index += 1;
        assert_eq!(p, tabdat_stats::normal_cdf(x));
        assert_eq!(p + q, 1.0);
        Ok(())
      })
      .unwrap()
      .for_each(|row| row.unwrap());
    assert_eq!(index, 3001);
  }

  #[test]
  fn saturation_null_and_integer_coercion_follow_the_contracts() {
    let connection = registered();
    let mut statement = connection
      .prepare(
        "SELECT tabdat_gauss_phi(1e6), tabdat_gauss_phi(-1e6),
              tabdat_gauss_phi(NULL::DOUBLE) IS NULL,
              tabdat_gauss_phi(2::INTEGER) = tabdat_gauss_phi(2.0::DOUBLE)",
      )
      .unwrap();
    let row = statement
      .query_row([], |row| {
        Ok((
          row.get::<_, f64>(0)?,
          row.get::<_, f64>(1)?,
          row.get::<_, bool>(2)?,
          row.get::<_, bool>(3)?,
        ))
      })
      .unwrap();
    assert_eq!(row.0, 1.0);
    assert_eq!(row.1, 0.0);
    assert!(row.2);
    assert!(row.3);
  }
}
