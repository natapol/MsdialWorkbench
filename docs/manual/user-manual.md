# MS-DIAL command line: user manual

This manual is for people who process mass spectrometry data with the MS-DIAL 5 command line on
Linux or macOS (Windows works the same way). It covers installing, writing a method file, running
each command, and reading the results.

There are two programs:

| Program | What it is | Use it for |
| --- | --- | --- |
| `MSDIALCUI` | The MS-DIAL 5 console. Same code as the MS-DIAL 5 GUI. | Every processing step. This is the complete tool. |
| `msdial` | The Rust port, being built stage by stage. Gives byte-identical results to `MSDIALCUI` for what it covers. | The commands it already has (today: `eic raw`), when speed matters. |

Contents: [Install](#1-install) · [Quick start](#2-quick-start) · [Method files](#3-method-files) ·
[Input data](#4-input-data) · [Processing commands](#5-processing-commands) ·
[Results](#6-results) · [Other commands](#7-other-commands) · [The Rust `msdial`](#8-the-rust-msdial) ·
[Exit codes](#9-exit-codes) · [Troubleshooting](#10-troubleshooting)

---

## 1. Install

### MSDIALCUI

Download the file for your machine, or build it (see the developer manual):

| Machine | File |
| --- | --- |
| Linux, Intel/AMD 64-bit | `msdialcui-linux-x64.tar.gz` |
| Linux, ARM 64-bit (AWS Graviton, Ampere, Raspberry Pi 4/5) | `msdialcui-linux-arm64.tar.gz` |
| macOS, Intel | `msdialcui-osx-x64.tar.gz` |
| macOS, Apple silicon (M1 and later) | `msdialcui-osx-arm64.tar.gz` |

```sh
tar -xzf msdialcui-linux-x64.tar.gz
sudo install MSDIALCUI /usr/local/bin/      # or keep it anywhere and call it by its full path
MSDIALCUI --version
```

`MSDIALCUI` is one file and needs no .NET installation.

- **Linux** needs glibc 2.23 or later and OpenSSL (`libssl`), which every standard distribution
  and HPC system has. Only minimal container images lack OpenSSL: install `libssl3`
  (Debian/Ubuntu) or `openssl-libs` (RHEL/Fedora). Alpine (musl) is not supported.
- **macOS** quarantines a file downloaded with a browser. Clear it once:
  `xattr -d com.apple.quarantine MSDIALCUI`.
- **First start** unpacks the program once to `~/.net/MSDIALCUI/<build>/` (about 100 MB), which
  takes a few seconds; later starts reuse it. Set `DOTNET_BUNDLE_EXTRACT_BASE_DIR` to put it
  somewhere else, for example where the home directory is small or read-only. Each new version
  unpacks beside the old ones; delete `~/.net/MSDIALCUI` after upgrading to reclaim the space.

### msdial (Rust)

Download `msdial` for your machine, or build it (see the developer manual). It is one small
file. On Linux it is fully static and needs nothing installed, not even OpenSSL.

---

## 2. Quick start

An LC-MS run, from raw files to an aligned table:

```sh
mkdir myrun && cd myrun
mkdir raw                                   # put the .mzML files here
MSDIALCUI template lcms --ionmode Positive -o method.txt
```

Open `method.txt` and set what your data needs, at least `Minimum peak height` and, for
annotation, `MSP file path`. Near the top, uncomment the run settings:

```text
Input: raw
Output: results
Save project: true
```

Then:

```sh
MSDIALCUI lcms -m method.txt
```

`results/` then holds a peak list per file, the aligned result, a height matrix, an mzTab file
and, with `Save project: true`, an `.mdproject` the MS-DIAL 5 GUI can open.

---

## 3. Method files

A method file is plain text holding every setting of a run, one per line:

```text
# A comment: lines starting with # are ignored.
Minimum peak height: 1000
Ion mode: Positive
MSP file path: libraries/MSMS-Public-Pos.msp
```

### Rules

- `Key: value` or `Key = value`. The first `:` or `=` separates key and value.
- Keys are not case-sensitive. Spaces around keys and values are ignored.
- A value may be quoted: `MSP file path: "my libraries/pos.msp"`.
- A comment must be on its own line. Text after a value is part of the value.
- A key left blank (`MSP file path:`) or deleted keeps its built-in default.
- A key written twice: the last line wins, and the console says so.
- Relative paths are resolved against the folder of the method file, not the folder you run from.
  A run folder can therefore be moved or copied as a whole.
- Decimals use a point (`0.01`), whatever the computer's regional settings.

### Start from a template

Never write a method file from scratch. `template` writes one holding the built-in default of
every setting a mode uses, grouped in sections with the allowed choices listed:

```sh
MSDIALCUI template lcms   --ionmode Positive -o method.txt
MSDIALCUI template gcms   -o gcms.txt
MSDIALCUI template dims   --ionmode Negative -o dims-neg.txt
MSDIALCUI template imms   -o imms.txt
MSDIALCUI template lcimms -o lcimms.txt
```

`-o` is optional (without it the template is printed), and `--force` replaces an existing file.
The template is the complete, current list of keys for your version; this manual does not repeat
them. LC-MS sections: Data type, Data collection, Peak detection, Deconvolution, MSP-based
annotation, LBM-based annotation, Generated lipid library, Text-based annotation, Mass
recalibration, Alignment, Filtering, Retention time correction, Lipid retention-time check,
Console output.

### Run settings

Four keys say what to process and where to write. They can be in the method file, on the command
line, or both; **the command line wins**.

| Method-file key | Option | Meaning |
| --- | --- | --- |
| `Input` | `-i`, `--input` | Folder of raw data files, or a CSV listing them (section 4) |
| `Output` | `-o`, `--output` | Results folder; created if it does not exist |
| `Save project` | `-p`, `--project` | `true` or `false`: also save an `.mdproject` for the GUI |
| `Target m/z` | `-t`, `--target` | Process only this m/z (target mode). Not for `gcms` |

With all of them in the file, a run is `MSDIALCUI <mode> -m method.txt`, and the method file
documents the whole run. Command-line options are useful for reusing one method file:

```sh
MSDIALCUI lcms -m method.txt -i batch2 -o results-batch2
```

Method files without run settings keep working exactly as before:
`MSDIALCUI lcms -i raw -o results -m method.txt -p`.

### The key report

Every run writes `<method file name>.keys.json` beside the method file. It records what happened
to each key:

- **applied**: the run used it;
- **unrecognised**: no setting has this name in this mode. It had **no effect**, which usually
  means a misspelling or a key from another mode. The console also prints these;
- **unusable**: the key is known but its value could not be read (`Minimum peak height: high`).
  The run used the default instead and says so;
- **blank**: left empty, so the default applies.

Check the console output for "NO EFFECT" after editing a method file.

---

## 4. Input data

### Formats

On Linux and macOS: **mzML**, netCDF (`.cdf`), ABF (`.abf`) and MS-DIAL's own formats. Vendor
formats (Thermo `.raw`, Sciex `.wiff`/`.wiff2`, Agilent and Bruker `.d`, Waters, Shimadzu) need
vendor libraries that exist only for Windows: convert them to mzML first, for example with
ProteoWizard `msconvert` (peak picking on, 32- or 64-bit, zlib or no compression).

### A folder

`Input: raw` processes every supported file directly in `raw/` (not in subfolders). Each file is
a sample. Processing writes intermediate files (`.dcl`, `.pai2`, ...) **next to the raw files**,
so the folder must be writable.

### A list of files (analysis CSV)

To set sample types, classes, batches or injection order, list the files in a CSV and give the
CSV as the input:

```csv
file_path,file_name,file_type,class_id,acquisition_type,batch_order,analytical_order,factor
raw/QC_01.mzML,QC_01,QC,QC,DDA,1,1,1
raw/blank_01.mzML,blank_01,Blank,Blank,DDA,1,2,1
raw/ctrl_01.mzML,ctrl_01,Sample,Control,DDA,1,3,1
raw/treat_01.mzML,treat_01,Sample,Treated,DDA,1,4,1
```

Only `file_path` is required; columns can be in any order, and lines starting with `#` are
ignored. **A relative `file_path` is resolved against the folder you start the command from, not
the folder of the CSV** (unlike paths in a method file). Either run from the folder the paths are
relative to, as in the example (`cd myrun && MSDIALCUI lcms -m method.txt -i files.csv`), or write
absolute paths. `file_type` is `Sample`, `Standard`, `QC` or `Blank` (used by blank filtering and QC
normalization). An `analytical_order` that is missing or not a whole number from 1 up is replaced
by the row position, and a bad `batch_order` by 1; the console says which rows it changed.

---

## 5. Processing commands

| Command | Data |
| --- | --- |
| `lcms` | LC-MS and LC-MS/MS (DDA, SWATH/DIA, AIF) |
| `gcms` | GC-MS (EI) |
| `dims` | Direct infusion MS |
| `imms` | Ion mobility MS without LC |
| `lcimms` | LC-ion mobility-MS |

All take the same options:

```text
MSDIALCUI <mode> -m <method file> [-i <input>] [-o <output>] [-p [true|false]] [-t <m/z>]
```

`-m` is always required; the rest can come from the run settings. A run reads the files, detects
peaks, deconvolutes spectra, annotates against the libraries in the method file, aligns the files
(when there is more than one) and writes the results. Progress goes to the console.

**Mixed formats.** When the input mixes raw data formats (for example `.mzML` and `.cdf`), the
console asks whether to continue. When nobody can answer (a script, a scheduler, output
redirected to a file), it prints a warning and continues.

**Threads.** `Number of threads` in the method file (default 2) sets the processor use: LC-MS
processes half that many files in parallel (at least one), each with threads of its own. Set it
to the number of cores you want the run to use; a value of 0 or less is refused.

---

## 6. Results

In the output folder, for a run whose files were read at 2026-12-01 15:17:

| File | Contents |
| --- | --- |
| `<sample>.mdpeak` | Peak list of one file: every detected peak with RT, m/z, height, area, annotation |
| `<sample>.mdmsp` | MS/MS spectra of those peaks, in MSP format |
| `AlignResult-202612011517.mdalign` | Aligned peak table across all files |
| `AlignResult-202612011517_Height.txt` | Height matrix: one row per aligned peak, one column per file, with the sample metadata in the header rows. Opens in Excel or R |
| `AlignResult-202612011517.mdmsp` | Representative MS/MS spectrum of each aligned peak |
| `AlignResult-202612011517.mzTab` | The aligned result in mzTab-M, for other tools and repositories |
| `AlignResult-202612011517.mdpeakid.tsv` | Which peak of each file was aligned into each row |
| `AlignResult-202612011517.mdremovedisotopes.tsv` | Peaks removed as isotopes, and of which peak |
| `AlignResult-202612011517.qa.tsv` | Quality-assurance values per aligned peak |
| `Project-*.mdproject` | With `Save project: true`: open it in the MS-DIAL 5 GUI to browse and curate |

GC-MS writes `.mdscan` instead of `.mdpeak`. The stamp in the alignment file name is the minute
the run read its files, so runs do not overwrite each other's results.

---

## 7. Other commands

Run any command with `--help` for its full option list.

### `template` — a method file with the defaults

See section 3.

### `eic raw` — extracted ion chromatograms from a raw file

```sh
MSDIALCUI eic raw -i sample.mzML -o eic.csv --target 195.0877 --target 0.01 --target 304.2994 --target 0.005
```

`--target` is given as m/z, tolerance pairs. With `MSDIALCUI` each number needs its own
`--target` (or `-target`). The output CSV has `ScanId,RT,TargetMz,Tolerance,Intensity`: one row per
MS1 scan of the run's ion mode per target, RT in minutes, intensity summed over the window.
`--acquisitiontype` (`DDA` default, `SWATH`, `AIF`, `None`) is accepted for compatibility.

### `eic project` — chromatograms of detected peaks

```sh
MSDIALCUI eic project -i Project.mdproject -o peaks.json [--format json|csv]
```

### `msn` — molecular networking

Scores MS/MS similarity between spectra and writes the network edges.

```sh
MSDIALCUI msn -i spectra.msp -o edges.tsv -m mn-parameter.txt -ionmode Negative
MSDIALCUI msn -i query.msp -t library.msp -o edges.tsv -m mn-parameter.txt --format v2
MSDIALCUI msn -i Project.mddata -o edges.tsv -m mn-parameter.txt                 # alignment result
MSDIALCUI msn -i Project.mddata --analysis-file sample01 -o edges.tsv -m mn-parameter.txt
```

Input: MSP, an MS-DIAL project (`.mddata`), or a peak list (`.pai2`/`.arf2`) with its spectra
(`-s file.dcl`). `--format v2` writes metadata lines and one score column per similarity kernel
(`--kernels ModifiedCosine,ModDotLegacy,Bonanza`); `--redact-identity` blanks compound names
before sharing; `--threads` speeds it up without changing the output.

### `normalize` — quantify against internal standards

```sh
MSDIALCUI normalize -i Project.mdproject -s standards.csv -o normalized/ -u pmol_per_microL_plasma
```

`standards.csv` lists `StandardName, TargetClass, Concentration`, and optionally `PeakID`,
`AssignName`, `DilutionRate`, `MolecularWeight`. Writes the raw and normalized matrices.
`--help` explains the options for unresolved or mismatched standards.

### `rtcorrection` — retention-time correction anchors

```sh
MSDIALCUI rtcorrection -i raw/ --library anchors.txt -o anchors.csv [-m method.txt] [--ionmode Negative]
```

Extracts the chromatograms of anchor compounds in every file and the correction they imply, to
review before running a correction.

### `imagegen` — imaging output

```sh
MSDIALCUI imagegen -i Project.mdproject
```

---

## 8. The Rust `msdial`

`msdial` takes the same commands, options and output format as `MSDIALCUI` for every command it
has, so in a script you can replace one with the other, command by command. The same method files
work with both.

Commands available today:

| Command | Status |
| --- | --- |
| `msdial eic raw` | Ported. Output byte-identical to `MSDIALCUI eic raw`, about 3.5x faster with half the memory |

```sh
msdial eic raw -i sample.mzML -o eic.csv --target 195.0877 0.01 304.2994 0.005
```

`msdial` also accepts the `MSDIALCUI` spellings (`--target 195.0877 --target 0.01`, `-target`).
It reads mzML (32/64-bit, zlib or uncompressed, indexed or not). It refuses numpress-compressed
files with a message instead of guessing; reconvert them with zlib.

Everything else (processing, msn, normalize, ...) still runs with `MSDIALCUI`. More commands
arrive as each processing stage is ported and checked to give the same results.

---

## 9. Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Finished |
| `1` | The run failed while running; the console says why |
| `2` | The run did not start: a setting cannot be used (no input, a value that cannot be read, a file that does not exist). Processing commands and `msn` |
| `255` | `eic raw`: wrong arguments, or no spectra in the file |

In a script: `MSDIALCUI lcms -m method.txt || echo "run failed: $?"`.

---

## 10. Troubleshooting

| Symptom | Cause and fix |
| --- | --- |
| `No usable version of libssl was found` | Minimal Linux image. Install `libssl3` / `openssl-libs`. |
| `Couldn't find a valid ICU package` | You are running an old folder build, not the single-file one. Use the single file, or install `libicu`. |
| macOS: "cannot be opened because the developer cannot be verified" | `xattr -d com.apple.quarantine MSDIALCUI` |
| "...had NO EFFECT" in the console | A key is misspelt or belongs to another mode. Compare with `MSDIALCUI template <mode>`. |
| `No input: give --input, or write 'Input: ...'` | Neither `-i` nor `Input:` is set. |
| A run finds no peaks | `Minimum peak height` is above your signal, or the ion mode is wrong. Check one file's chromatogram with `eic raw`. |
| Vendor file not read on Linux/macOS | Convert to mzML (section 4). |
| First start is slow, or `~/.net` is not writable | Set `DOTNET_BUNDLE_EXTRACT_BASE_DIR` to a writable folder. |
| `eic raw` gives all zeros | Wrong ion mode for the file, or the file stores peaks unsorted by m/z (some custom converters do). |

Report problems at https://github.com/systemsomicslab/MsdialWorkbench/issues with the command,
the method file and the console output.
