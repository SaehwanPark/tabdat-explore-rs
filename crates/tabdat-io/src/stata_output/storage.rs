//! Release 118 storage. Widen columns before encoding so ordinary numbers
//! cannot turn into reserved Stata missing values.
use dta::stata::{
  dta::{value::Value, variable_type::VariableType as Type},
  missing_value::MissingValue::System,
  stata_byte::StataByte,
  stata_double::StataDouble,
  stata_float::StataFloat,
  stata_int::StataInt,
  stata_long::StataLong,
};
use tabdat_domain::CellValue;

pub(super) const LONG: std::ops::RangeInclusive<i64> = -2_147_483_647..=2_147_483_620;

pub(super) fn initial(name: &str) -> Option<Type> {
  Some(match name {
    "BOOLEAN" | "TINYINT" => Type::Byte,
    "UTINYINT" | "SMALLINT" => Type::Int,
    "USMALLINT" | "INTEGER" | "UINTEGER" | "BIGINT" | "UBIGINT" | "HUGEINT" | "UHUGEINT" => {
      Type::Long
    }
    // Integer arithmetic in generate uses DuckDB DECIMAL(38,0).
    _ if name.starts_with("DECIMAL(") && name.ends_with(",0)") => Type::Long,
    "FLOAT" => Type::Float,
    "DOUBLE" => Type::Double,
    "VARCHAR" => Type::FixedString(1),
    _ => return None,
  })
}

pub(super) fn format_and_type(kind: Type) -> (String, &'static str) {
  match kind {
    Type::Byte => ("%8.0g".into(), "TINYINT"),
    Type::Int => ("%8.0g".into(), "SMALLINT"),
    Type::Long => ("%12.0g".into(), "INTEGER"),
    Type::Float => ("%9.0g".into(), "FLOAT"),
    Type::Double => ("%10.0g".into(), "DOUBLE"),
    Type::FixedString(width) => (format!("%{width}s"), "VARCHAR"),
    Type::LongString => unreachable!("fixed-width schema"),
  }
}

fn integer(kind: &mut Type, n: i64) -> Result<Value<'static>, &'static str> {
  if *kind == Type::Byte && !(-127..=100).contains(&n) {
    *kind = Type::Int;
  }
  if *kind == Type::Int && !(-32_767..=32_740).contains(&n) {
    *kind = Type::Long;
  }
  if *kind == Type::Long && !LONG.contains(&n) {
    *kind = Type::Double;
  }
  Ok(match kind {
    Type::Byte => Value::Byte(StataByte::Present(n as i8)),
    Type::Int => Value::Int(StataInt::Present(n as i16)),
    Type::Long => Value::Long(StataLong::Present(n as i32)),
    Type::Double if n.unsigned_abs() <= 1u64 << 53 => Value::Double(StataDouble::Present(n as f64)),
    Type::Double => return Err("integer outside the exact range ±2^53"),
    _ => return Err("inconsistent integer storage"),
  })
}

pub(super) fn encode<'a>(kind: &mut Type, cell: &'a CellValue) -> Result<Value<'a>, &'static str> {
  Ok(match cell {
    CellValue::Null => match kind {
      Type::Byte => Value::Byte(StataByte::Missing(System)),
      Type::Int => Value::Int(StataInt::Missing(System)),
      Type::Long => Value::Long(StataLong::Missing(System)),
      Type::Float => Value::Float(StataFloat::Missing(System)),
      Type::Double => Value::Double(StataDouble::Missing(System)),
      Type::FixedString(_) => Value::string(""),
      Type::LongString => return Err("unsupported long string"),
    },
    CellValue::Text(text) => {
      let Type::FixedString(width) = kind else {
        return Err("inconsistent string storage");
      };
      if text.is_empty() {
        return Err("an empty string would become missing in Stata");
      }
      if text.contains('\0') {
        return Err("embedded NUL in text");
      }
      if text.len() > 2045 {
        return Err("text exceeds 2,045 UTF-8 bytes");
      }
      *width = (*width).max(text.len() as u16);
      Value::string(text)
    }
    CellValue::Boolean(v) => integer(kind, i64::from(*v))?,
    CellValue::SignedInteger(n)
    | CellValue::Decimal {
      value: n, scale: 0, ..
    } => integer(
      kind,
      i64::try_from(*n).map_err(|_| "integer outside the exact range ±2^53")?,
    )?,
    CellValue::UnsignedInteger(n) => integer(
      kind,
      i64::try_from(*n).map_err(|_| "integer outside the exact range ±2^53")?,
    )?,
    CellValue::Float(n) => {
      if !n.is_finite() || n.abs() > f64::MAX / 2. {
        return Err("nonfinite or out-of-range Stata number");
      }
      if *kind == Type::Float && (n.abs() > f64::from(f32::MAX / 2.) || f64::from(*n as f32) != *n)
      {
        *kind = Type::Double;
      }
      match kind {
        Type::Float => Value::Float(StataFloat::Present(*n as f32)),
        Type::Double => Value::Double(StataDouble::Present(*n)),
        _ => return Err("inconsistent real storage"),
      }
    }
    _ => return Err("unsupported Stata scalar"),
  })
}
