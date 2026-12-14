use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tabdat_domain::{Command, EstimationFamily, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
  root: PathBuf,
  parquet: PathBuf,
}

impl Fixture {
  fn new_with_sql(sql: &str) -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!("COPY ({sql}) TO ? (FORMAT PARQUET)"),
        [&parquet_string],
      )
      .expect("fixture table should write to parquet");
    Self { root, parquet }
  }

  fn six_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("six-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_six_ci_multiple_data.csv"),
    )
    .expect("six-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("six-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn seven_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("seven-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_seven_ci_multiple_data.csv"),
    )
    .expect("seven-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("seven-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn eight_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("eight-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_eight_ci_multiple_data.csv"),
    )
    .expect("eight-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("eight-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn nine_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("nine-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_nine_ci_multiple_data.csv"),
    )
    .expect("nine-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("nine-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn seventeen_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("seventeen-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_seventeen_ci_multiple_data.csv"),
    )
    .expect("seventeen-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("seventeen-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn eighteen_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("eighteen-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_eighteen_ci_multiple_data.csv"),
    )
    .expect("eighteen-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("eighteen-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn nineteen_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("nineteen-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_nineteen_ci_multiple_data.csv"),
    )
    .expect("nineteen-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("nineteen-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn twenty_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("twenty-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_twenty_ci_multiple_data.csv"),
    )
    .expect("twenty-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("twenty-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn twenty_one_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("twenty-one-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_twenty_one_ci_multiple_data.csv"),
    )
    .expect("twenty-one-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("twenty-one-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn twenty_two_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("twenty-two-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_twenty_two_ci_multiple_data.csv"),
    )
    .expect("twenty-two-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("twenty-two-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn twenty_three_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("twenty-three-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_twenty_three_ci_multiple_data.csv"),
    )
    .expect("twenty-three-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("twenty-three-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn twenty_four_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("twenty-four-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_twenty_four_ci_multiple_data.csv"),
    )
    .expect("twenty-four-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("twenty-four-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn twenty_five_instrument_sample() -> Self {
    let nonce = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock should be after Unix epoch")
      .as_nanos();
    let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
      "tabdat-runtime-iv-{}-{}-{}",
      std::process::id(),
      nonce,
      fixture_id
    ));
    fs::create_dir_all(&root).expect("fixture directory should be created");
    let csv = root.join("twenty-five-instrument.csv");
    fs::write(
      &csv,
      include_str!("../../../examples/robust-ar/robust_ar_twenty_five_ci_multiple_data.csv"),
    )
    .expect("twenty-five-instrument fixture should be written");
    let parquet = root.join("iv.parquet");
    let connection = duckdb::Connection::open_in_memory().expect("fixture connection should open");
    let csv_string = csv.to_string_lossy().replace('\'', "''");
    let parquet_string = parquet.to_string_lossy().into_owned();
    connection
      .execute(
        &format!(
          "COPY (SELECT * FROM read_csv_auto('{csv_string}', header = true)) TO ? (FORMAT PARQUET)"
        ),
        [&parquet_string],
      )
      .expect("twenty-five-instrument fixture should write to parquet");
    Self { root, parquet }
  }

  fn school_like_sample() -> Self {
    Self::new_with_sql(
      "WITH base AS (\
        SELECT i::DOUBLE AS i, sin(i / 7.0) + i / 90.0 AS w, \
          cos(i / 5.0) + i / 70.0 AS z1, \
          sin(i / 11.0) - cos(i / 13.0) + i / 200.0 AS z2, \
          cos(i / 8.0) + sin(i / 17.0) + i / 130.0 AS z3, \
          sin(i / 19.0) - cos(i / 21.0) + i / 250.0 AS z4, \
          cos(i / 23.0) + sin(i / 31.0) + i / 180.0 AS z5, \
          sin(i / 29.0) + cos(i / 37.0) + i / 210.0 AS z6, \
          sin(i / 3.0) + cos(i / 9.0) AS v1, \
          cos(i / 4.0) - sin(i / 6.0) AS v2 \
        FROM range(1, 61) AS t(i)\
      ), design AS (\
        SELECT *, 0.3 + 0.4 * w + 0.9 * z1 + 0.2 * z2 + v1 AS x1, \
          -0.2 + 0.2 * w - 0.3 * z1 + 1.1 * z2 + v2 AS x2 \
        FROM base\
      ), outcome AS (\
        SELECT *, 1.2 + 0.5 * w + 1.7 * x1 - 0.6 * x2 + sin(i / 1.7) \
          + cos(i / 2.3) + sin(i / 5.9) AS y \
        FROM design\
      ) SELECT CASE WHEN i = 1 THEN NULL ELSE y END AS y, w, \
          CASE WHEN i = 2 THEN NULL ELSE x1 END AS x1, x2, z1, z2, z3, z4, z5, \
          CASE WHEN i = 3 THEN NULL ELSE CAST(CAST(i AS INTEGER) % 12 AS VARCHAR) END AS group_id, z6 \
        FROM outcome",
    )
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.root);
  }
}

fn load(fixture: &Fixture) -> Session {
  let mut session = Session::new();
  session
    .execute(parse_command(&format!("use {}", fixture.parquet.display())).unwrap())
    .unwrap();
  session
}

#[test]
fn clustered_gmm_preserves_owned_state_predictions_and_failure_contracts() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let command =
    parse_command("ivregress gmm y, endog(x1) iv(z1 z2) noconstant cluster(group_id)").unwrap();
  let ExecutionResult::ClusterGmm(fit) = session.execute(command).unwrap() else {
    panic!("expected clustered GMM result");
  };
  assert_eq!(fit.result.cluster_count, 12);
  assert_eq!(fit.sample.total_observations, 60);
  assert_eq!(fit.sample.dropped_observations, 3);
  assert_eq!(fit.result.parameter_names, ["x1"]);
  assert!(fit.result.fixed_j.unwrap().is_finite());
  assert!(matches!(
    session.state().estimation,
    Some(tabdat_domain::EstimationState::ClusterGmm(_))
  ));
  for command in ["predict fitted, xb", "predict residual, residuals"] {
    let ExecutionResult::Prediction(result) =
      session.execute(parse_command(command).unwrap()).unwrap()
    else {
      panic!("expected prediction")
    };
    assert_eq!(result.dataset.row_count, 60);
  }
  let before = session.state();
  let ExecutionResult::Test(test) = session.execute(parse_command("test x1").unwrap()).unwrap()
  else {
    panic!()
  };
  assert!(test.is_chi2 && test.df == 1);
  let ExecutionResult::HansenJ(j) = session
    .execute(parse_command("estat overid").unwrap())
    .unwrap()
  else {
    panic!()
  };
  assert_eq!(j.statistic, fit.result.fixed_j.unwrap());
  assert_ne!(j.statistic, fit.result.updated_j.unwrap());
  assert_eq!(j.cluster_count, Some(12));
  assert_eq!(j.degrees_of_freedom, 1);
  assert_eq!(session.state(), before);
  let ExecutionResult::LinearGmm(included) = session
    .execute(
      parse_command("ivregress gmm y w, endog(x1) iv(z1 z2) noconstant cluster(group_id)").unwrap(),
    )
    .unwrap()
  else {
    panic!()
  };
  assert_eq!(included.predictors(), ["w", "x1"]);
  assert_eq!(included.instrument_names(), ["w", "z1", "z2"]);
  assert_eq!(included.hansen_j().unwrap().degrees_of_freedom, 1);
  let error = session
    .execute(
      parse_command("ivregress gmm y w, endog(x1) iv(z1 w) noconstant cluster(group_id)").unwrap(),
    )
    .unwrap_err();
  assert!(error.to_string().contains("repeated"));
  assert!(session.state().estimation.is_none());
  assert!(
    session
      .execute(parse_command("predict stale, xb").unwrap())
      .is_err()
  );
  session
    .execute(
      parse_command("ivregress gmm y, endog(x1) iv(z1 z2) noconstant cluster(group_id)").unwrap(),
    )
    .unwrap();
  assert!(
    session
      .execute(
        parse_command("ivregress gmm y, endog(x1) iv(z1 z1) noconstant cluster(group_id)").unwrap()
      )
      .is_err()
  );
  assert!(session.state().estimation.is_none());
  assert!(
    session
      .execute(parse_command("predict stale, xb").unwrap())
      .is_err()
  );
}

