//! Integer label tables for little-endian Stata release 118.
//!
//! dta 0.6.0 can write previously read value-label sets but both constructors
//! are private. Emit just the label blocks into the empty section of our own
//! stage. Check the map and trailer before changing it. The encoded records,
//! their schema and all preceding offsets are left untouched.
use super::storage::LONG;
use dta::stata::dta::variable_type::VariableType as Type;
use std::{
  collections::BTreeMap,
  fs::File,
  io::{self, Read, Seek, SeekFrom, Write},
};
use tabdat_domain::{LabelMetadata, LabelValue, ValueLabelSet};

pub(super) fn valid_name(name: &str) -> bool {
  let mut chars = name.chars();
  name.chars().count() <= 32
    && chars
      .next()
      .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
    && chars.all(|ch| ch == '_' || ch.is_alphanumeric())
    && !matches!(
      name,
      "_alias"
        | "_all"
        | "_b"
        | "byte"
        | "_coef"
        | "_cons"
        | "double"
        | "float"
        | "if"
        | "in"
        | "int"
        | "long"
        | "_n"
        | "_N"
        | "_pi"
        | "_pred"
        | "_rc"
        | "_se"
        | "_skip"
        | "strL"
        | "using"
        | "with"
        | "_r_b"
        | "_r_ci"
        | "_r_cri"
        | "_r_crlb"
        | "_r_crub"
        | "_r_df"
        | "_r_lb"
        | "_r_p"
        | "_r_se"
        | "_r_ub"
        | "_r_z"
        | "_r_z_abs"
    )
    && !name
      .strip_prefix("str")
      .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Clone, Default)]
pub(super) struct Binding<'a> {
  pub label: Option<&'a str>,
  pub set: Option<&'a str>,
}

pub(super) fn bind<'a>(
  metadata: &'a LabelMetadata,
  positions: &BTreeMap<&str, usize>,
  types: &[Type],
) -> Result<Vec<Binding<'a>>, String> {
  let mut bindings = vec![Binding::default(); types.len()];
  let index = |name: &str| {
    positions
      .get(name)
      .copied()
      .ok_or_else(|| format!("missing labelled variable {name}"))
  };
  let mut sets = std::collections::BTreeSet::new();
  for set in &metadata.value_sets {
    if !sets.insert(set.name.as_str()) {
      return Err(format!("duplicate value-label set {}", set.name));
    }
  }
  for (name, label) in &metadata.variable_labels {
    let binding = &mut bindings[index(name)?];
    if label.is_empty()
      || label.contains('\0')
      || label.chars().count() > 80
      || binding.label.replace(label).is_some()
    {
      return Err(format!(
        "column {name} needs one variable label with 1 to 80 characters and no NUL"
      ));
    }
  }
  for (name, set) in &metadata.attachments {
    let i = index(name)?;
    if !sets.contains(set.as_str())
      || matches!(types[i], Type::FixedString(_))
      || bindings[i].set.replace(set).is_some()
    {
      return Err(format!(
        "column {name} needs numeric storage and one defined value-label set"
      ));
    }
  }
  Ok(bindings)
}

fn block(set: &ValueLabelSet) -> Result<Vec<u8>, String> {
  let invalid = |reason: &str| format!("value-label set {}: {reason}", set.name);
  if !valid_name(&set.name) || set.mappings.is_empty() || set.mappings.len() > 65_536 {
    return Err(invalid("expected a Stata name and 1 to 65,536 labels"));
  }
  let mut sorted = BTreeMap::new();
  for (value, label) in &set.mappings {
    let LabelValue::Integer(code) = value else {
      return Err(invalid("only integer keys can be saved"));
    };
    if !LONG.contains(code) || sorted.insert(*code as i32, label).is_some() {
      return Err(invalid(
        "keys must be unique, nonmissing Stata long integers",
      ));
    }
    if label.contains('\0') || label.chars().count() > 32_000 {
      return Err(invalid("NUL or over 32,000 characters in a label"));
    }
  }
  let count = sorted.len() as u32;
  let mut len = 0u32;
  let mut offsets = Vec::with_capacity(sorted.len());
  for label in sorted.values() {
    offsets.push(len);
    len = len
      .checked_add(label.len() as u32 + 1)
      .ok_or_else(|| invalid("label text is too large"))?;
  }
  // n, txtlen, n offsets, n signed codes and NUL-terminated UTF-8 strings.
  let size = len
    .checked_add(8 + 8 * count)
    .filter(|&size| size <= i32::MAX as u32)
    .ok_or_else(|| invalid("label table is too large"))?;
  let mut data = b"<lbl>".to_vec();
  data.extend(size.to_le_bytes());
  let mut name = [0; 129 + 3];
  name[..set.name.len()].copy_from_slice(set.name.as_bytes());
  data.extend(name);
  data.extend(count.to_le_bytes());
  data.extend(len.to_le_bytes());
  for offset in offsets {
    data.extend(offset.to_le_bytes());
  }
  for code in sorted.keys() {
    data.extend(code.to_le_bytes());
  }
  for label in sorted.values() {
    data.extend(label.as_bytes());
    data.push(0);
  }
  data.extend(b"</lbl>");
  Ok(data)
}

const OPEN: &[u8] = b"<value_labels>";
const CLOSE: &[u8] = b"</value_labels>";
const END: &[u8] = b"</stata_dta>";

fn install(file: &mut File, blocks: &[Vec<u8>]) -> io::Result<()> {
  // Release 118 with no dataset label and no timestamp. The header and
  // 14-slot map fit in this prefix even for a single variable and no rows.
  let invalid = || {
    io::Error::new(
      io::ErrorKind::InvalidData,
      "unexpected release 118 label layout",
    )
  };
  let mut prefix = [0; 384];
  file.rewind()?;
  file.read_exact(&mut prefix)?;
  let marker = b"</header><map>";
  let map = prefix
    .windows(marker.len())
    .position(|w| w == marker)
    .ok_or_else(invalid)?
    + marker.len();
  let slot = |i: usize| -> io::Result<u64> {
    let pos = map + 8 * i;
    let bytes = prefix.get(pos..pos + 8).ok_or_else(invalid)?;
    Ok(u64::from_le_bytes(bytes.try_into().map_err(|_| invalid())?))
  };
  let eof = file.metadata()?.len();
  let tail = [OPEN, CLOSE, END].concat();
  let start = eof.checked_sub(tail.len() as u64).ok_or_else(invalid)?;
  if slot(11)? != start || slot(12)? != eof - END.len() as u64 || slot(13)? != eof {
    return Err(invalid());
  }
  file.seek(SeekFrom::Start(start))?;
  let mut actual = vec![0; tail.len()];
  file.read_exact(&mut actual)?;
  if actual != tail {
    return Err(invalid());
  }
  file.seek(SeekFrom::Start(start + OPEN.len() as u64))?;
  for block in blocks {
    file.write_all(block)?;
  }
  file.write_all(CLOSE)?;
  let end = file.stream_position()?;
  file.write_all(END)?;
  let length = file.stream_position()?;
  file.seek(SeekFrom::Start((map + 12 * 8) as u64))?;
  file.write_all(&end.to_le_bytes())?;
  file.write_all(&length.to_le_bytes())?;
  file.flush()
}

pub(super) fn write(file: &mut File, sets: &[ValueLabelSet]) -> Result<(), String> {
  if sets.is_empty() {
    return Ok(());
  }
  let blocks = sets.iter().map(block).collect::<Result<Vec<_>, _>>()?;
  install(file, &blocks).map_err(|e| e.to_string())
}
