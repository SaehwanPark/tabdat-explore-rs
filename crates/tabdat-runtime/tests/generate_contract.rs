use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use duckdb::Connection;
use tabdat_language::{Command, DataSource, ExecutionMode, parse_command};
use tabdat_runtime::{CellValue, ExecutionResult, RuntimeError, Session};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
  root: PathBuf,
  parquet: PathBuf,
}

impl Fixture {
  fn new() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after the Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-generate-{0}-{1}-{2}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir(&root).expect("fixture directory should be created");
    let parquet = root.join("patients.parquet");
    let connection = Connection::open_in_memory().expect("fixture connection should open");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        "COPY (SELECT * FROM (VALUES (30, 22.5, 'F', 100.0), (42, 25.0, 'M', 150.0), (54, 27.5, 'F', NULL)) AS patients(age, bmi, sex, cost)) TO ? (FORMAT PARQUET)",
        [&parquet_string],
      )
      .expect("fixture Parquet should be written");
    Self { root, parquet }
  }

  fn write_parquet(&self, name: &str, query: &str) -> PathBuf {
    let path = self.root.join(name);
    let connection = Connection::open_in_memory().expect("fixture connection should open");
    let parquet_string = path.to_string_lossy().into_owned();
    connection
      .execute(
        &format!("COPY ({query}) TO ? (FORMAT PARQUET)"),
        [&parquet_string],
      )
      .expect("fixture Parquet should be written");
    path
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.root);
  }
}

fn use_command(path: &Path) -> Command {
  Command::Use {
    source: DataSource::LocalPath(path.to_string_lossy().into_owned()),
    execution_mode: ExecutionMode::Eager,
    lazy_engine: None,
    delimiter: None,
    has_header: None,
  }
}

#[test]
fn generate_requires_an_active_dataset_without_initializing_a_backend() {
  let mut session = Session::new();

  assert_eq!(
    session
      .execute(parse_command("generate age2 = age + 1").unwrap())
      .unwrap_err(),
    RuntimeError::NoActiveDataset {
      command: "generate"
    }
  );
  assert!(session.active_dataset().is_none());
}

#[test]
fn parsed_generate_appends_numeric_column_and_preserves_rows() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  session
    .execute(use_command(&fixture.parquet))
    .expect("fixture should load");

  let result = session
    .execute(parse_command("generate age2 = age + 1").unwrap())
    .expect("numeric generate should execute");
  let ExecutionResult::Generate(generate) = result else {
    panic!("generate should return a Generate result");
  };
  assert_eq!(generate.dataset.source, fixture.parquet);
  assert_eq!(generate.dataset.row_count, 3);
  assert_eq!(
    generate
      .dataset
      .columns
      .iter()
      .map(|column| column.name.as_str())
      .collect::<Vec<_>>(),
    vec!["age", "bmi", "sex", "cost", "age2"]
  );
  assert_eq!(generate.dataset.execution_mode, ExecutionMode::Eager);
  assert_eq!(generate.dataset.lazy_engine, None);

  let preview = session
    .execute(parse_command("head 3").unwrap())
    .expect("generated relation should be previewable");
  let ExecutionResult::Head(preview) = preview else {
    panic!("head should return a Head result");
  };
  assert_eq!(
    preview.rows[0][4],
    CellValue::Decimal {
      width: 38,
      scale: 0,
      value: 31
    }
  );
  assert_eq!(
    preview.rows[1][4],
    CellValue::Decimal {
      width: 38,
      scale: 0,
      value: 43
    }
  );
  assert_eq!(
    preview.rows[2][4],
    CellValue::Decimal {
      width: 38,
      scale: 0,
      value: 55
    }
  );
}

#[test]
fn generate_numeric_comparisons_appends_zero_one_indicators_and_propagates_nulls() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  session
    .execute(use_command(&fixture.parquet))
    .expect("fixture should load");

  for command in [
    "generate equal = age == 42",
    "generate not_equal = age != 42",
    "generate less = age < 42",
    "generate less_equal = age <= 42",
    "generate greater = age > 42",
    "generate greater_equal = age >= 42",
    "generate positive_cost = cost > 100",
  ] {
    session
      .execute(parse_command(command).unwrap())
      .unwrap_or_else(|error| panic!("{command} should execute: {error:?}"));
  }

  let dataset = session.active_dataset().unwrap();
  assert_eq!(dataset.row_count, 3);
  for name in [
    "equal",
    "not_equal",
    "less",
    "less_equal",
    "greater",
    "greater_equal",
    "positive_cost",
  ] {
    let column = dataset
      .columns
      .iter()
      .find(|column| column.name == name)
      .unwrap();
    assert_eq!(column.data_type, "TINYINT");
  }

  let result = session
    .execute(parse_command("head 3").unwrap())
    .expect("indicator rows should be previewable");
  let ExecutionResult::Head(preview) = result else {
    panic!("head should return a Head result");
  };
  let indicators: [[i128; 6]; 3] = [[0, 1, 1, 1, 0, 0], [1, 0, 0, 1, 0, 1], [0, 1, 0, 0, 1, 1]];
  for (row, expected) in preview.rows.iter().zip(indicators) {
    for (column, value) in expected.into_iter().enumerate() {
      assert_eq!(row[column + 4], CellValue::SignedInteger(value));
    }
  }
  assert_eq!(preview.rows[0][10], CellValue::SignedInteger(0));
  assert_eq!(preview.rows[1][10], CellValue::SignedInteger(1));
  assert_eq!(preview.rows[2][10], CellValue::Null);
}