#[test]
fn clustered_gmm_instrument_limit_failure_clears_previous_fit() {
  let columns = (1..=73)
    .map(|i| format!("sin(n / {}.0) + n / {}.0 AS z{i}", i + 2, i + 100))
    .collect::<Vec<_>>()
    .join(", ");
  let sql = format!(
    "SELECT n AS y, n + sin(n) AS x, (n % 20)::VARCHAR AS grp, {columns} FROM range(1,101) t(n)"
  );
  let fixture = Fixture::new_with_sql(&sql);
  let mut session = load(&fixture);
  session
    .execute(parse_command("ivregress gmm y, endog(x) iv(z1 z2) noconstant cluster(grp)").unwrap())
    .unwrap();
  let instruments = (1..=73)
    .map(|i| format!("z{i}"))
    .collect::<Vec<_>>()
    .join(" ");
  let command = format!("ivregress gmm y, endog(x) iv({instruments}) noconstant cluster(grp)");
  let error = session
    .execute(parse_command(&command).unwrap())
    .unwrap_err();
  assert!(error.to_string().contains("72 instruments"), "{error}");
  assert!(session.state().estimation.is_none());
  assert!(
    session
      .execute(parse_command("predict stale, xb").unwrap())
      .is_err()
  );
}

#[test]
fn clustered_gmm_jointly_excludes_nonfinite_numeric_cluster_keys() {
  let fixture = Fixture::new_with_sql(
    "WITH base AS (SELECT i, sin(i / 7.0) + i / 90.0 AS z1, \
       cos(i / 5.0) + i / 70.0 AS z2, sin(i / 3.0) AS noise FROM range(1,61) t(i)) \
     SELECT z1 + z2 + noise AS x, 2 * (z1 + z2 + noise) + cos(i / 4.0) AS y, z1, z2, \
       CASE WHEN i=1 THEN 'NaN'::DOUBLE WHEN i=2 THEN 'Infinity'::DOUBLE \
         WHEN i=3 THEN '-0.0'::DOUBLE WHEN i=4 THEN 0.0 ELSE (i % 12)::DOUBLE END AS grp FROM base",
  );
  let mut session = load(&fixture);
  let ExecutionResult::ClusterGmm(fit) = session
    .execute(parse_command("ivregress gmm y, endog(x) iv(z1 z2) noconstant cluster(grp)").unwrap())
    .unwrap()
  else {
    panic!("expected clustered GMM result")
  };
  assert_eq!(fit.sample.dropped_observations, 2);
  assert_eq!(fit.sample.retained_indices.first(), Some(&2));
  assert_eq!(fit.sample.cluster_groups.as_ref().unwrap()[..2], ["0", "0"]);
  assert_eq!(fit.result.cluster_count, 12);
}

#[test]
fn ivregress_2sls_fits_multiple_endogenous_regressors_and_reports_sample() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let command =
    parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2) cluster(group_id)").unwrap();
  let ExecutionResult::Regression(result) = session.execute(command).unwrap() else {
    panic!("expected a regression result");
  };
  assert_eq!(result.estimator, "2sls");
  assert_eq!(result.covariance, "cluster(group_id)");
  assert_eq!(result.predictors, ["w", "x1", "x2"]);
  assert_eq!(result.observation_count, 57);
  assert_eq!(
    result
      .least_squares
      .sample
      .as_ref()
      .unwrap()
      .total_observations,
    60
  );
  assert_eq!(
    result
      .least_squares
      .sample
      .as_ref()
      .unwrap()
      .dropped_observations,
    3
  );
  assert_eq!(result.first_stage.as_ref().unwrap().len(), 2);
  assert_eq!(
    result
      .first_stage
      .as_ref()
      .unwrap()
      .iter()
      .map(|diagnostic| diagnostic.endogenous.as_str())
      .collect::<Vec<_>>(),
    ["x1", "x2"]
  );
  assert_eq!(
    session.state().estimation.unwrap().family(),
    EstimationFamily::InstrumentalVariables
  );

  let prediction = session
    .execute(parse_command("predict fitted, xb").unwrap())
    .unwrap();
  let ExecutionResult::Prediction(prediction) = prediction else {
    panic!("expected a prediction result");
  };
  assert_eq!(prediction.dataset.row_count, 60);
  assert!(
    prediction
      .dataset
      .columns
      .iter()
      .any(|column| column.name == "fitted")
  );
  let linear_combination = session
    .execute(parse_command("lincom x1").unwrap())
    .unwrap();
  let ExecutionResult::Lincom(linear_combination) = linear_combination else {
    panic!("expected a linear-combination result");
  };
  let coefficient = result
    .coefficients
    .iter()
    .find(|coefficient| coefficient.name == "x1")
    .unwrap();
  assert!((linear_combination.estimate - coefficient.value).abs() < 1e-12);
}

