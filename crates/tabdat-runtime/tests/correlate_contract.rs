use duckdb::Connection;
use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};
use tabdat_language::parse_command;
use tabdat_runtime::{ExecutionResult, RuntimeError, Session};

static ID: AtomicU64 = AtomicU64::new(0);
struct Data(PathBuf);
impl Drop for Data {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.0);
  }
}

fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}

fn session() -> (Data, Session) {
  let file = Data(std::env::temp_dir().join(format!(
    "tabdat-correlate-{}-{}.parquet",
    std::process::id(),
    ID.fetch_add(1, Ordering::Relaxed)
  )));
  let db = Connection::open_in_memory().unwrap();
  db.execute(
    r#"COPY (
    SELECT id, x, y, keepme, 4 AS fixed, 'text' AS tag,
        (9223372036854775807-id)::BIGINT AS "exact id",
        (18446744073709551615::HUGEINT-id)::UBIGINT AS unsigned_id,
        ('123456789012345678901234567890123456.0'||id)::DECIMAL(38,2) AS cents
    FROM (VALUES
      (0,4.0::DOUBLE,0.,true),(1,-2.,1.,true),(2,7.,4.,true),
      (3,3.,8.,true),(4,8.,13.,true),(5,NULL,25.,true),
      (6,'NaN'::DOUBLE,1.,true),(7,'Infinity'::DOUBLE,7.,true),
      (8,2.,10.,false),(9,5.,1.,NULL)
    ) t(id,x,y,keepme) ORDER BY id
  ) TO ? (FORMAT PARQUET)"#,
    [file.0.to_string_lossy().as_ref()],
  )
  .unwrap();
  let mut s = Session::new();
  run(&mut s, &format!("use \"{}\"", file.0.display()));
  (file, s)
}

#[test]
fn conditional_complete_rows_and_failures_preserve_data_labels_and_stored_models() {
  let (_file, mut s) = session();
  run(&mut s, "label variable x \"Logged amount\"");
  run(&mut s, "regress y id");
  run(&mut s, "estimates store before");
  let before = s.state();
  let ExecutionResult::Correlate(r) = run(&mut s, "corr y x fixed if keepme") else {
    panic!()
  };
  assert_eq!(r.variables, ["y", "x", "fixed"]);
  assert_eq!(
    (
      r.total_rows,
      r.eligible_rows,
      r.observation_count,
      r.excluded_incomplete,
      r.degrees_of_freedom
    ),
    (10, 8, 5, 3, 4)
  );
  assert!((r.matrix[0][1].unwrap() - 0.5926567233083496).abs() < 1e-14);
  assert_eq!(r.matrix[2], [None; 3]);
  assert_eq!(before, s.state());
  for text in [
    "corr x tag",
    "corr x y if unknown > 1",
    "corr x y if id",
    "corr x y if id == 8",
    "corr x y if id > 8",
    "corr x unknown",
    "corr x y if id > 9",
  ] {
    assert!(
      matches!(
        s.execute(parse_command(text).unwrap()),
        Err(RuntimeError::CorrelateFailed { .. })
      ),
      "{text}"
    );
    assert_eq!(before, s.state());
  }
  run(&mut s, "predict fitted, xb");
  run(&mut s, "estimates table before");
}

#[test]
fn exact_wide_inputs_preserve_adjacent_observations_despite_unused_missingness() {
  let (_file, mut s) = session();
  let ExecutionResult::Correlate(r) = run(
    &mut s,
    "correlate `exact id` unsigned_id cents id, covariance",
  ) else {
    panic!()
  };
  assert_eq!(r.observation_count, 10);
  let slopes = [-1., -1., 0.01, 1.];
  for i in 0..4 {
    for j in 0..4 {
      let expected = slopes[i] * slopes[j] * 82.5 / 9.;
      assert!((r.matrix[i][j].unwrap() - expected).abs() <= 1e-14);
    }
  }
  let ExecutionResult::Correlate(r) = run(&mut s, "corr cents `exact id`") else {
    panic!()
  };
  assert!((r.matrix[0][1].unwrap() + 1.).abs() < 1e-14);
}