#[test]
fn generate_numeric_comparisons_turn_nonfinite_operands_into_null_indicators() {
  let fixture = Fixture::new();
  let nonfinite = fixture.write_parquet(
    "nonfinite.parquet",
    "SELECT CAST('NaN' AS DOUBLE) AS value UNION ALL SELECT 0.0 AS value UNION ALL SELECT 1.0 AS value",
  );
  let mut session = Session::new();
  session
    .execute(use_command(&nonfinite))
    .expect("nonfinite fixture should load");

  session
    .execute(parse_command("generate positive = value > 0").unwrap())
    .expect("numeric comparison should execute");
  let result = session
    .execute(parse_command("head 3").unwrap())
    .expect("indicator rows should be previewable");
  let ExecutionResult::Head(preview) = result else {
    panic!("head should return a Head result");
  };
  assert_eq!(preview.rows[0][1], CellValue::Null);
  assert_eq!(preview.rows[1][1], CellValue::SignedInteger(0));
  assert_eq!(preview.rows[2][1], CellValue::SignedInteger(1));
}

#[test]
fn generate_supports_unary_minus_precedence_parentheses_literals_and_quoted_names() {
  let fixture = Fixture::new();
  let quoted = fixture.write_parquet(
    "quoted.parquet",
    "SELECT 2 AS \"age value\", 5 AS base, CAST(NULL AS INTEGER) AS value",
  );
  let mut session = Session::new();
  session
    .execute(use_command(&quoted))
    .expect("quoted fixture should load");

  session
    .execute(parse_command("generate `age squared` = (`age value` + 1) * 2").unwrap())
    .expect("parenthesized arithmetic should execute");
  session
    .execute(parse_command("generate neg = -base").unwrap())
    .expect("unary minus should execute");
  session
    .execute(parse_command("generate direct = 7 / 2").unwrap())
    .expect("numeric literals should execute");

  let preview = session
    .execute(parse_command("head 1").unwrap())
    .expect("generated relation should be previewable");
  let ExecutionResult::Head(preview) = preview else {
    panic!("head should return a Head result");
  };
  assert_eq!(
    preview.columns,
    vec!["age value", "base", "value", "age squared", "neg", "direct"]
  );
  assert_eq!(
    preview.rows[0][3],
    CellValue::Decimal {
      width: 38,
      scale: 0,
      value: 6
    }
  );
  assert_eq!(
    preview.rows[0][4],
    CellValue::Decimal {
      width: 38,
      scale: 0,
      value: -5
    }
  );
  assert_eq!(preview.rows[0][5], CellValue::Float(3.5));
}