#[test]
fn anderson_rubin_uses_retained_sample_and_preserves_state_on_success_and_failure() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let ar = parse_command("estat ar, null(1.7 -0.6)").unwrap();
  assert_eq!(
    session.execute(ar.clone()).unwrap_err(),
    RuntimeError::EstatArRequiresPriorIv
  );
  session
    .execute(parse_command("regress y w").unwrap())
    .unwrap();
  assert_eq!(
    session.execute(ar.clone()).unwrap_err(),
    RuntimeError::EstatArRequiresPriorIv
  );
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2)").unwrap())
    .unwrap();
  let before = session.state();
  let ExecutionResult::AndersonRubin(result) = session.execute(ar.clone()).unwrap() else {
    panic!("expected AR test");
  };
  assert_eq!(result.observation_count, 58);
  assert_eq!(session.state(), before);
  let tabdat_domain::EstimationState::InstrumentalVariables(state) = before.estimation.unwrap()
  else {
    panic!("expected IV state");
  };
  assert_eq!(
    state.problem.sample.as_ref().unwrap().retained_indices,
    (2..60).collect::<Vec<_>>()
  );
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  let changed = session.state();
  assert_eq!(
    session.execute(ar.clone()).unwrap(),
    ExecutionResult::AndersonRubin(result)
  );
  assert_eq!(session.state(), changed);
  assert!(
    session
      .execute(parse_command("estat ar, null(0)").unwrap())
      .is_err()
  );
  assert_eq!(session.state(), changed);
  for option in ["robust", "cluster(group_id)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x1 x2) iv(z1 z2) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let test = session.execute(ar.clone()).unwrap();
    let ExecutionResult::RobustAndersonRubin(result) = &test else {
      panic!("robust AR");
    };
    assert_eq!(
      result.observation_count,
      if option == "robust" { 58 } else { 57 }
    );
    let tabdat_domain::EstimationState::InstrumentalVariables(state) =
      before.estimation.as_ref().unwrap()
    else {
      panic!("IV state");
    };
    let expected = (2..60)
      .filter(|i| option == "robust" || *i != 2)
      .collect::<Vec<_>>();
    assert_eq!(
      state.problem.sample.as_ref().unwrap().retained_indices,
      expected
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(ar.clone()).unwrap(), test);
    assert!(
      session
        .execute(parse_command("estat ar, null(0)").unwrap())
        .is_err()
    );
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn wu_hausman_reuses_retained_sample_and_supports_joint_just_identified_models() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let command = parse_command("estat endogenous").unwrap();
  assert_eq!(
    session.execute(command.clone()).unwrap_err(),
    RuntimeError::EstatEndogenousRequiresPriorIv
  );
  session
    .execute(parse_command("regress y w").unwrap())
    .unwrap();
  let before = session.state();
  assert_eq!(
    session.execute(command.clone()).unwrap_err(),
    RuntimeError::EstatEndogenousRequiresPriorIv
  );
  assert_eq!(session.state(), before);
  let ExecutionResult::Regression(fit) = session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2)").unwrap())
    .unwrap()
  else {
    panic!("fit");
  };
  assert_eq!(
    fit.least_squares.sample.as_ref().unwrap().retained_indices,
    (2..60).collect::<Vec<_>>()
  );
  let before = session.state();
  let result = session.execute(command.clone()).unwrap();
  let ExecutionResult::WuHausman(test) = &result else {
    panic!("Wu-Hausman result");
  };
  assert_eq!(test.endogenous, ["x1", "x2"]);
  assert_eq!(test.observation_count, 58);
  assert_eq!(test.numerator_df, 2);
  assert_eq!(test.denominator_df, 52);
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  let changed = session.state();
  assert_eq!(session.execute(command.clone()).unwrap(), result);
  assert_eq!(session.state(), changed);
  for mode in ["robust", "cluster(group_id)"] {
    let mut session = load(&fixture);
    let ExecutionResult::Regression(fit) = session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x1 x2) iv(z1 z2) {mode}"
        ))
        .unwrap(),
      )
      .unwrap()
    else {
      panic!("fit");
    };
    let first_retained = if mode.starts_with("cluster") { 3 } else { 2 };
    assert_eq!(
      fit.least_squares.sample.as_ref().unwrap().retained_indices,
      (first_retained..60).collect::<Vec<_>>()
    );
    let before = session.state();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustEndogeneity(test) = &result else {
      panic!("robust endogeneity result");
    };
    assert_eq!(test.endogenous, ["x1", "x2"]);
    // The third candidate has a missing group ID and is excluded only by CR1.
    let expected_n = if mode.starts_with("cluster") { 57 } else { 58 };
    assert_eq!(test.observation_count, expected_n);
    assert_eq!(test.auxiliary_parameter_count, 6);
    assert_eq!(test.auxiliary_residual_df, expected_n - 6);
    assert_eq!(test.degrees_of_freedom, 2);
    assert_eq!(
      test.cluster_group_count.is_some(),
      mode.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command.clone()).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn robust_endogeneity_failure_keeps_the_retained_iv_fit_and_dataset() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  session
    .execute(
      parse_command(
        r#"sql """SELECT *, CASE WHEN w > 0 THEN 1 ELSE 0 END AS two FROM active""" into two_groups"#,
      )
      .unwrap(),
    )
    .unwrap();
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2) cluster(two)").unwrap())
    .unwrap();
  let before = session.state();
  let error = session
    .execute(parse_command("estat endogenous").unwrap())
    .unwrap_err();
  assert!(error.to_string().contains("Wald"), "{error}");
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("predict xb_after_failure, xb").unwrap())
    .unwrap();
}

#[test]
fn sargan_uses_retained_structural_residuals_and_preserves_success_and_failure_state() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let overid = parse_command("estat overid").unwrap();
  assert_eq!(
    session.execute(overid.clone()).unwrap_err(),
    RuntimeError::EstatOveridRequiresPriorIv
  );
  session
    .execute(parse_command("regress y w").unwrap())
    .unwrap();
  let before = session.state();
  assert_eq!(
    session.execute(overid.clone()).unwrap_err(),
    RuntimeError::EstatOveridRequiresPriorIv
  );
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2)").unwrap())
    .unwrap();
  let before = session.state();
  assert!(
    session
      .execute(overid.clone())
      .unwrap_err()
      .to_string()
      .contains("requires overidentification")
  );
  assert_eq!(session.state(), before);
  let ExecutionResult::Regression(fit) = session
    .execute(parse_command("ivregress 2sls y w, endog(x1) iv(z1 z2)").unwrap())
    .unwrap()
  else {
    panic!("fit");
  };
  assert_eq!(
    fit.least_squares.sample.as_ref().unwrap().retained_indices,
    (2..60).collect::<Vec<_>>()
  );
  let before = session.state();
  let result = session.execute(overid.clone()).unwrap();
  let ExecutionResult::Sargan(test) = &result else {
    panic!("Sargan result");
  };
  assert_eq!(test.observation_count, 58);
  assert_eq!(test.degrees_of_freedom, 1);
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  let changed = session.state();
  assert_eq!(session.execute(overid.clone()).unwrap(), result);
  assert_eq!(session.state(), changed);
  let mut session = load(&fixture);
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1) iv(z1 z2) cluster(group_id)").unwrap())
    .unwrap();
  let before = session.state();
  let result = session.execute(overid.clone()).unwrap();
  let ExecutionResult::RobustOveridScore(test) = &result else {
    panic!("clustered overidentification score result");
  };
  assert_eq!(test.observation_count, 57);
  assert_eq!(test.degrees_of_freedom, 1);
  assert_eq!(test.cluster_variable.as_deref(), Some("group_id"));
  assert_eq!(test.cluster_group_count, Some(12));
  assert_eq!(test.covariance_correction, 1.0);
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  session
    .execute(parse_command("drop group_id").unwrap())
    .unwrap();
  let changed = session.state();
  assert_eq!(session.execute(overid).unwrap(), result);
  assert_eq!(session.state(), changed);
}

