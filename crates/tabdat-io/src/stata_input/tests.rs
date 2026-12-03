use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};

use dta::stata::{
  dta::{
    byte_order::ByteOrder, dta_writer::DtaWriter, header::Header, release::Release, schema::Schema,
    value::Value, variable::Variable, variable_type::VariableType,
  },
  missing_value::MissingValue,
  stata_byte::StataByte,
  stata_float::StataFloat,
};

use super::*;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-modern-stata-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    Self(path)
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

#[test]
fn stata_118_preserves_fixed_storage_and_decodes_utf8_and_tagged_missing() {
  let scratch = Scratch::new();
  let path = scratch.0.join("modern.dta");
  let header = Header::builder(Release::V118, ByteOrder::LittleEndian).build();
  let schema = Schema::builder()
    .add_variable(Variable::builder(VariableType::Byte, "code"))
    .add_variable(Variable::builder(VariableType::FixedString(18), "label").label("상태"))
    .add_variable(Variable::builder(VariableType::Float, "rate"))
    .build()
    .unwrap();
  let mut records = DtaWriter::new()
    .from_path(&path)
    .unwrap()
    .write_header(header)
    .unwrap()
    .write_schema(schema)
    .unwrap()
    .into_record_writer()
    .unwrap();
  records
    .write_record(&[
      Value::Byte(StataByte::Present(-4)),
      Value::string("재취업"),
      Value::Float(StataFloat::Present(1.25)),
    ])
    .unwrap();
  records
    .write_record(&[
      Value::Byte(StataByte::Missing(MissingValue::A)),
      Value::string(""),
      Value::Float(StataFloat::Missing(MissingValue::System)),
    ])
    .unwrap();
  records
    .into_long_string_writer()
    .unwrap()
    .into_value_label_writer()
    .unwrap()
    .finish()
    .unwrap();

  let mut loaded = StataInput::open(&path).unwrap();
  let storage = loaded
    .columns()
    .iter()
    .map(|column| column.storage)
    .collect::<Vec<_>>();
  assert_eq!(
    storage,
    [StataStorage::Byte, StataStorage::Text, StataStorage::Float]
  );
  assert_eq!(
    loaded.read_row().unwrap().unwrap(),
    [
      CellValue::SignedInteger(-4),
      CellValue::Text("재취업".into()),
      CellValue::Float(1.25),
    ]
  );
  assert_eq!(
    loaded.read_row().unwrap().unwrap(),
    [CellValue::Null, CellValue::Null, CellValue::Null]
  );
  assert!(loaded.read_row().unwrap().is_none());
  assert_eq!(
    loaded.finish().unwrap().variable_labels,
    [("label".into(), "상태".into())]
  );
}

#[test]
fn stata_long_string_storage_returns_a_schema_error() {
  let scratch = Scratch::new();
  let path = scratch.0.join("long_string.dta");
  let header = Header::builder(Release::V118, ByteOrder::LittleEndian).build();
  let schema = Schema::builder()
    .add_variable(Variable::builder(VariableType::LongString, "notes"))
    .build()
    .unwrap();
  DtaWriter::new()
    .from_path(&path)
    .unwrap()
    .write_header(header)
    .unwrap()
    .write_schema(schema)
    .unwrap()
    .into_record_writer()
    .unwrap()
    .into_long_string_writer()
    .unwrap()
    .into_value_label_writer()
    .unwrap()
    .finish()
    .unwrap();
  let Err(error) = StataInput::open(&path) else {
    panic!("expected a long-string schema error");
  };
  assert_eq!(error, "Stata long-string column is unsupported: notes");
}

#[test]
fn stata_rejects_a_table_length_larger_than_its_input_before_decoding() {
  let scratch = Scratch::new();
  let path = scratch.0.join("labels.dta");
  let mut contents = b"<value_labels><lbl>".to_vec();
  contents.extend_from_slice(&32u32.to_le_bytes());
  fs::write(&path, contents).unwrap();
  let mut file = StataFile::new(File::open(path).unwrap()).unwrap();
  let error = file
    .check_label_length(Release::V118, ByteOrder::LittleEndian, true)
    .unwrap_err();
  assert!(error.to_string().contains("metadata length exceeds"));
}
