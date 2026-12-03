use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use dta::stata::dta::{
  dta_reader::DtaReader, record_reader::RecordReader, value::Value, variable_type::VariableType,
};
use tabdat_domain::{CellValue, LabelMetadata, LabelValue, ValueLabelSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StataStorage {
  Byte,
  Short,
  Integer,
  Float,
  Double,
  Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StataColumn {
  pub name: String,
  pub storage: StataStorage,
}

/// Sequential, owned adapter for fixed-width Stata dataset columns.
pub struct StataInput {
  reader: RecordReader<BufReader<File>>,
  columns: Vec<StataColumn>,
  labels: LabelMetadata,
}

impl StataInput {
  pub fn open(path: &Path) -> Result<Self, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let file_size = file.metadata().map_err(|error| error.to_string())?.len();
    let schema_reader = DtaReader::new()
      .from_file(file)
      .read_header()
      .map_err(|error| error.to_string())?;
    let dimensions = schema_reader.header();
    let columns = u64::from(dimensions.variable_count());
    // Every declared variable needs a descriptor and at least one byte per row.
    if columns == 0
      || columns.saturating_mul(dimensions.observation_count().saturating_add(1)) > file_size
    {
      return Err("invalid Stata file dimensions for the available input".into());
    }
    let mut header = schema_reader
      .read_schema()
      .map_err(|error| error.to_string())?;
    let mut labels = LabelMetadata::default();
    let columns = header
      .schema()
      .variables()
      .iter()
      .map(|variable| {
        let name = variable.name().to_owned();
        let storage = match variable.variable_type() {
          VariableType::Byte => StataStorage::Byte,
          VariableType::Int => StataStorage::Short,
          VariableType::Long => StataStorage::Integer,
          VariableType::Float => StataStorage::Float,
          VariableType::Double => StataStorage::Double,
          VariableType::FixedString(_) => StataStorage::Text,
          VariableType::LongString => {
            return Err(format!("Stata long-string column is unsupported: {name}"));
          }
        };
        if !variable.label().is_empty() {
          labels
            .variable_labels
            .push((name.clone(), variable.label().to_owned()));
        }
        if !variable.value_label_name().is_empty() {
          labels
            .attachments
            .push((name.clone(), variable.value_label_name().to_owned()));
        }
        Ok(StataColumn { name, storage })
      })
      .collect::<Result<_, _>>()?;
    header.skip_to_end().map_err(|error| error.to_string())?;
    let reader = header
      .into_record_reader()
      .map_err(|error| error.to_string())?;
    Ok(Self {
      reader,
      columns,
      labels,
    })
  }

  pub fn columns(&self) -> &[StataColumn] {
    &self.columns
  }

  pub fn read_row(&mut self) -> Result<Option<Vec<CellValue>>, String> {
    let Some(record) = self
      .reader
      .read_record()
      .map_err(|error| error.to_string())?
    else {
      return Ok(None);
    };
    record
      .values()
      .iter()
      .map(|value| {
        Ok(match value {
          Value::Byte(value) => signed(value.present().map(i128::from)),
          Value::Int(value) => signed(value.present().map(i128::from)),
          Value::Long(value) => signed(value.present().map(i128::from)),
          Value::Float(value) => value
            .present()
            .map_or(CellValue::Null, |n| CellValue::Float(f64::from(n))),
          Value::Double(value) => value.present().map_or(CellValue::Null, CellValue::Float),
          Value::String(value) if value.is_empty() => CellValue::Null,
          Value::String(value) => CellValue::Text(value.to_string()),
          Value::LongStringRef(_) => return Err("unexpected Stata long-string reference".into()),
        })
      })
      .collect::<Result<Vec<_>, _>>()
      .map(Some)
  }

  /// Consume the trailing metadata before the caller publishes the staged rows.
  pub fn finish(self) -> Result<LabelMetadata, String> {
    let mut labels = self.labels;
    let mut strings = self
      .reader
      .into_long_string_reader()
      .map_err(|error| error.to_string())?;
    strings.skip_to_end().map_err(|error| error.to_string())?;
    let mut reader = strings
      .into_value_label_reader()
      .map_err(|error| error.to_string())?;
    while let Some(set) = reader
      .read_value_label_set()
      .map_err(|error| error.to_string())?
    {
      let name = set.name();
      if labels.value_sets.iter().any(|item| item.name == name) {
        return Err(format!("duplicate Stata value-label set: {name}"));
      }
      labels.value_sets.push(ValueLabelSet {
        name: name.to_owned(),
        mappings: set
          .entries()
          .iter()
          .map(|item| {
            (
              LabelValue::Integer(i64::from(item.value())),
              item.label().to_owned(),
            )
          })
          .collect(),
      });
    }
    labels
      .attachments
      .retain(|(_, name)| labels.value_sets.iter().any(|set| &set.name == name));
    Ok(labels)
  }
}

fn signed(value: Option<i128>) -> CellValue {
  value.map_or(CellValue::Null, CellValue::SignedInteger)
}