#[test]
fn robust_overid_score_reuses_exact_fit_sample_and_failure_keeps_iv_state() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let overid = parse_command("estat overid").unwrap();
  let ExecutionResult::Regression(fit) = session
    .execute(parse_command("ivregress 2sls y w, endog(x1) iv(z1 z2) robust").unwrap())
    .unwrap()
  else {
    panic!("fit");
  };
  assert_eq!(
    fit.least_squares.sample.as_ref().unwrap().retained_indices,
    (2..60).collect::<Vec<_>>()
  );
  let before = session.state();
  let result = session.execute(overid.clone()).unwrap();
  let ExecutionResult::RobustOveridScore(test) = &result else {
    panic!("score");
  };
  assert_eq!(test.observation_count, 58);
  assert_eq!(test.degrees_of_freedom, 1);
  assert_eq!(test.instrument_parameter_count, 4);
  assert_eq!(test.structural_parameter_count, 3);
  assert_eq!(test.covariance_correction, 1.0);
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  let changed = session.state();
  assert_eq!(session.execute(overid.clone()).unwrap(), result);
  assert_eq!(session.state(), changed);

  let mut session = load(&fixture);
  session
    .execute(parse_command("replace y = 0").unwrap())
    .unwrap();
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1) iv(z1 z2) robust").unwrap())
    .unwrap();
  let before = session.state();
  assert!(
    session
      .execute(overid)
      .unwrap_err()
      .to_string()
      .contains("structural residual variance")
  );
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("predict xb_after_overid_failure, xb").unwrap())
    .unwrap();
}