#[test]
fn generate_quotes_identifiers_with_embedded_double_quotes() {
  let fixture = Fixture::new();
  let quoted = fixture.write_parquet("embedded-quote.parquet", "SELECT 3 AS \"a\"\"b\"");
  let mut session = Session::new();
  session
    .execute(use_command(&quoted))
    .expect("quoted fixture should load");

  session
    .execute(parse_command(r#"generate `out"put` = `a"b` + 1"#).unwrap())
    .expect("embedded quotes should remain addressable");

  let result = session
    .execute(parse_command("head 1").unwrap())
    .expect("generated relation should be previewable");
  let ExecutionResult::Head(preview) = result else {
    panic!("head should return a Head result");
  };
  assert_eq!(preview.columns, vec!["a\"b", "out\"put"]);
  assert_eq!(
    preview.rows[0][1],
    CellValue::Decimal {
      width: 38,
      scale: 0,
      value: 4
    }
  );
}

#[test]
fn generate_keeps_empty_relation_schema_and_zero_rows() {
  let fixture = Fixture::new();
  let empty = fixture.write_parquet(
    "empty.parquet",
    "SELECT CAST(NULL AS INTEGER) AS value WHERE FALSE",
  );
  let mut session = Session::new();
  session
    .execute(use_command(&empty))
    .expect("empty fixture should load");

  let result = session
    .execute(parse_command("generate value2 = value + 1").unwrap())
    .expect("generate should add a column to an empty relation");
  let ExecutionResult::Generate(generate) = result else {
    panic!("generate should return a Generate result");
  };
  assert_eq!(generate.dataset.row_count, 0);
  assert_eq!(
    generate
      .dataset
      .columns
      .last()
      .map(|column| column.name.as_str()),
    Some("value2")
  );
}

#[test]
fn generate_rejects_invalid_forms_before_mutating_metadata_or_rows() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  session
    .execute(use_command(&fixture.parquet))
    .expect("fixture should load");
  let before = session.active_dataset().unwrap().clone();

  let failures = [
    (
      "generate age = age + 1",
      RuntimeError::GenerateTargetExists {
        variable: "age".to_owned(),
      },
    ),
    (
      "generate missing2 = missing + 1",
      RuntimeError::GenerateUnknownVariable {
        variables: vec!["missing".to_owned()],
      },
    ),
    (
      "generate sex2 = sex + 1",
      RuntimeError::GenerateTypeMismatch {
        message: "expression type mismatch: arithmetic requires numeric operands".to_owned(),
      },
    ),
    (
      "generate label = 'x'",
      RuntimeError::GenerateUnsupportedExpression {
        message: "generate does not support string expressions".to_owned(),
      },
    ),
    (
      "generate test = sex > 0",
      RuntimeError::GenerateTypeMismatch {
        message: "expression type mismatch: cannot compare string and numeric values".to_owned(),
      },
    ),
    (
      "generate test = null",
      RuntimeError::GenerateUnsupportedExpression {
        message: "generate does not support NULL expressions".to_owned(),
      },
    ),
    (
      "generate test = abs(age)",
      RuntimeError::GenerateUnsupportedExpression {
        message: "generate supports only ln, log, sqrt and exp functions".to_owned(),
      },
    ),
  ];
  for (command, expected) in failures {
    assert_eq!(
      session
        .execute(parse_command(command).unwrap())
        .unwrap_err(),
      expected
    );
    assert_eq!(session.active_dataset(), Some(&before));
  }

  let preview = session
    .execute(parse_command("head 3").unwrap())
    .expect("failed generate commands should preserve the active relation");
  let ExecutionResult::Head(preview) = preview else {
    panic!("head should return a Head result");
  };
  assert_eq!(preview.columns, vec!["age", "bmi", "sex", "cost"]);
  assert_eq!(preview.rows.len(), 3);
}

#[test]
fn generate_propagates_nulls_and_allows_repeated_successes() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  session
    .execute(use_command(&fixture.parquet))
    .expect("fixture should load");

  session
    .execute(parse_command("generate age2 = age + 1").unwrap())
    .expect("first generation should execute");
  let result = session
    .execute(parse_command("generate cost2 = cost / 2").unwrap())
    .expect("second generation should execute");
  let ExecutionResult::Generate(generate) = result else {
    panic!("generate should return a Generate result");
  };
  assert_eq!(generate.dataset.columns.len(), 6);

  let preview = session
    .execute(parse_command("head 3").unwrap())
    .expect("generated relation should be previewable");
  let ExecutionResult::Head(preview) = preview else {
    panic!("head should return a Head result");
  };
  assert_eq!(preview.rows[0][5], CellValue::Float(50.0));
  assert_eq!(preview.rows[2][5], CellValue::Null);
}

#[test]
fn generate_rejects_unsafe_unsigned_arithmetic_before_staging() {
  let fixture = Fixture::new();
  let unsigned = fixture.write_parquet("unsigned.parquet", "SELECT CAST(1 AS UBIGINT) AS value");
  let mut session = Session::new();
  session
    .execute(use_command(&unsigned))
    .expect("unsigned fixture should load");
  let before = session.active_dataset().unwrap().clone();

  assert_eq!(
    session
      .execute(parse_command("generate bad = value - 1").unwrap())
      .unwrap_err(),
    RuntimeError::GenerateTypeMismatch {
      message:
        "expression type mismatch: unsigned numeric values do not support subtraction or unary minus"
          .to_owned(),
    }
  );
  assert_eq!(session.active_dataset(), Some(&before));
}

