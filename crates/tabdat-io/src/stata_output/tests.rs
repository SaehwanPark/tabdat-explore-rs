use super::*;
use std::{fs, path::PathBuf};
use tabdat_domain::{ExecutionMode, LabelValue, ValueLabelSet};

struct Scratch(PathBuf);

impl Scratch {
  fn new() -> Self {
    let dir = std::env::temp_dir().join(format!(
      "tabdat-stata-test-{}-{:?}",
      std::process::id(),
      std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    Self(dir)
  }
}
impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn data() -> DatasetInfo {
  DatasetInfo {
    source: "source.csv".into(),
    row_count: 1,
    execution_mode: ExecutionMode::Eager,
    lazy_engine: None,
    columns: vec![ColumnInfo {
      name: "id".into(),
      data_type: "TINYINT".into(),
    }],
  }
}

#[test]
fn incomplete_or_changed_second_scan_never_replaces_the_target() {
  let dir = Scratch::new();
  let target = dir.0.join("result.dta");
  fs::write(&target, b"previous").unwrap();
  for failure in ["read", "count", "promotion", "width"] {
    let mut pass = 0;
    let err = publish_stata(&target, true, &data(), &LabelMetadata::default(), |visit| {
      pass += 1;
      if pass == 1 {
        return visit(&[CellValue::SignedInteger(1)]);
      }
      match failure {
        "read" => {
          visit(&[CellValue::SignedInteger(1)])?;
          Err("interrupted".into())
        }
        "count" => Ok(()),
        "promotion" => visit(&[CellValue::SignedInteger(101)]),
        _ => visit(&[]),
      }
    })
    .unwrap_err();
    assert!(matches!(err, RuntimeError::StataWrite { .. }));
    assert_eq!(pass, 2);
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
  }
}

#[test]
fn concurrent_create_and_invalid_destinations_are_preserved() {
  let dir = Scratch::new();
  let target = dir.0.join("result.dta");
  let mut pass = 0;
  let err = publish_stata(
    &target,
    false,
    &data(),
    &LabelMetadata::default(),
    |visit| {
      pass += 1;
      if pass == 2 {
        fs::write(&target, b"competing").unwrap();
      }
      visit(&[CellValue::Null])
    },
  )
  .unwrap_err();
  assert_eq!(
    err,
    RuntimeError::SaveTargetExists {
      path: target.clone()
    }
  );
  assert_eq!(fs::read(&target).unwrap(), b"competing");
  assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
  let parent = target.join("file.dta");
  assert!(matches!(
    publish_stata(
      &parent,
      true,
      &data(),
      &LabelMetadata::default(),
      |_| unreachable!()
    ),
    Err(RuntimeError::SaveParentFailed { .. })
  ));
  let folder = dir.0.join("folder.dta");
  fs::create_dir(&folder).unwrap();
  assert!(matches!(
    publish_stata(
      &folder,
      true,
      &data(),
      &LabelMetadata::default(),
      |_| unreachable!()
    ),
    Err(RuntimeError::SaveTargetNotAFile { .. })
  ));
  assert!(folder.is_dir());
}

#[test]
fn value_label_update_rejects_an_unexpected_trailer_before_modifying_bytes() {
  let dir = Scratch::new();
  let target = dir.0.join("corrupt.dta");
  publish_stata(
    &target,
    false,
    &data(),
    &LabelMetadata::default(),
    |visit| visit(&[CellValue::Null]),
  )
  .unwrap();
  let mut original = fs::read(&target).unwrap();
  *original.last_mut().unwrap() = 0;
  fs::write(&target, &original).unwrap();
  let mut file = fs::OpenOptions::new()
    .read(true)
    .write(true)
    .open(&target)
    .unwrap();
  let labels = [ValueLabelSet {
    name: "code".into(),
    mappings: vec![(LabelValue::Integer(1), "A".into())],
  }];
  assert!(
    labels::write(&mut file, &[labels::Table::prepare(&labels[0]).unwrap()])
      .unwrap_err()
      .to_string()
      .contains("layout")
  );
  assert_eq!(fs::read(&target).unwrap(), original);
}
