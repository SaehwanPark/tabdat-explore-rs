//! Two-pass, fixed-width Stata 118 output. DuckDB supplies the same active
//! relation twice. Only the schema, metadata and one record need to be held here.
mod labels;
mod storage;
#[cfg(test)]
mod tests;

use dta::stata::dta::{
  byte_order::ByteOrder, dta_writer::DtaWriter, header::Header, release::Release, schema::Schema,
  variable::Variable,
};
use std::{collections::BTreeMap, io, path::Path};
use tabdat_domain::{CellValue, ColumnInfo, DatasetInfo, LabelMetadata, RuntimeError};

use crate::{OutputFormat, prepare_output_path, staging::Stage};

type RowVisitor<'a> = dyn FnMut(&[CellValue]) -> Result<(), String> + 'a;

/// Scan in table order to choose lossless storage, then encode and publish.
/// The returned schema describes the file as reloaded by StataInput.
pub fn publish_stata(
  path: &Path,
  replace: bool,
  dataset: &DatasetInfo,
  metadata: &LabelMetadata,
  mut scan: impl FnMut(&mut RowVisitor<'_>) -> Result<(), String>,
) -> Result<Vec<ColumnInfo>, RuntimeError> {
  prepare_output_path(path, replace, OutputFormat::Stata)?;
  let (stage, columns) = stage_stata(path, dataset, metadata, &mut scan).map_err(|message| {
    RuntimeError::StataWrite {
      path: path.into(),
      message,
    }
  })?;
  let result = if replace {
    stage.replace(path)
  } else {
    stage.publish(path)
  };
  result.map_err(|error| {
    if !replace && error.kind() == io::ErrorKind::AlreadyExists {
      RuntimeError::SaveTargetExists { path: path.into() }
    } else {
      RuntimeError::StataWrite {
        path: path.into(),
        message: error.to_string(),
      }
    }
  })?;
  Ok(columns)
}

fn stage_stata(
  path: &Path,
  dataset: &DatasetInfo,
  metadata: &LabelMetadata,
  scan: &mut impl FnMut(&mut RowVisitor<'_>) -> Result<(), String>,
) -> Result<(Stage, Vec<ColumnInfo>), String> {
  let columns = &dataset.columns;
  if !(1..=32_767).contains(&columns.len()) {
    return Err("release 118 requires 1 to 32,767 columns".into());
  }
  let mut types = Vec::with_capacity(columns.len());
  let mut positions = BTreeMap::new();
  for (i, column) in columns.iter().enumerate() {
    if !labels::valid_name(&column.name) || positions.insert(column.name.as_str(), i).is_some() {
      return Err(format!(
        "invalid or duplicate Stata variable name: {}",
        column.name
      ));
    }
    types.push(storage::initial(&column.data_type).ok_or_else(|| {
      format!(
        "column {} has unsupported storage {}. Cast it explicitly before saving",
        column.name, column.data_type
      )
    })?);
  }
  let bindings = labels::bind(metadata, &positions, &types)?;
  let tables = metadata
    .value_sets
    .iter()
    .map(labels::Table::prepare)
    .collect::<Result<Vec<_>, _>>()?;
  let mut observed = 0;
  scan(&mut |row| {
    observed += 1;
    if row.len() != columns.len() {
      return Err("row width disagrees with schema".into());
    }
    for ((cell, kind), column) in row.iter().zip(&mut types).zip(columns) {
      storage::encode(kind, cell)
        .map_err(|why| format!("row {observed}, column {}: {why}", column.name))?;
    }
    Ok(())
  })?;
  if observed != dataset.row_count {
    return Err("row count disagrees with the active dataset".into());
  }

  let mut schema = Schema::builder();
  let mut output = Vec::with_capacity(columns.len());
  for ((column, &kind), binding) in columns.iter().zip(&types).zip(bindings) {
    let (format, data_type) = storage::format_and_type(kind);
    let variable = Variable::builder(kind, &column.name)
      .format(format)
      .label(binding.label.unwrap_or_default())
      .value_label_name(binding.set.unwrap_or_default());
    schema = schema.add_variable(variable);
    output.push(ColumnInfo {
      name: column.name.clone(),
      data_type: data_type.into(),
    });
  }
  let schema = schema.build().map_err(|e| e.to_string())?;
  let parent = path.parent().unwrap_or(Path::new("."));
  let (stage, file) = Stage::create(parent, "stata").map_err(|e| e.to_string())?;
  let header = Header::builder(Release::V118, ByteOrder::LittleEndian)
    .timestamp(None)
    .build();
  let mut writer = DtaWriter::new()
    .from_file(file)
    .write_header(header)
    .and_then(|w| w.write_schema(schema))
    .and_then(|w| w.into_record_writer())
    .map_err(|e| e.to_string())?;
  let mut written = 0;
  scan(&mut |row| {
    written += 1;
    if row.len() != types.len() {
      return Err("row width changed while writing".into());
    }
    let values = row
      .iter()
      .zip(&types)
      .map(|(cell, &kind)| {
        let mut next = kind;
        let value = storage::encode(&mut next, cell)?;
        if next != kind {
          return Err("column storage changed while writing");
        }
        Ok(value)
      })
      .collect::<Result<Vec<_>, _>>()?;
    writer.write_record(&values).map_err(|e| e.to_string())
  })?;
  if written != observed {
    return Err("row count changed while writing".into());
  }
  let sink = writer
    .into_long_string_writer()
    .and_then(|w| w.into_value_label_writer())
    .and_then(|w| w.finish())
    .map_err(|e| e.to_string())?;
  let mut file = sink.into_inner().map_err(|e| e.to_string())?;
  labels::write(&mut file, &tables).map_err(|e| e.to_string())?;
  Ok((stage, output))
}