#[test]
fn scalar_ar_confidence_sets_reuse_retained_sample_and_reject_endogenous_nuisance_parameters() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let ci = parse_command("estat ar, ci").unwrap();
  assert_eq!(
    session.execute(ci.clone()).unwrap_err(),
    RuntimeError::EstatArRequiresPriorIv
  );
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2)").unwrap())
    .unwrap();
  let before = session.state();
  assert!(
    session
      .execute(ci.clone())
      .unwrap_err()
      .to_string()
      .contains("exactly one endogenous")
  );
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1) iv(z1 z2)").unwrap())
    .unwrap();
  let before = session.state();
  let result = session.execute(ci.clone()).unwrap();
  let ExecutionResult::AndersonRubinConfidenceSet(set) = &result else {
    panic!("expected confidence set");
  };
  assert_eq!(set.endogenous, "x1");
  assert_eq!(set.observation_count, 58);
  assert_eq!(session.state(), before);
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  let changed = session.state();
  assert_eq!(session.execute(ci.clone()).unwrap(), result);
  assert_eq!(session.state(), changed);
  for (option, expected_n) in [("robust", 58), ("cluster(group_id)", 57)] {
    let mut session = load(&fixture);
    session
      .execute(parse_command(&format!("ivregress 2sls y w, endog(x1) iv(z1) {option}")).unwrap())
      .unwrap();
    let before = session.state();
    let result = session.execute(ci.clone()).unwrap();
    let ExecutionResult::RobustAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust AR confidence set");
    };
    assert_eq!(set.endogenous, "x1");
    assert_eq!(set.excluded_instrument, "z1");
    assert_eq!(set.observation_count, expected_n);
    assert_eq!(set.auxiliary_parameter_count, 3);
    assert_eq!(set.auxiliary_residual_df, expected_n - 3);
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(ci.clone()).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
  for (option, expected_n) in [("robust", 58), ("cluster(group_id)", 57)] {
    let mut session = load(&fixture);
    session
      .execute(parse_command(&format!("ivregress 2sls y w, endog(x1) iv(z1 z2) {option}")).unwrap())
      .unwrap();
    let before = session.state();
    let result = session.execute(ci.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust two-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x1");
    assert_eq!(set.excluded_instruments, ["z1", "z2"]);
    assert_eq!(set.observation_count, expected_n);
    assert_eq!(set.auxiliary_parameter_count, 4);
    assert_eq!(set.auxiliary_residual_df, expected_n - 4);
    assert_eq!(set.degrees_of_freedom, 2);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(ci.clone()).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn robust_ar_sets_reuse_retained_fit_and_cap_eighteen_dimensions() {
  let fixture = Fixture::school_like_sample();
  for (option, expected_n) in [("robust", 58), ("cluster(group_id)", 57)] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x1) iv(z1 z2 z3) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust three-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x1");
    assert_eq!(set.excluded_instruments, ["z1", "z2", "z3"]);
    assert_eq!(set.degrees_of_freedom, 3);
    assert_eq!(set.observation_count, expected_n);
    assert_eq!(set.auxiliary_parameter_count, 5);
    assert_eq!(set.auxiliary_residual_df, expected_n - 5);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }

  for (option, expected_n) in [("robust", 58), ("cluster(group_id)", 57)] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x1) iv(z1 z2 z3 z4) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust four-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x1");
    assert_eq!(set.excluded_instruments, ["z1", "z2", "z3", "z4"]);
    assert_eq!(set.degrees_of_freedom, 4);
    assert_eq!(set.observation_count, expected_n);
    assert_eq!(set.auxiliary_parameter_count, 6);
    assert_eq!(set.auxiliary_residual_df, expected_n - 6);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }

  for (option, expected_n) in [("robust", 58), ("cluster(group_id)", 57)] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x1) iv(z1 z2 z3 z4 z5) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust five-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x1");
    assert_eq!(set.excluded_instruments, ["z1", "z2", "z3", "z4", "z5"]);
    assert_eq!(set.degrees_of_freedom, 5);
    assert_eq!(set.observation_count, expected_n);
    assert_eq!(set.auxiliary_parameter_count, 7);
    assert_eq!(set.auxiliary_residual_df, expected_n - 7);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }

  let six_fixture = Fixture::six_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&six_fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust six-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(
      set.excluded_instruments,
      ["z1", "z2", "z3", "z4", "z5", "z6"]
    );
    assert_eq!(set.degrees_of_freedom, 6);
    assert_eq!(set.observation_count, 150);
    assert_eq!(set.auxiliary_parameter_count, 8);
    assert_eq!(set.auxiliary_residual_df, 142);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }

  let seventeen_fixture = Fixture::seventeen_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&seventeen_fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust seventeen-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(
      set.excluded_instruments,
      [
        "z1", "z2", "z3", "z4", "z5", "z6", "z7", "z8", "z9", "z10", "z11", "z12", "z13", "z14",
        "z15", "z16", "z17"
      ]
    );
    assert_eq!(set.degrees_of_freedom, 17);
    assert_eq!(set.observation_count, 408);
    assert_eq!(set.auxiliary_parameter_count, 19);
    assert_eq!(set.auxiliary_residual_df, 389);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }

  let eighteen_fixture = Fixture::eighteen_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&eighteen_fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust eighteen-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(
      set.excluded_instruments,
      [
        "z1", "z2", "z3", "z4", "z5", "z6", "z7", "z8", "z9", "z10", "z11", "z12", "z13", "z14",
        "z15", "z16", "z17", "z18"
      ]
    );
    assert_eq!(set.degrees_of_freedom, 18);
    assert_eq!(set.observation_count, 432);
    assert_eq!(set.auxiliary_parameter_count, 20);
    assert_eq!(set.auxiliary_residual_df, 412);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn nineteen_instrument_robust_ar_reuses_retained_fit() {
  let fixture = Fixture::nineteen_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust nineteen-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 19);
    assert_eq!(set.degrees_of_freedom, 19);
    assert_eq!(set.observation_count, 456);
    assert_eq!(set.auxiliary_parameter_count, 21);
    assert_eq!(set.auxiliary_residual_df, 435);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn twenty_instrument_robust_ar_reuses_retained_fit() {
  let fixture = Fixture::twenty_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust twenty-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 20);
    assert_eq!(set.degrees_of_freedom, 20);
    assert_eq!(set.observation_count, 480);
    assert_eq!(set.auxiliary_parameter_count, 22);
    assert_eq!(set.auxiliary_residual_df, 458);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn twenty_one_instrument_robust_ar_reuses_retained_fit() {
  let fixture = Fixture::twenty_one_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20 z21) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust twenty-one-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 21);
    assert_eq!(set.degrees_of_freedom, 21);
    assert_eq!(set.observation_count, 504);
    assert_eq!(set.auxiliary_parameter_count, 23);
    assert_eq!(set.auxiliary_residual_df, 481);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn twenty_two_instrument_robust_ar_reuses_retained_fit() {
  let fixture = Fixture::twenty_two_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20 z21 z22) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust twenty-two-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 22);
    assert_eq!(set.degrees_of_freedom, 22);
    assert_eq!(set.observation_count, 528);
    assert_eq!(set.auxiliary_parameter_count, 24);
    assert_eq!(set.auxiliary_residual_df, 504);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn twenty_three_instrument_robust_ar_reuses_retained_fit() {
  let fixture = Fixture::twenty_three_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20 z21 z22 z23) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust twenty-three-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 23);
    assert_eq!(set.degrees_of_freedom, 23);
    assert_eq!(set.observation_count, 552);
    assert_eq!(set.auxiliary_parameter_count, 25);
    assert_eq!(set.auxiliary_residual_df, 527);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn twenty_four_instrument_robust_ar_reuses_retained_fit() {
  let fixture = Fixture::twenty_four_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20 z21 z22 z23 z24) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust twenty-four-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 24);
    assert_eq!(set.degrees_of_freedom, 24);
    assert_eq!(set.observation_count, 576);
    assert_eq!(set.auxiliary_parameter_count, 26);
    assert_eq!(set.auxiliary_residual_df, 550);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn twenty_five_instrument_robust_ar_reuses_retained_fit_and_rejects_twenty_six_dimensions() {
  let fixture = Fixture::twenty_five_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20 z21 z22 z23 z24 z25) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust twenty-five-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(set.excluded_instruments.len(), 25);
    assert_eq!(set.degrees_of_freedom, 25);
    assert_eq!(set.observation_count, 600);
    assert_eq!(set.auxiliary_parameter_count, 27);
    assert_eq!(set.auxiliary_residual_df, 573);
    assert_eq!(
      set.cluster_group_count.is_some(),
      option.starts_with("cluster")
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }

  let mut session = load(&fixture);
  session
    .execute(
      parse_command(
        "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9 z10 z11 z12 z13 z14 z15 z16 z17 z18 z19 z20 z21 z22 z23 z24 z25 row) robust",
      )
      .unwrap(),
    )
    .unwrap();
  let before = session.state();
  assert!(
    session
      .execute(parse_command("estat ar, ci").unwrap())
      .unwrap_err()
      .to_string()
      .contains("at most twenty-five excluded instruments")
  );
  assert_eq!(session.state(), before);
}

