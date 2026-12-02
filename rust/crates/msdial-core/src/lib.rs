//! MS-DIAL data model and algorithms.
//!
//! Every algorithm here is a port of a named C# method and must give the same result for the same
//! input, number for number. The doc comment of each says which method it ports; when the C# code
//! has a quirk that changes results, the port keeps it and says so, because changing results is a
//! decision for MS-DIAL as a whole, not for the port.
//!
//! This crate does no I/O: readers live in `msdial-io`, commands in `msdial-cli`.

pub mod eic;
pub mod format;
pub mod model;
pub mod search;

pub use model::{AcquisitionType, Measurement, Peak, Polarity, RawSpectrum};
