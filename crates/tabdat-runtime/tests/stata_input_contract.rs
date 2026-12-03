use std::{fs, path::PathBuf};

use tabdat_domain::{CellValue, ExecutionResult, LabelValue};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

// Generated with foreign::write.dta version 7 from three synthetic rows,
// including a two-level labelled factor and two numeric missing cells.
const FIXTURE: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/tests/fixtures/stata_labels_v110.dta"
);

fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session.execute(parse_command(text).unwrap()).unwrap()
}

#[test]
fn use_stata_preserves_storage_row_order_missing_values_and_label_sets() {
  let mut session = Session::new();
  let ExecutionResult::Load(loaded) = run(&mut session, &format!("use \"{FIXTURE}\"")) else {
    panic!("expected a load result");
  };
  assert_eq!(loaded.dataset.row_count, 3);
  let schema = loaded
    .dataset
    .columns
    .iter()
    .map(|column| (column.name.as_str(), column.data_type.as_str()))
    .collect::<Vec<_>>();
  assert_eq!(
    schema,
    [
      ("id", "INTEGER"),
      ("status", "INTEGER"),
      ("note", "VARCHAR"),
      ("rate", "DOUBLE")
    ]
  );
  let label_metadata = session.state().labels;
  assert!(
    label_metadata
      .variable_labels
      .contains(&("status".into(), "Employment status".into()))
  );
  assert_eq!(
    label_metadata.attachments,
    [("status".into(), "status".into())]
  );
  assert_eq!(
    label_metadata.value_sets[0].mappings,
    [
      (LabelValue::Integer(1), "full time".into()),
      (LabelValue::Integer(2), "part time".into()),
    ]
  );
  let ExecutionResult::Table(data) = run(
    &mut session,
    "sql \"\"\"SELECT id, status, note, rate FROM active\"\"\"",
  ) else {
    panic!("expected the loaded rows");
  };
  assert_eq!(
    data.rows,
    [
      vec![
        CellValue::SignedInteger(2),
        CellValue::SignedInteger(2),
        CellValue::Text("observed".into()),
        CellValue::Float(1.25)
      ],
      vec![
        CellValue::SignedInteger(1),
        CellValue::SignedInteger(1),
        CellValue::Text("known".into()),
        CellValue::Null
      ],
      vec![
        CellValue::SignedInteger(3),
        CellValue::Null,
        CellValue::Text("other".into()),
        CellValue::Float(3.5)
      ],
    ]
  );
}

#[test]
fn failed_stata_metadata_load_preserves_current_rows_labels_and_estimation() {
  struct Scratch(PathBuf);
  impl Drop for Scratch {
    fn drop(&mut self) {
      let _ = fs::remove_dir_all(&self.0);
    }
  }
  let scratch =
    Scratch(std::env::temp_dir().join(format!("tabdat-truncated-stata-{}", std::process::id())));
  fs::create_dir(&scratch.0).unwrap();
  let path = scratch.0.join("truncated.DTA");
  let mut bytes = fs::read(FIXTURE).unwrap();
  bytes.pop().unwrap();
  fs::write(&path, &bytes).unwrap();

  let mut session = Session::new();
  run(&mut session, &format!("use \"{FIXTURE}\""));
  run(&mut session, "regress rate id, noconstant");
  let before = session.state();
  let signature = run(&mut session, "datasignature");
  let error = session
    .execute(parse_command(&format!("use \"{}\"", path.display())).unwrap())
    .unwrap_err();
  assert!(matches!(error, RuntimeError::StataRead { .. }), "{error}");
  assert_eq!(session.state(), before);
  assert_eq!(run(&mut session, "datasignature"), signature);
  assert_eq!(fs::read(path).unwrap(), bytes);
  assert!(matches!(
    run(&mut session, &format!("use \"{FIXTURE}\"")),
    ExecutionResult::Load(_)
  ));
  assert_eq!(session.state().labels, before.labels);
}