#[test]
fn seven_instrument_robust_ar_sets_reuse_retained_fit() {
  let fixture = Fixture::seven_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust seven-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(
      set.excluded_instruments,
      ["z1", "z2", "z3", "z4", "z5", "z6", "z7"]
    );
    assert_eq!(set.degrees_of_freedom, 7);
    assert_eq!(set.observation_count, 168);
    assert_eq!(set.auxiliary_parameter_count, 9);
    assert_eq!(set.auxiliary_residual_df, 159);
    assert_eq!(
      set.cluster_group_count,
      option.starts_with("cluster").then_some(24)
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn eight_instrument_robust_ar_sets_reuse_retained_fit() {
  let fixture = Fixture::eight_instrument_sample();
  for option in ["robust", "cluster(group)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust eight-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(
      set.excluded_instruments,
      ["z1", "z2", "z3", "z4", "z5", "z6", "z7", "z8"]
    );
    assert_eq!(set.degrees_of_freedom, 8);
    assert_eq!(set.observation_count, 192);
    assert_eq!(set.auxiliary_parameter_count, 10);
    assert_eq!(set.auxiliary_residual_df, 182);
    assert_eq!(
      set.cluster_group_count,
      option.starts_with("cluster").then_some(24)
    );
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn nine_instrument_robust_ar_sets_reuse_retained_fit() {
  let fixture = Fixture::nine_instrument_sample();
  for (option, expected_interval) in [
    ("robust", [0.911362825704433, 1.28291406681336]),
    ("cluster(group)", [0.945792747726182, 1.20035149024702]),
  ] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x) iv(z1 z2 z3 z4 z5 z6 z7 z8 z9) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let command = parse_command("estat ar, ci").unwrap();
    let result = session.execute(command.clone()).unwrap();
    let ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(set) = &result else {
      panic!("expected robust nine-instrument AR confidence set");
    };
    assert_eq!(set.endogenous, "x");
    assert_eq!(
      set.excluded_instruments,
      ["z1", "z2", "z3", "z4", "z5", "z6", "z7", "z8", "z9"]
    );
    assert_eq!(set.degrees_of_freedom, 9);
    assert_eq!(set.observation_count, 216);
    assert_eq!(set.auxiliary_parameter_count, 11);
    assert_eq!(set.auxiliary_residual_df, 205);
    assert_eq!(
      set.cluster_group_count,
      option.starts_with("cluster").then_some(24)
    );
    assert_eq!(set.intervals.len(), 1);
    let interval = &set.intervals[0];
    assert!((interval.lower.unwrap() - expected_interval[0]).abs() <= 3e-8);
    assert!((interval.upper.unwrap() - expected_interval[1]).abs() <= 3e-8);
    assert_eq!(session.state(), before);
    session
      .execute(parse_command("replace y = 999").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let changed = session.state();
    assert_eq!(session.execute(command).unwrap(), result);
    assert_eq!(session.state(), changed);
  }
}

#[test]
fn projected_ar_confidence_sets_reuse_the_retained_fit_for_homoskedastic_and_robust_fits() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2)").unwrap())
    .unwrap();
  let before = session.state();
  assert!(
    session
      .execute(parse_command("estat ar, ci coefficient(w)").unwrap())
      .unwrap_err()
      .to_string()
      .contains("must name an endogenous regressor")
  );
  assert_eq!(session.state(), before);
  let command = parse_command("estat ar, ci coefficient(x1) level(90)").unwrap();
  let result = session.execute(command.clone()).unwrap();
  let ExecutionResult::ProjectedAndersonRubinConfidenceSet(set) = &result else {
    panic!("expected projected AR confidence set");
  };
  assert_eq!(set.coefficient, "x1");
  assert_eq!(set.nuisance_endogenous, ["x2"]);
  assert_eq!(set.observation_count, 58);
  assert_eq!(set.confidence_level, 90.0);
  assert_eq!(session.state(), before);

  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session.execute(parse_command("drop z1").unwrap()).unwrap();
  let changed = session.state();
  assert_eq!(session.execute(command).unwrap(), result);
  assert_eq!(session.state(), changed);

  for option in ["robust", "cluster(group_id)"] {
    let mut session = load(&fixture);
    session
      .execute(
        parse_command(&format!(
          "ivregress 2sls y w, endog(x1 x2) iv(z1 z2) {option}"
        ))
        .unwrap(),
      )
      .unwrap();
    let before = session.state();
    let result = session
      .execute(parse_command("estat ar, ci coefficient(x1)").unwrap())
      .unwrap();
    let ExecutionResult::RobustProjectedAndersonRubinConfidenceSet(set) = result else {
      panic!("expected robust projected AR confidence set after {option}");
    };
    assert_eq!(set.coefficient, "x1");
    assert_eq!(set.nuisance_endogenous, ["x2"]);
    assert_eq!(
      set.observation_count,
      if option == "robust" { 58 } else { 57 }
    );
    assert_eq!(set.degrees_of_freedom, 2);
    assert!(set.closure_conservative);
    assert_eq!(session.state(), before);
  }
}

#[test]
fn ivregress_failure_clears_stale_model_state_and_gmm_requires_an_explicit_weight() {
  let fixture = Fixture::new_with_sql(
    "SELECT i::DOUBLE AS i, sin(i::DOUBLE) AS y, sin(i::DOUBLE * 0.4) AS w, \
      i::DOUBLE * 2 AS x1, i::DOUBLE * 3 AS x2, i::DOUBLE AS z1, i::DOUBLE AS z2 \
     FROM range(1, 31) AS t(i)",
  );
  let mut session = load(&fixture);
  session
    .execute(parse_command("regress y w").unwrap())
    .unwrap();
  assert!(session.state().estimation.is_some());

  assert_eq!(
    session
      .execute(parse_command("ivregress gmm y, endog(x) iv(z)").unwrap())
      .unwrap_err(),
    RuntimeError::IvRegressUnsupportedEstimator {
      estimator: "gmm".into()
    }
  );
  assert!(session.state().estimation.is_none());

  session
    .execute(parse_command("regress y w").unwrap())
    .unwrap();
  let Command::IvRegress { mut command } =
    parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2) cluster(group_id)").unwrap()
  else {
    panic!("expected an IV command");
  };
  command.robust = true;
  assert_eq!(
    session.execute(Command::IvRegress { command }).unwrap_err(),
    RuntimeError::IvRegressConflictingCovariance
  );
  assert!(session.state().estimation.is_none());

  session
    .execute(parse_command("regress y w").unwrap())
    .unwrap();
  let error = session
    .execute(parse_command("ivregress 2sls y w, endog(x1 x2) iv(z1 z2)").unwrap())
    .unwrap_err();
  assert!(matches!(error, RuntimeError::IvRegressFailed { .. }));
  assert!(session.state().estimation.is_none());
}

#[test]
fn estat_firststage_reuses_iv_complete_cases_after_edits_without_mutation() {
  let fixture = Fixture::school_like_sample();
  for mode in ["", "robust", "cluster(group_id)"] {
    let mut session = load(&fixture);
    let statement = format!("ivregress 2sls y w, endog(x1 x2) iv(z1 z2) {mode}");
    let ExecutionResult::Regression(fit) =
      session.execute(parse_command(&statement).unwrap()).unwrap()
    else {
      panic!("IV")
    };
    let before = session.state();
    let cmd = parse_command("estat firststage").unwrap();
    let report = session.execute(cmd.clone()).unwrap();
    assert_eq!(session.state(), before);
    let ExecutionResult::FirstStage(r) = &report else {
      panic!("first stage")
    };
    let clustered = mode.starts_with("cluster");
    let n = if clustered { 57 } else { 58 };
    assert_eq!(r.sample, *fit.least_squares.sample.as_ref().unwrap());
    assert_eq!(r.sample.retained_indices, (60 - n..60).collect::<Vec<_>>());
    assert_eq!(
      (
        r.observation_count,
        r.auxiliary_parameter_count,
        r.residual_df
      ),
      (n, 4, n - 4)
    );
    assert_eq!(
      r.cluster_variable.as_deref(),
      clustered.then_some("group_id")
    );
    assert_eq!(r.cluster_group_count, clustered.then_some(12));
    assert_eq!(r.denominator_df, if clustered { 11 } else { n - 4 });
    assert_eq!(r.minimum_eigenvalue.is_some(), mode.is_empty());
    assert_eq!(r.rows.len(), 2);
    for (row, inline) in r.rows.iter().zip(fit.first_stage.as_ref().unwrap()) {
      assert_eq!(row.endogenous, inline.endogenous);
      assert_eq!(row.shea_partial_r_squared, inline.shea_partial_r_squared);
      assert_eq!(row.partial_r_squared, inline.partial_r_squared);
      assert_eq!(row.f_statistic == inline.f_statistic, mode.is_empty());
      assert!(row.p_value.is_some());
    }
    session
      .execute(parse_command("replace x1 = 0").unwrap())
      .unwrap();
    session.execute(parse_command("drop z1").unwrap()).unwrap();
    let edited = session.state();
    assert_eq!(session.execute(cmd.clone()).unwrap(), report);
    assert_eq!(session.state(), edited);
    session
      .execute(parse_command("regress y w").unwrap())
      .unwrap();
    let replaced = session.state();
    assert_eq!(
      session.execute(cmd).unwrap_err(),
      RuntimeError::EstatFirstStageRequiresPriorIv
    );
    assert_eq!(session.state(), replaced);
  }
}

