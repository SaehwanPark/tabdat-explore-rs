use std::fs::File;
use std::path::Path;

use dta::stata::dta::{
  dta_reader::DtaReader, record_reader::RecordReader, value::Value, variable_type::VariableType,
};
use tabdat_domain::{CellValue, LabelMetadata, LabelValue, ValueLabelSet};

mod guarded_file;
use guarded_file::StataFile;
#[cfg(test)]
mod tests;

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
  reader: RecordReader<StataFile>,
  file: StataFile,
  columns: Vec<StataColumn>,
  labels: LabelMetadata,
}

impl StataInput {
  pub fn open(path: &Path) -> Result<Self, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut file = StataFile::new(file).map_err(|error| error.to_string())?;
    let file_size = file.size();
    let schema_reader = DtaReader::new()
      .from_reader(file.clone())
      .read_header()
      .map_err(|error| error.to_string())?;
    let dimensions = schema_reader.header();
    let columns = u64::from(dimensions.variable_count());
    let observations = dimensions.observation_count();
    let release = dimensions.release();
    let byte_order = dimensions.byte_order();
    // Every declared variable needs a descriptor and at least one byte per row.
    if columns == 0 || columns.saturating_mul(observations.saturating_add(1)) > file_size {
      return Err("invalid Stata file dimensions for the available input".into());
    }
    let mut header = schema_reader
      .read_schema()
      .map_err(|error| error.to_string())?;
    let mut labels = LabelMetadata::default();
    let mut row_width = 0u64;
    let columns = header
      .schema()
      .variables()
      .iter()
      .map(|variable| {
        let name = variable.name().to_owned();
        let (storage, width) = match variable.variable_type() {
          VariableType::Byte => (StataStorage::Byte, 1),
          VariableType::Int => (StataStorage::Short, 2),
          VariableType::Long => (StataStorage::Integer, 4),
          VariableType::Float => (StataStorage::Float, 4),
          VariableType::Double => (StataStorage::Double, 8),
          VariableType::FixedString(width) => (StataStorage::Text, u64::from(width)),
          VariableType::LongString => {
            return Err(format!("Stata long-string column is unsupported: {name}"));
          }
        };
        row_width += width;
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
    if row_width.saturating_mul(observations) > file_size {
      return Err("Stata row data exceeds the available input".into());
    }
    let reader = if release.is_xml_like() {
      header.seek_records()
    } else {
      file
        .check_expansion_fields(release, byte_order)
        .map_err(|error| error.to_string())?;
      header.skip_to_end().map_err(|error| error.to_string())?;
      header.into_record_reader()
    }
    .map_err(|error| error.to_string())?;
    Ok(Self {
      reader,
      file,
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
    let mut file = self.file;
    let mut reader = self
      .reader
      .seek_value_labels()
      .map_err(|error| error.to_string())?;
    let release = reader.header().release();
    let byte_order = reader.header().byte_order();
    let mut first = true;
    loop {
      file
        .check_label_length(release, byte_order, first)
        .map_err(|error| error.to_string())?;
      let Some(set) = reader
        .read_value_label_set()
        .map_err(|error| error.to_string())?
      else {
        break;
      };
      first = false;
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
