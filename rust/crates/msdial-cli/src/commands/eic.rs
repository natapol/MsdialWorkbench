//! `msdial eic raw`: port of `MSDIALCUI eic raw` (`CompMs.App.MsdialConsole.Process.EicProcess.RunRaw`).
//!
//! Writes the MS1 extracted ion chromatogram of each target to one CSV:
//! `ScanId,RT,TargetMz,Tolerance,Intensity`, byte for byte as the C# command does.
//! (`eic project` reads MS-DIAL project files and is not ported yet.)

use super::{CliCommand, CSHARP_MINUS_ONE};
use anyhow::{Context, Result};
use clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use msdial_core::eic::RetentionTimeSpectra;
use msdial_core::format::dotnet_f64;
use msdial_core::{AcquisitionType, Polarity};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

pub struct Eic;

/// What the C# console writes between lines: `Environment.NewLine`.
const NEWLINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

const USAGE: &str = "msdial eic raw -i <input file> -o <output csv> --target <mz> <tolerance> [--target <mz> <tolerance> ...] [--acquisitiontype DDA|SWATH|AIF|None]";

impl CliCommand for Eic {
    fn name(&self) -> &'static str {
        "eic"
    }

    fn definition(&self) -> Command {
        Command::new("eic").about("Export extracted ion chromatograms").subcommand_required(true).subcommand(
            Command::new("raw")
                .about("Export EICs from a raw data file")
                .arg(Arg::new("input").short('i').long("input").required(true).value_parser(value_parser!(PathBuf)))
                .arg(Arg::new("output").short('o').long("output").required(true).value_parser(value_parser!(PathBuf)))
                .arg(
                    Arg::new("target")
                        .long("target")
                        .help("m/z and tolerance, in pairs. Either --target 195.0877 0.01 or --target 195.0877 --target 0.01")
                        .required(true)
                        .num_args(1..)
                        .action(ArgAction::Append)
                        .allow_negative_numbers(true)
                        .value_parser(value_parser!(f64)),
                )
                .arg(
                    Arg::new("acquisitiontype")
                        .long("acquisitiontype")
                        .default_value("DDA")
                        .value_parser(|s: &str| s.parse::<AcquisitionType>()),
                ),
        )
    }

    fn run(&self, matches: &ArgMatches) -> Result<u8> {
        let (_, raw) = matches.subcommand().expect("eic has a required subcommand");
        let input = raw.get_one::<PathBuf>("input").unwrap();
        let output = raw.get_one::<PathBuf>("output").unwrap();
        let values: Vec<f64> = raw.get_many::<f64>("target").unwrap().copied().collect();
        // Not used by the RT chromatogram, as in C#; parsed so an invalid value is refused alike.
        let _acquisition = raw.get_one::<AcquisitionType>("acquisitiontype").unwrap();

        if values.is_empty() || values.len() % 2 != 0 {
            eprintln!("{USAGE}");
            return Ok(CSHARP_MINUS_ONE);
        }
        let targets: Vec<(f64, f64)> = values.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        run_raw(input, output, &targets)
    }
}

fn run_raw(input: &Path, output: &Path, targets: &[(f64, f64)]) -> Result<u8> {
    let measurement = msdial_io::open(input)?;
    if measurement.spectra.is_empty() {
        eprintln!("No raw spectra were found.");
        return Ok(CSHARP_MINUS_ONE);
    }
    if let Some(folder) = output.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).with_context(|| format!("{}: cannot create the folder", folder.display()))?;
    }

    // EicProcess.WriteRawCsv: the ion mode is the first MS1 scan's, Positive unless it is Negative.
    let first_ms1 = measurement.spectra.iter().find(|s| s.ms_level == 1);
    let ion_mode = match first_ms1.map(|s| s.polarity) {
        Some(Polarity::Negative) => Polarity::Negative,
        _ => Polarity::Positive,
    };
    let spectra = RetentionTimeSpectra::new(&measurement.spectra, ion_mode);

    let file = File::create(output).with_context(|| format!("{}: cannot write", output.display()))?;
    let mut w = BufWriter::new(file);
    write!(w, "ScanId,RT,TargetMz,Tolerance,Intensity{NEWLINE}")?;
    for &(mz, tolerance) in targets {
        let (mz_text, tolerance_text) = (dotnet_f64(mz), dotnet_f64(tolerance));
        for point in spectra.ms1_extracted_chromatogram(mz, tolerance, 0.0, f64::MAX) {
            write!(w, "{},{},{},{},{}{NEWLINE}", point.id, dotnet_f64(point.time), mz_text, tolerance_text, dotnet_f64(point.intensity))?;
        }
    }
    w.flush()?;
    Ok(0)
}