#[test]
fn linear_gmm_complete_cases_remain_owned_while_prediction_uses_current_x() {
  let fixture = Fixture::school_like_sample();
  for (mode, dropped) in [("robust", 2), ("cluster(group_id)", 3)] {
    let mut session = load(&fixture);
    let cmd = format!("ivregress gmm y w, endog(x1) iv(z1 z2) {mode}");
    let ExecutionResult::LinearGmm(fit) = session.execute(parse_command(&cmd).unwrap()).unwrap()
    else {
      panic!("expected a linear GMM result")
    };
    assert_eq!(fit.sample.total_observations, 60);
    assert_eq!(
      fit.sample.retained_indices,
      (dropped..60).collect::<Vec<_>>()
    );
    assert_eq!(fit.sample.dropped_observations, dropped);
    assert_eq!(fit.predictors(), ["w", "x1"]);
    assert_eq!(fit.endogenous(), ["x1"]);
    assert_eq!(fit.instrument_names(), ["intercept", "w", "z1", "z2"]);
    let before = session.state();
    let j = session
      .execute(parse_command("estat overid").unwrap())
      .unwrap();
    let ExecutionResult::HansenJ(report) = &j else {
      panic!("expected Hansen J")
    };
    assert_eq!(report.cluster_count, (dropped == 3).then_some(12));
    assert_eq!(report.statistic, fit.result.fixed_j.unwrap());
    assert_eq!(session.state(), before);
    for cmd in [
      "drop y z1 z2 group_id",
      "replace x1 = 1",
      "replace w = 0",
      "predict gmm, xb interval level(90)",
      "predict sigma, stdp",
    ] {
      session.execute(parse_command(cmd).unwrap()).unwrap();
    }
    let edited = session.state();
    for command in [
      "predict residual, residuals",
      "predict gmm, xb",
      "test (w=0) (2*w=0)",
      "lincom missing",
    ] {
      assert!(
        session.execute(parse_command(command).unwrap()).is_err(),
        "{command}"
      );
      assert_eq!(session.state(), edited);
    }
    assert_eq!(
      session
        .execute(parse_command("estat overid").unwrap())
        .unwrap(),
      j
    );
    let ExecutionResult::Lincom(contrast) = session
      .execute(parse_command("lincom intercept + x1").unwrap())
      .unwrap()
    else {
      panic!()
    };
    assert_eq!(session.state(), edited);
    let check = format!(
      "sql SELECT CASE WHEN count(*)=60 AND count(gmm)=60 AND count(sigma)=60 AND max(abs(gmm-({}))) < 1e-10 AND max(abs(sigma-({}))) < 1e-10 AND bool_and(gmm_lower<gmm AND gmm<gmm_upper) THEN 1 ELSE error('wrong current predictions') END FROM active",
      contrast.estimate, contrast.standard_error
    );
    session.execute(parse_command(&check).unwrap()).unwrap();
    assert!(session.execute(parse_command(&cmd).unwrap()).is_err());
    assert!(session.state().estimation.is_none());
  }
}

#[test]
fn exactly_identified_gmm_rejects_j_without_losing_the_fit() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let ExecutionResult::LinearGmm(fit) = session
    .execute(parse_command("ivregress gmm y w, endog(x1 x2) iv(z1 z2) robust").unwrap())
    .unwrap()
  else {
    panic!()
  };
  assert_eq!(fit.result.fixed_j, None);
  let state = session.state();
  assert!(
    session
      .execute(parse_command("estat overid").unwrap())
      .is_err()
  );
  assert_eq!(session.state(), state);
  session
    .execute(parse_command("predict fit, xb se").unwrap())
    .unwrap();
}

#[test]
fn subset_ar_retains_order_and_complete_cases_after_edits_and_handles_nuisance_identities() {
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  for cmd in [
    "generate x3 = z1 - x1",
    "ivregress 2sls y w, endog(x1 x2 x3) iv(z1 z2 z3)",
  ] {
    session.execute(parse_command(cmd).unwrap()).unwrap();
  }
  let before = session.state();
  let test = parse_command("estat ar, subset(x2 x1) null(-0.6 1.7)").unwrap();
  let ci = parse_command("estat ar, subset(x1) ci level(90)").unwrap();
  let report = session.execute(test.clone()).unwrap();
  let set = session.execute(ci.clone()).unwrap();
  let ExecutionResult::SubsetAndersonRubin(result) = &report else {
    panic!()
  };
  assert_eq!(result.design.observation_count, 58);
  assert_eq!(result.design.tested_endogenous, ["x2", "x1"]);
  assert_eq!(result.design.nuisance_endogenous, ["x3"]);
  assert_eq!(result.null_values, [-0.6, 1.7]);
  assert_eq!(result.design.auxiliary_residual_df, 53);
  assert_eq!(result.design.degrees_of_freedom, 2);
  let ExecutionResult::SubsetAndersonRubinConfidenceSet(region) = &set else {
    panic!()
  };
  assert_eq!(region.confidence_level, 90.);
  assert_eq!(region.design.degrees_of_freedom, 1);
  let ExecutionResult::SubsetAndersonRubin(other) = session
    .execute(parse_command("estat ar, subset(x1 x2) null(1.7 -0.6)").unwrap())
    .unwrap()
  else {
    panic!()
  };
  assert!((other.statistic - result.statistic).abs() < 1e-9);
  assert_eq!(session.state(), before);
  // Testing x2 alone makes W=(x1,x3) singular conditional on the instruments.
  for bad in [
    "subset(x2) null(-0.6)",
    "subset(x2) ci",
    "subset(w) ci",
    "subset(x1 x2 x3) null(0 0 0)",
  ] {
    assert!(
      session
        .execute(parse_command(&format!("estat ar, {bad}")).unwrap())
        .is_err(),
      "{bad}"
    );
    assert_eq!(session.state(), before);
  }
  session
    .execute(parse_command("replace y = 999").unwrap())
    .unwrap();
  session
    .execute(parse_command("drop z2 w x1").unwrap())
    .unwrap();
  let after = session.state();
  assert_eq!(session.execute(test).unwrap(), report);
  assert_eq!(session.execute(ci).unwrap(), set);
  assert_eq!(session.state(), after);
}

