use std::cell::RefCell;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::rc::Rc;

use dta::stata::dta::{byte_order::ByteOrder, release::Release};

/// Look ahead on the same file before the decoder allocates buffers from
/// declared metadata lengths.
#[derive(Clone)]
pub(super) struct StataFile {
  reader: Rc<RefCell<BufReader<File>>>,
  size: u64,
}

impl Read for StataFile {
  fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
    self.reader.borrow_mut().read(bytes)
  }
}

impl Seek for StataFile {
  fn seek(&mut self, destination: SeekFrom) -> io::Result<u64> {
    self.reader.borrow_mut().seek(destination)
  }
}

impl StataFile {
  pub(super) fn new(file: File) -> io::Result<Self> {
    let size = file.metadata()?.len();
    Ok(Self {
      reader: Rc::new(RefCell::new(BufReader::new(file))),
      size,
    })
  }

  pub(super) fn size(&self) -> u64 {
    self.size
  }

  fn inspect(&mut self, check: impl FnOnce(&mut Self) -> io::Result<()>) -> io::Result<()> {
    let position = self.stream_position()?;
    let result = check(self);
    self.seek(SeekFrom::Start(position))?;
    result
  }

  pub(super) fn check_expansion_fields(
    &mut self,
    release: Release,
    order: ByteOrder,
  ) -> io::Result<()> {
    if release < Release::V105 {
      return Ok(());
    }
    self.inspect(|file| {
      loop {
        let mut kind = [0];
        file.read_exact(&mut kind)?;
        let length = if release < Release::V110 {
          let mut bytes = [0; 2];
          file.read_exact(&mut bytes)?;
          match order {
            ByteOrder::BigEndian => u16::from_be_bytes(bytes).into(),
            ByteOrder::LittleEndian => u16::from_le_bytes(bytes).into(),
          }
        } else {
          file.read_length(order)?
        };
        if kind[0] == 0 {
          return Ok(());
        }
        file.check_remaining(length)?;
        file.seek(SeekFrom::Current(i64::from(length)))?;
      }
    })
  }

  pub(super) fn check_label_length(
    &mut self,
    release: Release,
    order: ByteOrder,
    first: bool,
  ) -> io::Result<()> {
    // V102–V107 value tables have a 16-bit entry count and fixed-width entries.
    if release < Release::V108 {
      return Ok(());
    }
    self.inspect(|file| {
      if release.is_xml_like() {
        if first {
          let mut section = [0; b"<value_labels>".len()];
          file.read_exact(&mut section)?;
          if &section != b"<value_labels>" {
            return Err(io::Error::new(
              io::ErrorKind::InvalidData,
              "invalid Stata value-label section",
            ));
          }
        }
        let mut tag = [0; b"<lbl>".len()];
        file.read_exact(&mut tag)?;
        // The decoder checks the closing section tag before allocating.
        if &tag != b"<lbl>" {
          return Ok(());
        }
      } else if file.stream_position()? == file.size {
        return Ok(());
      }
      let length = file.read_length(order)?;
      file.check_remaining(length)
    })
  }

  fn read_length(&mut self, order: ByteOrder) -> io::Result<u32> {
    let mut bytes = [0; 4];
    self.read_exact(&mut bytes)?;
    Ok(match order {
      ByteOrder::BigEndian => u32::from_be_bytes(bytes),
      ByteOrder::LittleEndian => u32::from_le_bytes(bytes),
    })
  }

  fn check_remaining(&mut self, length: u32) -> io::Result<()> {
    if u64::from(length) > self.size.saturating_sub(self.stream_position()?) {
      return Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "Stata metadata length exceeds the available input",
      ));
    }
    Ok(())
  }
}
