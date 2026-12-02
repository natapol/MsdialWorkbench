# MS-DIAL in Rust

Using it: [user manual](../docs/manual/user-manual.md#8-the-rust-msdial). Changing it: [developer manual](../docs/manual/developer-manual.md#6-the-rust-port).

`msdial` is the MS-DIAL command line, ported from the C# console (`MSDIALCUI`) one stage at a time.
It is a single file with no runtime: a fully static executable on Linux (musl), a native one on
macOS.

**Rule: same input, same output, byte for byte.** Each ported stage is checked against the C#
console before it is used. The C# console stays the reference, and keeps doing everything not
yet ported.

## Status

| Stage | C# source | Status |
| --- | --- | --- |
| mzML reader (32/64-bit, zlib, indexed) | `RawDataHandler` | ported, identical |
| MS1 extracted ion chromatogram | `RetentionTimeTypedSpectra`, `Spectrum.RetrieveBin` | ported, identical |
| Number formatting of text exports | `double.ToString(InvariantCulture)` | ported, identical on 320,000 values |
| Method files (`Key: value`) and run settings | `ConfigParser.ReadFieldValues`, `RunSettings` | ported (`msdial-method`), not yet used by a command |
| Command `eic raw` | `EicProcess.RunRaw` | ported, identical |
| Peak spotting, deconvolution, annotation, alignment, exports | `MsdialCore`, `MsdialLcMsApi`, ... | next, in that order |

On a 186 MB mzML file (6,000 scans, 50 targets), `eic raw` takes 0.9 s and 161 MB in Rust,
against 3.2 s and 291 MB in C#. The Rust code doesn't use parallelism yet.

## Build and run

```sh
cd rust
cargo build --release              # target/release/msdial
cargo test --release

./target/release/msdial eic raw -i run.mzML -o eic.csv --target 195.0877 0.01 304.2994 0.005
```

A static Linux binary: `cargo build --release --target x86_64-unknown-linux-musl` (needs
`musl-tools`), or build in a `rust:1-alpine` container. CI (`.github/workflows/rust.yml`) builds
linux-x64, linux-arm64, osx-x64 and osx-arm64.

Options keep the C# spellings, including the one-dash forms (`-target`) that scripts use, so a
script can switch from `MSDIALCUI` to `msdial` for a command once that command is here.

## Layout

```
crates/
  msdial-core/    data model and algorithms. No I/O. Each function ports a named C# method.
  msdial-io/      raw data readers, behind the RawReader trait.
  msdial-method/  method files: the same Key: value files the C# console reads.
  msdial-cli/     the msdial executable; one module per command, behind the CliCommand trait.
compat/
  compare.sh      runs MSDIALCUI and msdial on the same files and requires identical output.
  probe_mzml.py   writes mzML files that each vary one property, for compare.sh.
```

## Adding to it

Each kind of extension is one new module plus one registration line.

**A file format.** In `msdial-io`, implement `RawReader` (`name`, `claims`, `read`) and add it to
`READERS` in `lib.rs`. Every command then reads that format. The reader must hand over a
`Measurement` as the C# reader does (see the doc comment of `msdial-io`).

**An algorithm.** Add a module to `msdial-core` that takes model types and returns model types.
Name the C# method it ports in its doc comment, and keep any C# quirk that changes results
(see below); write unit tests against values the C# code gives.

**A command.** In `msdial-cli/src/commands/`, implement `CliCommand` (`name`, `definition`, `run`)
and add it to `COMMANDS`. Keep the C# command's name, options and output format. The command reads
options and calls the library crates; the work stays in the libraries, where it can be tested and
reused.

**A setting.** Read it in the stage that uses it with `MethodFile::take`, `take_parsed`,
`take_bool` or `take_path`, under the C# key name. Keys that nothing read are listed by
`MethodFile::unused`, so a misspelling is reported instead of silently leaving the default.

Then extend `compat/probe_mzml.py` or `compat/compare.sh` so the new stage is compared with C#.

## Checking against C#

```sh
./build_console.sh osx-arm64                       # the C# console, from the repository root
(cd rust && cargo build --release)
rust/compat/compare.sh dist/osx-arm64/MSDIALCUI rust/target/release/msdial  [real.mzML ...]
```

Pass real data files as extra arguments: the probes are small, and real files are the test that
matters. The script exits non-zero and keeps its files when any output differs.

## C# behaviour kept on purpose

The port reproduces these because changing them changes results. Fixing them is a decision for
MS-DIAL as a whole, to be made in C# and Rust together.

- Peaks within a scan are not sorted by m/z, and the window search assumes they are. A file that
  stores them in another order gives empty chromatograms in both.
- Scans are stably sorted by time and numbered after sorting; the mzML `index` attribute is not used.
- A scan without a polarity term has no polarity, so it is in no chromatogram. The run's ion mode
  is the first MS1 scan's.
- Exact decimal ties are printed with ties-to-even (`1611.4563598632812`), as .NET does.

## Known differences

- The C# reader finds no scans in an mzML file whose `<fileContent>` is empty; this one reads it.
  Instrument converters always fill `fileContent`.
- Numpress-compressed arrays are refused with an error; the C# reader's behaviour has not been checked.