#[test]
fn subset_ar_never_downgrades_a_robust_or_clustered_fit_to_classical() {
  let fixture = Fixture::school_like_sample();
  for mode in [None, Some("robust"), Some("cluster(group_id)")] {
    let mut session = load(&fixture);
    if let Some(option) = mode {
      let cmd = format!("ivregress 2sls y w, endog(x1 x2) iv(z1 z2) {option}");
      session.execute(parse_command(&cmd).unwrap()).unwrap();
    }
    let before = session.state();
    for cmd in ["estat ar, subset(x1) ci", "estat ar, subset(x1) null(0.5)"] {
      let err = session.execute(parse_command(cmd).unwrap()).unwrap_err();
      if mode.is_some() {
        assert!(err.to_string().contains("homoskedastic"));
      } else {
        assert_eq!(err, RuntimeError::EstatArRequiresPriorIv);
      }
      assert_eq!(session.state(), before);
    }
  }
}

#[test]
fn clustered_gmm_comparison_retains_sample_and_separates_weight_conventions() {
  use tabdat_domain::CellValue::{Float, SignedInteger, Text};
  let fixture = Fixture::school_like_sample();
  let mut session = load(&fixture);
  let run = |s: &mut Session, text: &str| s.execute(parse_command(text).unwrap()).unwrap();
  let ExecutionResult::ClusterGmm(fit) = run(
    &mut session,
    "ivregress gmm y, endog(x1) iv(z1 z2) noconstant cluster(group_id)",
  ) else {
    panic!()
  };
  run(&mut session, "estimates store primary");
  let fixed = run(&mut session, "estimates table primary");
  let before = session.state();
  let ExecutionResult::GmmComparison(want) = run(&mut session, "estat gmmcompare") else {
    panic!()
  };
  assert_eq!(session.state(), before);
  assert!(want.coefficient_table.is_none());
  assert_eq!(
    (
      want.observation_count,
      want.cluster_count,
      want.instrument_count
    ),
    (57, 12, 2)
  );
  let c = &want.coefficients[0];
  let r = &fit.result;
  assert_eq!(c.estimate, r.coefficients[0]);
  assert_eq!(
    c.fixed_weight_standard_error,
    r.fixed_covariance[0][0].sqrt()
  );
  assert_eq!(
    c.author_updated_standard_error,
    r.updated_covariance[0][0].sqrt()
  );
  assert_ne!(
    c.fixed_weight_standard_error,
    c.author_updated_standard_error
  );
  let rmse = (r.residuals.iter().map(|u| u * u).sum::<f64>() / 56.).sqrt();
  assert!((want.root_mse - rmse).abs() < 1e-13);
  run(&mut session, "predict fitted, xb");
  run(&mut session, "keep if x1 > 0");
  let rows = run(&mut session, "head 10");
  let edited = session.state();
  let into = "estat gmmcompare, into(비교)";
  let ExecutionResult::GmmComparison(mut published) = run(&mut session, into) else {
    panic!()
  };
  let dataset = published.coefficient_table.take().unwrap();
  assert_eq!(published, want);
  assert_eq!((dataset.row_count, dataset.columns.len()), (1, 16));
  let mut after = session.state();
  assert_eq!(after.named_tables.remove("비교"), Some(dataset));
  assert_eq!(after, edited);
  let state = session.state();
  for command in [
    parse_command(into).unwrap(),
    Command::Estat {
      command: tabdat_domain::EstatCommand {
        subcommand: tabdat_domain::EstatSubcommand::GmmCompare {
          table_name: Some("Active".into()),
        },
      },
    },
  ] {
    assert!(matches!(
      session.execute(command),
      Err(RuntimeError::EstatGmmCompareFailed(_))
    ));
    assert_eq!(session.state(), state);
  }
  assert_eq!(run(&mut session, "head 10"), rows);
  assert_eq!(run(&mut session, "estimates table primary"), fixed);
  let ExecutionResult::HansenJ(j) = run(&mut session, "estat overid") else {
    panic!()
  };
  assert_eq!(j.statistic, r.fixed_j.unwrap());
  assert_ne!(j.statistic, r.updated_j.unwrap());
  run(&mut session, "use 비교");
  let ExecutionResult::Head(output) = run(&mut session, "head 1") else {
    panic!()
  };
  assert_eq!(
    output.rows[0],
    vec![
      Text("y".into()),
      Text("group_id".into()),
      SignedInteger(12),
      SignedInteger(57),
      SignedInteger(2),
      SignedInteger(0),
      Text("x1".into()),
      Float(c.estimate),
      Float(c.fixed_weight_standard_error),
      Float(c.author_updated_standard_error),
      Float(want.root_mse),
      SignedInteger(1),
      Float(j.statistic),
      Float(j.p_value),
      Float(r.updated_j.unwrap()),
      Float(r.updated_j_p_value.unwrap())
    ]
  );
}

#[test]
fn gmm_comparison_rejects_other_fits_and_leaves_exact_objectives_null() {
  use tabdat_domain::CellValue::{Null, SignedInteger};
  let fixture = Fixture::school_like_sample();
  let mut s = load(&fixture);
  let compare = parse_command("estat gmmcompare, into(summary_iv)").unwrap();
  for fit in [
    None,
    Some("ivregress 2sls y, endog(x1) iv(z1 z2) noconstant cluster(group_id)"),
    Some("ivregress gmm y, endog(x1) iv(z1 z2) noconstant robust"),
    Some("ivregress gmm y, endog(x1) iv(z1 z2) cluster(group_id)"),
    Some("ivregress gmm y w, endog(x1) iv(z1 z2) noconstant cluster(group_id)"),
  ] {
    if let Some(text) = fit {
      s.execute(parse_command(text).unwrap()).unwrap();
    }
    let before = s.state();
    assert!(matches!(
      s.execute(compare.clone()),
      Err(RuntimeError::EstatGmmCompareFailed(_))
    ));
    assert_eq!(s.state(), before);
  }
  s.execute(
    parse_command("ivregress gmm y, endog(x1) iv(z1) noconstant cluster(group_id)").unwrap(),
  )
  .unwrap();
  let ExecutionResult::GmmComparison(r) = s.execute(compare).unwrap() else {
    panic!()
  };
  assert_eq!(r.overidentification_df, 0);
  assert_eq!(
    [
      r.fixed_weight_j,
      r.author_updated_j,
      r.fixed_weight_j_p_value,
      r.author_updated_j_p_value
    ],
    [None; 4]
  );
  s.execute(parse_command("use summary_iv").unwrap()).unwrap();
  let ExecutionResult::Head(table) = s.execute(parse_command("head 1").unwrap()).unwrap() else {
    panic!()
  };
  assert_eq!(
    &table.rows[0][11..],
    &[SignedInteger(0), Null, Null, Null, Null]
  );
}
