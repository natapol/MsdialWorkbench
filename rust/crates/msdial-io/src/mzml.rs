//! mzML 1.1 (also inside `indexedmzML`), streamed: memory holds one scan's text at a time plus
//! the decoded peaks.
//!
//! Matches the C# reader (`RawDataHandler`) in everything that changes results, checked against
//! it with `rust/compat/compare.sh`: scans stably sorted by time and numbered in that order, `scan start time`
//! in seconds divided by 60, a scan without a polarity term left `Undefined`, 32-bit arrays widened,
//! peaks kept in file order.
//!
//! Known difference: the C# reader finds no scans in a file whose `<fileContent>` is empty
//! (`<fileContent/>`), which mzML allows. This reader reads such a file. Instrument converters
//! always fill `fileContent`, so real data is not affected.

use crate::{has_extension, RawReader};
use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use flate2::read::ZlibDecoder;
use msdial_core::search::compare_f64;
use msdial_core::{Measurement, Peak, Polarity, RawSpectrum};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::io::{BufRead, Read};
use std::path::Path;

pub struct MzmlReader;

impl RawReader for MzmlReader {
    fn name(&self) -> &'static str {
        "mzML"
    }

    fn claims(&self, path: &Path) -> bool {
        has_extension(path, "mzml")
    }

    fn read(&self, path: &Path) -> Result<Measurement> {
        let reader = Reader::from_file(path).with_context(|| format!("{}: cannot open", path.display()))?;
        parse(reader).with_context(|| format!("{}: not a readable mzML file", path.display()))
    }
}

/// Read an mzML document from any buffered source.
pub fn read_from<R: BufRead>(source: R) -> Result<Measurement> {
    parse(Reader::from_reader(source))
}

#[derive(Clone, Copy, PartialEq)]
enum ArrayKind {
    Mz,
    Intensity,
    Other,
}

#[derive(Clone, Copy, PartialEq)]
enum Compression {
    None,
    Zlib,
}

struct ArrayState {
    bits: u8,
    compression: Compression,
    kind: ArrayKind,
    text: Vec<u8>,
}

#[derive(Default)]
struct SpectrumState {
    ms_level: u32,
    polarity: Option<Polarity>,
    time: Option<f64>,
    mz: Option<Vec<f64>>,
    intensity: Option<Vec<f64>>,
}

