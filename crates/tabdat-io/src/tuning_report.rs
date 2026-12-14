//! Default, never-overwritten tuning reports for CV regression.
use crate::staging::Stage;
use std::{
  fs, io,
  path::{Path, PathBuf},
};

fn report_stem(command: &str, outcome: &str, predictors: &[String]) -> String {
  let mut stem = String::from("tuning_report");
  for (i, part) in [command, outcome]
    .into_iter()
    .chain(predictors.iter().map(String::as_str))
    .enumerate()
  {
    stem.push(if i == 0 { '_' } else { '-' });
    for ch in part.chars() {
      if stem.len() >= 200 {
        return stem;
      }
      stem.push(if ch.is_alphanumeric() || matches!(ch, '-' | '_') {
        ch
      } else {
        '_'
      });
    }
    if stem.len() >= 200 {
      return stem;
    }
  }
  stem
}

/// The current directory is the workspace of the CLI. Keep the legacy name
/// for ordinary identifiers, leaving room for an exclusive numbered suffix.
pub fn publish_tuning_report(
  command: &str,
  outcome: &str,
  predictors: &[String],
  text: &str,
) -> io::Result<PathBuf> {
  publish_in(
    Path::new("artifacts"),
    &report_stem(command, outcome, predictors),
    text,
  )
}

fn publish_in(parent: &Path, stem: &str, text: &str) -> io::Result<PathBuf> {
  match fs::create_dir(parent) {
    Ok(()) => (),
    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
    Err(e) => return Err(e),
  }
  if !fs::symlink_metadata(parent)?.is_dir() {
    return Err(io::Error::other(
      "artifacts must be a directory and cannot be a symlink",
    ));
  }
  let stage = Stage::write(parent, "tuning", text)?;
  for index in 1..=10_000 {
    let filename = if index == 1 {
      format!("{stem}.txt")
    } else {
      format!("{stem}-{index}.txt")
    };
    let path = parent.join(filename);
    match stage.publish(&path) {
      Ok(()) => return Ok(path),
      Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
      Err(e) => return Err(e),
    }
  }
  Err(io::Error::new(
    io::ErrorKind::AlreadyExists,
    "all 10000 report names are occupied",
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn slugs_stay_in_one_directory_and_fit_long_unicode_identifiers() {
    assert_eq!(
      report_stem("cv", "a/b", &["β".into(), "..".into()]),
      "tuning_report_cv-a_b-β-__"
    );
    let name = report_stem("cv", "y", &["한".repeat(500)]);
    assert!(name.len() <= 203 && name.ends_with('한'));
  }

  #[test]
  fn concurrent_reports_never_overwrite_existing_entries_or_leave_temporary_files() {
    let parent = std::env::temp_dir().join(format!("tabdat-cv-reports-{}", std::process::id()));
    fs::create_dir(&parent).unwrap();
    let first = parent.join("a.txt");
    fs::write(&first, "original").unwrap();
    fs::create_dir(parent.join("a-2.txt")).unwrap();
    std::thread::scope(|scope| {
      let handles = (0..6)
        .map(|i| {
          scope.spawn({
            let parent = &parent;
            move || publish_in(parent, "a", &i.to_string()).unwrap()
          })
        })
        .collect::<Vec<_>>();
      for (i, t) in handles.into_iter().enumerate() {
        let path = t.join().unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), i.to_string());
      }
    });
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 8);
    assert_eq!(fs::read_to_string(&first).unwrap(), "original");
    assert!(publish_in(&first, "a", "error").is_err());
    #[cfg(unix)]
    {
      let link = parent.join("link");
      std::os::unix::fs::symlink(&parent, &link).unwrap();
      assert!(publish_in(&link, "a", "error").is_err());
      assert!(!parent.join("a-9.txt").exists());
    }
    fs::remove_dir_all(&parent).unwrap();
  }
}
