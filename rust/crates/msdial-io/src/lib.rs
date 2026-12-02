//! Raw data readers.
//!
//! # Adding a format
//!
//! 1. Write a module with a unit struct that implements [`RawReader`].
//! 2. Add it to [`READERS`].
//!
//! [`open`] then picks it for every file it claims; nothing else changes. A reader hands over a
//! [`Measurement`] exactly as the C# `RawDataAccess` would: scans stably sorted by time and
//! numbered in that order, times in minutes, peaks as stored (not sorted), 32-bit values widened
//! to `f64`. Check a new reader against the C# console with `rust/compat/compare.sh`.

use anyhow::{bail, Result};
use msdial_core::Measurement;
use std::path::Path;

pub mod mzml;

/// A raw data format.
pub trait RawReader: Sync {
    /// Short name for messages, e.g. "mzML".
    fn name(&self) -> &'static str;

    /// True when this reader reads `path`. Decided from the name; it is not asked to open the file.
    fn claims(&self, path: &Path) -> bool;

    fn read(&self, path: &Path) -> Result<Measurement>;
}

/// Every format the port reads, in the order they are asked.
pub static READERS: &[&dyn RawReader] = &[&mzml::MzmlReader];

/// The reader for `path`, if any.
pub fn reader_for(path: &Path) -> Option<&'static dyn RawReader> {
    READERS.iter().copied().find(|reader| reader.claims(path))
}

/// Read `path` with the reader that claims it.
pub fn open(path: &Path) -> Result<Measurement> {
    match reader_for(path) {
        Some(reader) => reader.read(path),
        None => {
            let known: Vec<_> = READERS.iter().map(|reader| reader.name()).collect();
            bail!("{}: no reader for this file type. Readable: {}.", path.display(), known.join(", "))
        }
    }
}

/// True when the extension of `path` is `ext`, ignoring case.
pub(crate) fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(ext))
}