fn parse<R: BufRead>(mut reader: Reader<R>) -> Result<Measurement> {
    let mut buf = Vec::new();
    let mut spectra = Vec::new();
    let mut spectrum: Option<SpectrumState> = None;
    let mut array: Option<ArrayState> = None;
    let mut in_binary = false;
    // Inside <chromatogram>: its arrays and terms are not a scan's.
    let mut chromatogram_depth = 0usize;

    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| anyhow!("XML error at byte {}: {e}", reader.buffer_position()))?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let is_empty = matches!(event, Event::Empty(_));
                let name = e.local_name();
                let name = name.as_ref();
                if name == "chromatogram" {
                    if !is_empty {
                        chromatogram_depth += 1;
                    }
                } else if chromatogram_depth > 0 {
                    // skip
                } else if name == "spectrum" {
                    spectrum = Some(SpectrumState::default());
                    if is_empty {
                        finish_spectrum(&mut spectra, spectrum.take().unwrap())?;
                    }
                } else if let Some(s) = spectrum.as_mut() {
                    match name {
                        "binaryDataArray" => {
                            array = Some(ArrayState { bits: 64, compression: Compression::None, kind: ArrayKind::Other, text: Vec::new() });
                        }
                        "binary" => in_binary = !is_empty,
                        "cvParam" => apply_term(e, s, array.as_mut())?,
                        _ => {}
                    }
                }
            }
            Event::Text(ref t) if in_binary => {
                if let Some(a) = array.as_mut() {
                    a.text.extend_from_slice(t.as_bytes());
                }
            }
            Event::End(ref e) => {
                let name = e.local_name();
                let name = name.as_ref();
                if name == "chromatogram" {
                    chromatogram_depth = chromatogram_depth.saturating_sub(1);
                } else if chromatogram_depth > 0 {
                    // skip
                } else if name == "binary" {
                    in_binary = false;
                } else if name == "binaryDataArray" {
                    if let (Some(a), Some(s)) = (array.take(), spectrum.as_mut()) {
                        let values = decode_array(&a)?;
                        match a.kind {
                            ArrayKind::Mz => s.mz = Some(values),
                            ArrayKind::Intensity => s.intensity = Some(values),
                            ArrayKind::Other => {}
                        }
                    }
                } else if name == "spectrum" {
                    if let Some(s) = spectrum.take() {
                        finish_spectrum(&mut spectra, s)?;
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    // The C# reader hands scans over in time order, stably sorted, and numbers them after sorting:
    // in a file whose times go backwards, scan ID n is the n-th scan by time, not by position.
    spectra.sort_by(|a, b| compare_f64(a.scan_start_time, b.scan_start_time));
    for (position, spectrum) in spectra.iter_mut().enumerate() {
        spectrum.index = position;
    }
    Ok(Measurement { spectra })
}

fn finish_spectrum(spectra: &mut Vec<RawSpectrum>, s: SpectrumState) -> Result<()> {
    let index = spectra.len();
    let mz = s.mz.unwrap_or_default();
    let intensity = s.intensity.unwrap_or_default();
    if mz.len() != intensity.len() {
        bail!("scan {index}: {} m/z values but {} intensities", mz.len(), intensity.len());
    }
    spectra.push(RawSpectrum {
        index,
        ms_level: s.ms_level,
        polarity: s.polarity.unwrap_or(Polarity::Undefined),
        scan_start_time: s.time.unwrap_or(0.0),
        peaks: mz.into_iter().zip(intensity).map(|(mz, intensity)| Peak { mz, intensity }).collect(),
    });
    Ok(())
}

fn attribute(e: &BytesStart, key: &str) -> Result<Option<String>> {
    match e.try_get_attribute(key)? {
        Some(a) => Ok(Some(a.value.into_owned())),
        None => Ok(None),
    }
}

/// Apply one controlled-vocabulary term to the scan or, inside a binary array, to the array.
fn apply_term(e: &BytesStart, s: &mut SpectrumState, array: Option<&mut ArrayState>) -> Result<()> {
    let Some(accession) = attribute(e, "accession")? else { return Ok(()) };
    if let Some(a) = array {
        match accession.as_str() {
            "MS:1000521" => a.bits = 32,
            "MS:1000523" => a.bits = 64,
            "MS:1000576" => a.compression = Compression::None,
            "MS:1000574" => a.compression = Compression::Zlib,
            "MS:1000514" => a.kind = ArrayKind::Mz,
            "MS:1000515" => a.kind = ArrayKind::Intensity,
            // Numpress and the other compressions: refusing beats returning wrong numbers.
            "MS:1002312" | "MS:1002313" | "MS:1002314" | "MS:1002746" | "MS:1002747" | "MS:1002748" | "MS:1003088"
            | "MS:1003089" | "MS:1003090" => {
                bail!("binary compression {accession} is not supported; convert the file with zlib or no compression")
            }
            _ => {}
        }
        return Ok(());
    }
    match accession.as_str() {
        "MS:1000511" => {
            let value = attribute(e, "value")?.unwrap_or_default();
            s.ms_level = value.trim().parse().with_context(|| format!("ms level '{value}'"))?;
        }
        "MS:1000130" => s.polarity = Some(Polarity::Positive),
        "MS:1000129" => s.polarity = Some(Polarity::Negative),
        "MS:1000016" => {
            let value = attribute(e, "value")?.unwrap_or_default();
            let time: f64 = value.trim().parse().with_context(|| format!("scan start time '{value}'"))?;
            let unit = attribute(e, "unitAccession")?.or(attribute(e, "unitName")?).unwrap_or_default();
            s.time = Some(match unit.as_str() {
                "UO:0000010" | "second" => time / 60.0,
                _ => time,
            });
        }
        _ => {}
    }
    Ok(())
}

fn decode_array(a: &ArrayState) -> Result<Vec<f64>> {
    let text: Vec<u8> = a.text.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut bytes = base64::engine::general_purpose::STANDARD.decode(&text).context("binary array is not valid base64")?;
    if a.compression == Compression::Zlib {
        let mut out = Vec::with_capacity(bytes.len() * 4);
        ZlibDecoder::new(bytes.as_slice()).read_to_end(&mut out).context("binary array is not valid zlib")?;
        bytes = out;
    }
    let width = (a.bits / 8) as usize;
    if bytes.len() % width != 0 {
        bail!("binary array of {} bytes is not a whole number of {}-bit values", bytes.len(), a.bits);
    }
    Ok(match a.bits {
        32 => bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()) as f64).collect(),
        _ => bytes.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use std::io::Write;

    fn array(values: &[f64], bits: u8, zlib: bool, kind: &str) -> String {
        let mut raw = Vec::new();
        for v in values {
            if bits == 32 {
                raw.extend_from_slice(&(*v as f32).to_le_bytes());
            } else {
                raw.extend_from_slice(&v.to_le_bytes());
            }
        }
        if zlib {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(&raw).unwrap();
            raw = z.finish().unwrap();
        }
        let precision = if bits == 32 { "MS:1000521" } else { "MS:1000523" };
        let compression = if zlib { "MS:1000574" } else { "MS:1000576" };
        let kind = if kind == "mz" { "MS:1000514" } else { "MS:1000515" };
        format!(
            r#"<binaryDataArray><cvParam accession="{precision}"/><cvParam accession="{compression}"/><cvParam accession="{kind}"/><binary>{}</binary></binaryDataArray>"#,
            STANDARD.encode(raw)
        )
    }

    #[test]
    fn sorts_scans_by_time_and_converts_seconds() {
        let xml = format!(
            r#"<?xml version="1.0"?><indexedmzML><mzML><run><spectrumList>
            <spectrum index="7"><cvParam accession="MS:1000511" value="1"/><cvParam accession="MS:1000129"/>
              <scanList><scan><cvParam accession="MS:1000016" value="90" unitAccession="UO:0000010"/></scan></scanList>
              <binaryDataArrayList>{}{}</binaryDataArrayList></spectrum>
            <spectrum index="3"><cvParam accession="MS:1000511" value="2"/>
              <scanList><scan><cvParam accession="MS:1000016" value="0.5" unitAccession="UO:0000031"/></scan></scanList>
              <binaryDataArrayList>{}{}</binaryDataArrayList></spectrum>
            </spectrumList><chromatogramList><chromatogram><binaryDataArrayList>{}</binaryDataArrayList></chromatogram></chromatogramList>
            </run></mzML></indexedmzML>"#,
            array(&[100.5, 200.25], 32, true, "mz"),
            array(&[1.0, 2.0], 64, false, "int"),
            array(&[], 64, false, "mz"),
            array(&[], 64, false, "int"),
            array(&[9.0], 64, false, "mz"),
        );
        let m = read_from(xml.as_bytes()).unwrap();
        assert_eq!(m.spectra.len(), 2);
        // Sorted by time and numbered after sorting, as the C# reader does.
        let s = &m.spectra[0];
        assert_eq!((s.index, s.ms_level, s.polarity, s.scan_start_time), (0, 2, Polarity::Undefined, 0.5));
        let s = &m.spectra[1];
        assert_eq!((s.index, s.ms_level, s.polarity, s.scan_start_time), (1, 1, Polarity::Negative, 1.5));
        assert_eq!(s.peaks, vec![Peak { mz: 100.5, intensity: 1.0 }, Peak { mz: 200.25, intensity: 2.0 }]);
    }

    #[test]
    fn seconds_are_divided_by_sixty() {
        let xml = r#"<mzML><spectrum><cvParam accession="MS:1000016" value="0.78" unitName="second"/></spectrum></mzML>"#;
        assert_eq!(read_from(xml.as_bytes()).unwrap().spectra[0].scan_start_time, 0.78 / 60.0);
    }

    #[test]
    fn refuses_numpress() {
        let xml = r#"<mzML><spectrum><binaryDataArray><cvParam accession="MS:1002312"/></binaryDataArray></spectrum></mzML>"#;
        assert!(read_from(xml.as_bytes()).is_err());
    }
}
