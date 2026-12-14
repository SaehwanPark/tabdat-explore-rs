//! Publish completed output from an exclusive sibling file.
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
  pub fn create(parent: &Path, name: &str) -> io::Result<(Self, std::fs::File)> {
    for _ in 0..100 {
      let serial = SEQUENCE.fetch_add(1, Ordering::Relaxed);
      let path = parent.join(format!(
        ".tabdat-{name}-{}-{serial}.tmp",
        std::process::id()
      ));
      let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
      {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
        Err(e) => return Err(e),
      };
      return Ok((Self(path), file));
    }
    Err(io::Error::new(
      io::ErrorKind::AlreadyExists,
      "could not allocate an exclusive sibling stage",
    ))
  }

  pub fn write(parent: &Path, name: &str, contents: &str) -> io::Result<Self> {
    let (stage, mut file) = Self::create(parent, name)?;
    file.write_all(contents.as_bytes())?;
    file.flush()?;
    Ok(stage)
  }

  pub fn replace(&self, target: &Path) -> io::Result<()> {
    std::fs::rename(&self.0, target)
  }

  pub fn publish(&self, target: &Path) -> io::Result<()> {
    std::fs::hard_link(&self.0, target)
  }
}