#[test]
fn generate_composes_double_transforms_preserving_missing_values_and_column_order() {
  let fixture = Fixture::new();
  let data = fixture.write_parquet(
    "functions.parquet",
    r#"
    SELECT i, x AS "x value", i*10 AS "__TABDAT_value_0", -i AS "__tabdat_generate_order"
    FROM (VALUES (4, 100.0::DOUBLE), (2, -1.), (1, 0.), (3, NULL), (5, 1./0.),
                 (6, -1./0.), (7, 0./0.), (8, 1e-4)) t(i,x)
  "#,
  );
  let mut session = Session::new();
  session.execute(use_command(&data)).unwrap();
  for source in [
    "generate natural = ln(`x value`)",
    "generate base10 = LOG(`x value`)",
    "generate root = sqrt(`x value`)",
    "generate recovered = exp(ln(`x value`))",
    "generate small = exp(`x value`) < 2",
    "generate composed = -sqrt(`x value` * 4) + ln(exp(2))",
    "generate failed = 1 / exp(1000) + i",
    "generate still_missing = exp(1 / (`x value` - `x value`))",
  ] {
    session
      .execute(parse_command(source).unwrap())
      .unwrap_or_else(|e| panic!("{source} {e:?}"));
  }
  let d = session.active_dataset().unwrap();
  assert_eq!(d.row_count, 8);
  assert_eq!(d.columns.len(), 12);
  assert_eq!(d.columns[8].data_type, "TINYINT");
  for (i, col) in d.columns.iter().enumerate().skip(4) {
    if i != 8 {
      assert_eq!(col.data_type, "DOUBLE");
    }
  }
  let ExecutionResult::Head(h) = session.execute(parse_command("head 8").unwrap()).unwrap() else {
    panic!()
  };
  for (index, (&key, row)) in [4, 2, 1, 3, 5, 6, 7, 8].iter().zip(&h.rows).enumerate() {
    assert_eq!(row[0], CellValue::SignedInteger(key));
    assert_eq!(row[2], CellValue::SignedInteger(10 * key));
    assert_eq!(row[3], CellValue::SignedInteger(-key));
    assert_eq!(&row[10..], &[CellValue::Null, CellValue::Null]);
    if [3, 4, 5, 6].contains(&index) {
      assert!(row[4..].iter().all(|x| *x == CellValue::Null));
      continue;
    }
    let x = [100.0_f64, -1., 0., 0., 0., 0., 0., 1e-4][index];
    let near = |at: usize, expected: f64| {
      if !expected.is_finite() {
        assert_eq!(row[at], CellValue::Null);
        return;
      }
      let CellValue::Float(actual) = row[at] else {
        panic!("{row:?}")
      };
      assert!(
        (actual - expected).abs() < 2e-14 * (1. + expected.abs()),
        "{actual} {expected}"
      );
    };
    near(4, x.ln());
    near(5, x.log10());
    near(6, x.sqrt());
    near(7, if x > 0. { x } else { f64::NAN });
    assert_eq!(row[8], CellValue::SignedInteger(i128::from(x.exp() < 2.)));
    near(9, 2. - (x * 4.).sqrt());
  }
}

#[test]
fn generate_checks_arity_domain_and_collisions_before_staging_and_preserves_fit() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  session.execute(use_command(&fixture.parquet)).unwrap();
  let run = |s: &mut Session, cmd: &str| s.execute(parse_command(cmd).unwrap());
  run(&mut session, "panel sex age").unwrap();
  run(&mut session, "label variable age \"Age in years\"").unwrap();
  run(&mut session, "regress bmi age").unwrap();
  let fit = run(&mut session, "lincom age").unwrap();
  let before = session.state();
  let rows = run(&mut session, "head 3").unwrap();
  for bad in [
    "generate bad = log(sex)",
    "generate bad = exp(age>20)",
    "generate bad = ln(sqrt(missing))",
    "generate bad = sqrt(age,age)",
    "generate bad = ln(null)",
    "generate bad = lower(age)",
    "generate AGE = ln(age)",
    "replace age = ln(age)",
  ] {
    assert!(run(&mut session, bad).is_err(), "{bad}");
    assert_eq!(session.state(), before);
    assert_eq!(run(&mut session, "head 3").unwrap(), rows);
  }
  run(&mut session, "generate log_age = ln(age)").unwrap();
  assert_eq!(session.state().labels, before.labels);
  assert_eq!(session.state().panel, before.panel);
  assert!(before.panel.is_some());
  assert_eq!(run(&mut session, "lincom age").unwrap(), fit);
  let empty = fixture.write_parquet("empty_fn.parquet", "SELECT 1 AS x WHERE false");
  let mut other = Session::new();
  other.execute(use_command(&empty)).unwrap();
  run(&mut other, "generate fun = ln(x)").unwrap();
  let d = other.active_dataset().unwrap();
  assert_eq!(d.row_count, 0);
  assert_eq!(d.columns[1].data_type, "DOUBLE");
}
