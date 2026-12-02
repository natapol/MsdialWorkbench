//! The measured data, as every reader hands it over. Mirrors `CompMs.Common.DataObj.RawSpectrum`.

use std::fmt;
use std::str::FromStr;

/// `CompMs.Common.Enum.ScanPolarity`. A scan whose file gives no polarity is `Undefined`, and the
/// chromatogram builders, which keep only scans of the run's ion mode, never include it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    Undefined,
    Positive,
    Negative,
}

/// `CompMs.Common.Enum.AcquisitionType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcquisitionType {
    Dda,
    Swath,
    Aif,
    None,
}

impl FromStr for AcquisitionType {
    type Err = String;

    /// Case-insensitive, as C#'s `Enum.TryParse(value, ignoreCase: true)`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dda" => Ok(Self::Dda),
            "swath" => Ok(Self::Swath),
            "aif" => Ok(Self::Aif),
            "none" => Ok(Self::None),
            _ => Err(format!("'{s}' is not an acquisition type. Use DDA, SWATH, AIF or None.")),
        }
    }
}

impl fmt::Display for AcquisitionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Dda => "DDA",
            Self::Swath => "SWATH",
            Self::Aif => "AIF",
            Self::None => "None",
        })
    }
}

/// One centroid: `RawPeakElement`. Both values are doubles whatever the file stored; a 32-bit
/// array is widened, exactly as the C# reader does, so sums agree to the last bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub mz: f64,
    pub intensity: f64,
}

/// One scan.
#[derive(Clone, Debug, PartialEq)]
pub struct RawSpectrum {
    /// The 0-based position of the scan after the reader has stably sorted the scans by time. NOT
    /// the mzML `index` attribute: the C# reader numbers scans this way, and output scan IDs are
    /// this number.
    pub index: usize,
    pub ms_level: u32,
    pub polarity: Polarity,
    /// Minutes. A reader converts seconds with `seconds / 60.0` (not `* (1.0 / 60.0)`, which
    /// differs in the last bit for about one value in ten).
    pub scan_start_time: f64,
    /// In the order the file stores them. Not sorted: the C# reader does not sort, and the
    /// algorithms binary-search this as if it were sorted. See `crate::eic`.
    pub peaks: Vec<Peak>,
}

/// Everything read from one raw data file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measurement {
    pub spectra: Vec<RawSpectrum>,
}
