//! Publish completed text by linking a closed, exclusive sibling file.
use std::{
  fs::OpenOptions,
  io::{self, Write},
  path::{Path, PathBuf},
  sync::atomic::{AtomicU64, Ordering},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) struct Stage(PathBuf);
impl Drop for Stage {
  fn drop(&mut self) {
    let _ = std::fs::remove_file(&self.0);
  }
}

impl Stage {
  pub fn write(parent: &Path, name: &str, contents: &str) -> io::Result<Self> {
    for _ in 0..100 {
      let serial = SEQUENCE.fetch_add(1, Ordering::Relaxed);
      let path = parent.join(format!(
        ".tabdat-{name}-{}-{serial}.tmp",
        std::process::id()
      ));
      let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
        Err(e) => return Err(e),
      };
      let stage = Self(path);
      let result = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.flush());
      drop(file);
      result?;
      return Ok(stage);
    }
    Err(io::Error::new(
      io::ErrorKind::AlreadyExists,
      "could not allocate an exclusive sibling stage",
    ))
  }

  pub fn publish(&self, target: &Path) -> io::Result<()> {
    std::fs::hard_link(&self.0, target)
  }
}
