//! Extracted ion chromatograms on the retention-time axis.
//!
//! Port of `CompMs.MsdialCore.DataObj.RetentionTimeTypedSpectra.GetMs1ExtractedChromatogram_temp2`
//! and `CompMs.MsdialCore.DataObj.Spectrum.RetrieveBin`. Peak spotting builds every chromatogram it
//! looks at with these, so they are the first stage ported.

use crate::model::{Polarity, RawSpectrum};
use crate::search::{compare_f64, lower_bound, upper_bound};

/// One point of a chromatogram: `ValuePeak`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EicPoint {
    /// The scan's position in the file (`RawSpectrum::index`).
    pub id: usize,
    /// Retention time, minutes.
    pub time: f64,
    /// The m/z of the most intense peak in the window, or the target m/z when the window is empty.
    pub mz: f64,
    /// The summed intensity of every peak in the window.
    pub intensity: f64,
}

/// The scans of one ion mode, ordered by retention time, ready to cut chromatograms from.
pub struct RetentionTimeSpectra<'a> {
    /// Stably sorted by scan start time, as C#'s `OrderBy`: scans with equal times keep file order.
    spectra: Vec<&'a RawSpectrum>,
    polarity: Polarity,
}

impl<'a> RetentionTimeSpectra<'a> {
    /// `polarity` is the run's ion mode; scans of any other polarity, including `Undefined`, are
    /// never part of a chromatogram.
    pub fn new(spectra: &'a [RawSpectrum], polarity: Polarity) -> Self {
        let mut sorted: Vec<&RawSpectrum> = spectra.iter().collect();
        sorted.sort_by(|a, b| compare_f64(a.scan_start_time, b.scan_start_time)); // stable
        Self { spectra: sorted, polarity }
    }

    /// The MS1 chromatogram of `mz ± tolerance` between `start` and `end` minutes, inclusive.
    pub fn ms1_extracted_chromatogram(&self, mz: f64, tolerance: f64, start: f64, end: f64) -> Vec<EicPoint> {
        let rt = |s: &&RawSpectrum, t: &f64| compare_f64(s.scan_start_time, *t);
        let first = lower_bound(&self.spectra, start, 0, self.spectra.len(), rt);
        let last = upper_bound(&self.spectra, end, first, self.spectra.len(), rt);
        self.spectra[first..last]
            .iter()
            .filter(|s| s.ms_level == 1 && s.polarity == self.polarity)
            .map(|s| {
                let bin = retrieve_bin(s, mz, tolerance);
                EicPoint { id: s.index, time: s.scan_start_time, mz: bin.base_peak_mz, intensity: bin.summed_intensity }
            })
            .collect()
    }
}

/// What one scan holds within an m/z window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bin {
    pub base_peak_mz: f64,
    pub base_peak_intensity: f64,
    pub summed_intensity: f64,
}

/// Sum the peaks of `spectrum` within `mz ± tolerance` (`Spectrum.RetrieveBin`).
///
/// Bisects to the first peak at or above `mz - tolerance`, then walks up until a peak passes
/// `mz + tolerance`. Like the C#, it relies on the peaks being sorted by m/z and does not sort them:
/// a file storing them in another order gives a different (usually empty) result, in both.
pub fn retrieve_bin(spectrum: &RawSpectrum, mz: f64, tolerance: f64) -> Bin {
    let peaks = &spectrum.peaks;
    let lower = mz - tolerance;
    let upper = mz + tolerance;
    let first = lower_bound(peaks, lower, 0, peaks.len(), |p, t| compare_f64(p.mz, *t));
    let mut bin = Bin { base_peak_mz: mz, base_peak_intensity: 0.0, summed_intensity: 0.0 };
    for peak in &peaks[first..] {
        if peak.mz > upper {
            break;
        }
        bin.summed_intensity += peak.intensity;
        if bin.base_peak_intensity < peak.intensity {
            bin.base_peak_intensity = peak.intensity;
            bin.base_peak_mz = peak.mz;
        }
    }
    bin
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Peak;

    fn scan(index: usize, rt: f64, level: u32, polarity: Polarity, peaks: &[(f64, f64)]) -> RawSpectrum {
        RawSpectrum {
            index,
            ms_level: level,
            polarity,
            scan_start_time: rt,
            peaks: peaks.iter().map(|&(mz, intensity)| Peak { mz, intensity }).collect(),
        }
    }

    #[test]
    fn sums_the_window_and_reports_the_base_peak() {
        let s = scan(0, 1.0, 1, Polarity::Positive, &[(99.0, 5.0), (100.0, 2.0), (100.005, 7.0), (100.02, 9.0)]);
        let bin = retrieve_bin(&s, 100.0, 0.01);
        assert_eq!(bin.summed_intensity, 9.0);
        assert_eq!(bin.base_peak_mz, 100.005);
    }

    #[test]
    fn an_empty_window_reports_the_target() {
        let s = scan(0, 1.0, 1, Polarity::Positive, &[(50.0, 1.0)]);
        let bin = retrieve_bin(&s, 100.0, 0.01);
        assert_eq!((bin.summed_intensity, bin.base_peak_mz), (0.0, 100.0));
    }

    #[test]
    fn keeps_ms1_of_the_ion_mode_in_time_order() {
        let scans = vec![
            scan(0, 2.0, 1, Polarity::Positive, &[(100.0, 1.0)]),
            scan(1, 1.0, 1, Polarity::Positive, &[(100.0, 2.0)]),
            scan(2, 1.0, 2, Polarity::Positive, &[(100.0, 4.0)]),
            scan(3, 1.5, 1, Polarity::Negative, &[(100.0, 8.0)]),
            scan(4, 1.5, 1, Polarity::Undefined, &[(100.0, 16.0)]),
        ];
        let eic = RetentionTimeSpectra::new(&scans, Polarity::Positive).ms1_extracted_chromatogram(100.0, 0.01, 0.0, f64::MAX);
        let ids: Vec<usize> = eic.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![1, 0]);
    }

    #[test]
    fn the_time_range_is_inclusive() {
        let scans: Vec<_> = (0..5).map(|i| scan(i, i as f64, 1, Polarity::Positive, &[])).collect();
        let eic = RetentionTimeSpectra::new(&scans, Polarity::Positive).ms1_extracted_chromatogram(1.0, 0.1, 1.0, 3.0);
        assert_eq!(eic.iter().map(|p| p.id).collect::<Vec<_>>(), vec![1, 2, 3]);
    }
}
