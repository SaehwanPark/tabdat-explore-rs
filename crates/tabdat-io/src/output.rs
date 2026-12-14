use std::path::Path;
use tabdat_domain::RuntimeError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
  Parquet,
  Stata,
  Csv,
}

/// Validate format/replacement and create parents before backend persistence.
/// Each backend is responsible for how it publishes the completed file.
pub fn prepare_output_path(
  path: &Path,
  replace: bool,
  format: OutputFormat,
) -> Result<(), RuntimeError> {
  let extension = match format {
    OutputFormat::Parquet => "parquet",
    OutputFormat::Stata => "dta",
    OutputFormat::Csv => "csv",
  };
  let error = |stage| {
    let path = path.to_owned();
    match (format, stage) {
      (OutputFormat::Parquet | OutputFormat::Stata, OutputStage::Format) => {
        RuntimeError::SaveUnsupportedFormat { path }
      }
      (OutputFormat::Parquet | OutputFormat::Stata, OutputStage::Exists) => {
        RuntimeError::SaveTargetExists { path }
      }
      (OutputFormat::Parquet | OutputFormat::Stata, OutputStage::NotFile) => {
        RuntimeError::SaveTargetNotAFile { path }
      }
      (OutputFormat::Parquet | OutputFormat::Stata, OutputStage::Parent) => {
        RuntimeError::SaveParentFailed { path }
      }
      (OutputFormat::Csv, OutputStage::Format) => RuntimeError::ExportUnsupportedFormat { path },
      (OutputFormat::Csv, OutputStage::Exists) => RuntimeError::ExportTargetExists { path },
      (OutputFormat::Csv, OutputStage::NotFile) => RuntimeError::ExportTargetNotAFile { path },
      (OutputFormat::Csv, OutputStage::Parent) => RuntimeError::ExportParentFailed { path },
    }
  };
  if !path
    .extension()
    .and_then(|value| value.to_str())
    .is_some_and(|value| value.eq_ignore_ascii_case(extension))
  {
    return Err(error(OutputStage::Format));
  }
  if path.exists() {
    if !replace {
      return Err(error(OutputStage::Exists));
    }
    if !path.is_file() {
      return Err(error(OutputStage::NotFile));
    }
  }
  if let Some(parent) = path
    .parent()
    .filter(|parent| !parent.as_os_str().is_empty())
  {
    std::fs::create_dir_all(parent).map_err(|_| error(OutputStage::Parent))?;
  }
  Ok(())
}

#[derive(Clone, Copy)]
enum OutputStage {
  Format,
  Exists,
  NotFile,
  Parent,
}

struct ParquetStage(std::path::PathBuf);

impl Drop for ParquetStage {
  fn drop(&mut self) {
    let _ = std::fs::remove_file(self.0.join("draws.parquet"));
    let _ = std::fs::remove_dir(&self.0);
  }
}

/// DuckDB's COPY needs a filename. Reserve a private sibling directory so
/// even the temporary filename cannot collide with existing user data.
pub fn publish_parquet(
  path: &Path,
  write: impl FnOnce(&Path) -> Result<(), RuntimeError>,
) -> Result<(), RuntimeError> {
  use std::sync::atomic::{AtomicU64, Ordering};
  static SERIAL: AtomicU64 = AtomicU64::new(0);
  prepare_output_path(path, false, OutputFormat::Parquet)?;
  let parent = path.parent().unwrap_or(Path::new("."));
  let failed = || RuntimeError::SaveFailed {
    path: path.to_owned(),
  };
  let mut builder = std::fs::DirBuilder::new();
  #[cfg(unix)]
  std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
  for _ in 0..100 {
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    let dir = parent.join(format!(".tabdat-parquet-{}-{serial}", std::process::id()));
    match builder.create(&dir) {
      Ok(()) => {}
      Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
      Err(_) => return Err(failed()),
    }
    let stage = ParquetStage(dir);
    let file = stage.0.join("draws.parquet");
    write(&file)?;
    return std::fs::hard_link(&file, path).map_err(|e| {
      if e.kind() == std::io::ErrorKind::AlreadyExists {
        RuntimeError::SaveTargetExists {
          path: path.to_owned(),
        }
      } else {
        failed()
      }
    });
  }
  Err(failed())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::fs;

  #[test]
  fn posterior_parquet_cleans_partial_files_and_preserves_competing_writer() {
    let dir = std::env::temp_dir().join(format!(
      "tabdat-output-{}-{:?}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let target = dir.join("target.parquet");
    assert!(publish_parquet(&dir.join("target.txt"), |_| unreachable!()).is_err());
    assert!(
      publish_parquet(&target, |file| {
        fs::write(file, b"partial").unwrap();
        Err(RuntimeError::PredictFailed)
      })
      .is_err()
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let error = publish_parquet(&target, |file| {
      fs::write(file, b"ours").unwrap();
      fs::write(&target, b"theirs").unwrap();
      Ok(())
    })
    .unwrap_err();
    assert!(matches!(error, RuntimeError::SaveTargetExists { .. }));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    assert_eq!(fs::read(&target).unwrap(), b"theirs");
    fs::remove_file(&target).unwrap();
    fs::remove_dir(dir).unwrap();
  }
}
