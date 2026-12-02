# MS-DIAL command line: developer manual

For people who build, change or port the MS-DIAL command line. Users: see the
[user manual](user-manual.md).

Contents: [Map](#1-map) · [Tools](#2-tools) · [Building the C# console](#3-building-the-c-console) ·
[Testing the C# console](#4-testing-the-c-console) · [Inside the C# console](#5-inside-the-c-console) ·
[The Rust port](#6-the-rust-port) · [Porting a stage](#7-porting-a-stage) · [CI](#8-ci) ·
[Releasing](#9-releasing) · [Conventions](#10-conventions)

---

## 1. Map

| Path | What |
| --- | --- |
| `src/Common/` | Shared foundation (data objects, algorithms, parsers) used by every app |
| `src/MSDIAL5/MsdialCore/` | MS-DIAL 5 core: raw data access, peak spotting, deconvolution, annotation, alignment |
| `src/MSDIAL5/Msdial{LcMs,GcMs,Dims,Imms,LcImMs}*` | Per-mode processing |
| `tests/MSDIAL5/MsdialCoreTestApp/` | **The console, `MSDIALCUI`.** Despite the folder name, this is the shipped command line |
| `tests/MSDIAL5/MsdialCoreTestAppTests/` | Its unit and integration tests |
| `tests/MSDIAL5/MsdialConsoleAppReleaseTests/` | Release checks that run a built console on demo data |
| `rust/` | The Rust port, `msdial` |
| `build_console.sh`, `build_console.ps1` | Build the console |
| `docs/adr/` | Architecture decisions. ADR 0005 covers the Rust port |
| `CONTEXT-MAP.md`, `*/CONTEXT.md` | Domain language per context. Read the one for the area you change |

The raw data reader (`RawDataHandler`, or `RawDataHandler-Vendor-UnSupported` in `Assemblies/`)
is a precompiled NuGet package; its source is not in this repository.

---

## 2. Tools

| Tool | For |
| --- | --- |
| .NET 8 SDK | The C# console and its tests |
| Rust, stable (rustup) | The Rust port |
| Python 3 | `rust/compat/probe_mzml.py` |
| Podman or Docker (optional) | Building and testing Linux binaries from a Mac |

---

## 3. Building the C# console

```sh
./build_console.sh                     # linux-x64, linux-arm64, osx-x64, osx-arm64 -> dist/
./build_console.sh osx-arm64           # one platform
CONFIGURATION=Release ./build_console.sh linux-x64    # with the private vendor package
```

Output: `dist/<rid>/MSDIALCUI` and `dist/msdialcui-<rid>.tar.gz`. Any platform builds from any
other. On Windows, `build_console.ps1 -Runtime linux-x64 -Configuration "Release vendor unsupported"`.

### Configurations

| Configuration | Raw data package | Lock files |
| --- | --- | --- |
| `Debug` / `Release` | `RawDataHandler` (private feed, vendor formats) | no |
| `Debug vendor unsupported` | `RawDataHandler-Vendor-UnSupported` from `Assemblies/` | no |
| `Release vendor unsupported` | same | `packages.lock.ReleaseVendorUnsupported.json`, locked restore |

The vendor-unsupported package is restored from `Assemblies/`. `build_console.sh` passes it as a
source; for other `dotnet` commands, pass `--source Assemblies --source https://api.nuget.org/v3/index.json`
to `dotnet restore`, or run `dotnet nuget add source $PWD/Assemblies` once.

### How the single file is made

`-p:PublishSingleFile=true` with a `linux-*` or `osx-*` runtime turns on, in
`MsdialCoreTestApp.csproj`:

- `SelfContained`: the .NET runtime is inside the file.
- `IncludeAllContentForSelfExtract`: the bundle unpacks once to `~/.net/MSDIALCUI/<hash>/` and runs
  from there. Needed because `RawDataHandler` loads its ABF reader by path
  (`lib/Reifycs/RDAM.dll` beside its own assembly), which a bundle that runs from memory does not have.
- `EnableCompressionInSingleFile`.
- Linux only: `Microsoft.ICU.ICU4C.Runtime` with `System.Globalization.AppLocalIcu`, so ICU is
  inside the file. `InvariantGlobalization` is deliberately not used: it compares strings
  ordinally and would reorder sorted exports compared with the Windows build.
- A target removes the duplicate `SQLite.Interop.dll` (the package ships the same file for
  netstandard2.0 and 2.1; a bundle cannot hold both).
- Not trimmed: MessagePack and the readers use reflection.

`Directory.Build.props` keeps the lock file of a runtime-specific restore under `obj/`, so
`dotnet publish -r <rid>` never rewrites the checked-in lock files.

OpenSSL cannot be bundled; the Linux binary needs `libssl` (every run hashes its method file).

---

## 4. Testing the C# console

```sh
dotnet restore tests/MSDIAL5/MsdialCoreTestAppTests -p:Configuration="Debug vendor unsupported" \
    --source https://api.nuget.org/v3/index.json --source $PWD/Assemblies
dotnet test tests/MSDIAL5/MsdialCoreTestAppTests --no-restore -c "Debug vendor unsupported"
```

On Linux and macOS use `Debug vendor unsupported`: the Release lock files are generated on
Windows, where the .NET Framework targets need no reference-assembly package, so a locked restore
fails elsewhere (NU1004).

Six tests fail on macOS on `master` as well, because they assume Windows (an `.exe` name,
backslash paths, `/var` vs `/private/var`): `MsnCommandTests` (3),
`ReadCsvContents_SaysWhichOrdersItReplaced`, `ReadForGcms_AcceptsEqualsSyntaxQuotesAndGuiFieldNames`,
`ReadForLcmsParameter_FallsBackToTheWorkingDirectoryAndSaysSo`. Compare against `master` before
concluding a change broke them.

A plain `dotnet test` skips the `UI` and `ReleaseCheck` categories. Release checks process demo
data with a built console: see `tests/MSDIAL5/MsdialConsoleAppReleaseTests/README.md`.

Test a change end to end with a built binary and a small run:

```sh
./build_console.sh osx-arm64
python3 -I rust/compat/probe_mzml.py /tmp/probe        # small mzML files, if you have no data
dist/osx-arm64/MSDIALCUI template lcms -o /tmp/run/method.txt
```

---

## 5. Inside the C# console

### Flow

`Program.Main` → `MainProcess.Set*Command` defines each command (System.CommandLine) → a
`*Process` class runs it (`LcmsProcess.Run`, `GcmsProcess.Run`, ...).

The five processing commands share `MainProcess.AddProcessingCommand`. It merges the command line
with the method file's run settings (`Parser/RunSettings.cs`; the command line wins), checks
input and output, creates the output folder, and calls the mode's `Run`. A new processing mode
is one more call to it.

### Method files

- `Parser/ConfigParser.cs`: `ReadFieldValues` splits a line; `ReadFor<Mode>Parameter` reads a file
  into the mode's parameter object. Each key is handled by a `case` in a reader that returns a
  `MethodKeyOutcome`: `Applied`, `UnknownKey`, `UnusableValue` or `NotApplicable`.
- `MethodFileKeys` collects the outcomes, prints the "NO EFFECT" warnings and writes
  `<method>.keys.json`. A key with a value no reader claims is never silently ignored.
- `Parser/MethodFileTemplate.cs` writes `template` output from a freshly constructed parameter
  object, so the template cannot claim a default the run does not use.
- Relative paths are resolved against the method file's folder (`ResolveFilePaths`).

**Adding a method-file key:**

1. Add a `case "<key in lower case>":` to the reader of the mode(s) that use it. Parse with
   invariant culture; return `MethodKeyOutcome.UnusableValue` when the value does not parse,
   never `true` with the default left in place.
2. Write it in `MethodFileTemplate` in the section of the feature that uses it.
3. `MethodFileTemplateTests` and `MethodFileTemplateCoverageTests` then check that the template
   reads back without a key reported as unused. Add a test for the key itself.

**Adding a run setting** (a key the command, not the parameter object, uses): add it to
`RunSettings` (`Keys`, a property and its `case`) and to `ProcessingRun`; `MethodFileKeys` then
records it as applied. Add it to `MethodFileTemplate.Writer.RunSettings` and `RunSettingsTests`.

---

## 6. The Rust port

`rust/` is a Cargo workspace. Its rule: **for the same input, the same output, byte for byte, as
the C# console.** See ADR 0005 and `rust/README.md`.

```sh
cd rust
cargo build --release          # target/release/msdial
cargo test --release
cargo clippy --release --all-targets
```

### Crates

| Crate | Holds | Depends on |
| --- | --- | --- |
| `msdial-core` | Data model (`RawSpectrum`, `Peak`, ...), algorithms, `format::dotnet_f64` | nothing |
| `msdial-io` | Raw data readers behind `RawReader`, registered in `READERS` | core |
| `msdial-method` | Method files (`MethodFile`), run settings | nothing |
| `msdial-cli` | The `msdial` executable; commands behind `CliCommand`, registered in `COMMANDS` | all |

Algorithms do no I/O, readers do no processing, and commands only read options, call the
libraries and write results. That split keeps each piece testable without a file or a command
line.

### Extension points

| To add | Do |
| --- | --- |
| A file format | Implement `msdial_io::RawReader` (`name`, `claims`, `read`), add it to `READERS` |
| A command | Implement `CliCommand` (`name`, `definition`, `run`) in `msdial-cli/src/commands/`, add it to `COMMANDS` |
| An algorithm | A module in `msdial-core` taking and returning model types |
| A setting | `MethodFile::take` / `take_parsed` / `take_bool` / `take_path` in the stage that uses it, under the C# key name |

A reader must hand over a `Measurement` as the C# reader does: scans stably sorted by time and
numbered in that order, times in minutes (`seconds / 60.0`), peaks in file order, 32-bit values
widened to `f64`, a scan with no polarity term `Undefined`.

### Number formatting

C# text exports write doubles with `double.ToString(CultureInfo.InvariantCulture)`. Use
`msdial_core::format::dotnet_f64`, never `{}`: .NET switches to exponent notation at exponent ≥ 17
or ≤ -5 (`1E-05`, `1E+17`) and breaks exact decimal ties to even (`1611.4563598632812`, which Rust's
`{}` prints as `...813`). It was checked against .NET 8 on 320,000 values. Integers print alike.
Line endings follow `Environment.NewLine`: `\n`, or `\r\n` on Windows.

### Static binaries

```sh
cargo build --release --target x86_64-unknown-linux-musl      # needs musl-tools
# or, from a Mac:
podman run --rm -v $PWD:/src:ro -v /tmp/out:/out -e CARGO_TARGET_DIR=/out/target \
    docker.io/library/rust:1-alpine sh -c 'apk add musl-dev && cd /src && cargo build --release --locked'
```

---

## 7. Porting a stage

The order follows the pipeline, each stage resting on the one before: chromatograms (done) →
peak spotting → deconvolution → annotation → alignment → exports → the processing commands.

For each stage:

1. **Find the C# entry point** and every method it calls. Note anything that affects results:
   sort stability, float vs double, `MidpointRounding`, iteration order of dictionaries, parallel
   reductions, culture-sensitive comparisons.
2. **Get a C# output to compare.** Prefer an existing console command whose output contains the
   stage's result. If none exists, add a small diagnostic command or export to the C# console
   first (and keep it: it documents the stage).
3. **Port** into `msdial-core`, naming the C# method in the doc comment. Keep quirks that change
   results and list them in `rust/README.md` under "C# behaviour kept on purpose".
4. **Unit test** with values the C# code gives.
5. **Compare.** Extend `rust/compat/compare.sh` to run the new command in both programs, add
   probe files to `probe_mzml.py` for the edge cases you noted, and run it on real data. A stage
   is ported when every output is byte-identical.
6. **Measure** time and memory on a large file, and record it in the PR.

When C# behaviour cannot be read from source (the raw data reader), write a probe file that varies
one property, run the C# console on it, and port what it does. Section 6's reader rules were found
that way.

**Keeping the two in step.** Until the port is complete, a change to a ported C# stage needs the
same change in Rust, or the comparison in CI fails. Say so in the PR.

---

## 8. CI

| Workflow | Runs | Does |
| --- | --- | --- |
| `dotnet_pr.yml` | Pull requests (not `rust/**`, not docs) | Locked build and tests on Windows |
| `dotnet_master.yml` | Push to master | Tests; publishes the GUI and the console: Windows folder, and single files for linux-x64/arm64 and osx-x64/arm64, with a smoke test where the runner can run its own build |
| `rust.yml` | Changes under `rust/` | Tests and builds linux-x64/arm64 (static musl) and osx-x64/arm64; on linux-x64 also builds `MSDIALCUI` and runs `compare.sh` |

---

## 9. Releasing

1. `MsdialMainVersion` in `Directory.Build.props` is the version; the build date and commit are
   added automatically (`MSDIALCUI --version`).
2. Build: `./build_console.sh` (or take the CI artifacts).
3. Run the release checks on demo data (`MsdialConsoleAppReleaseTests`) and, on each platform,
   `MSDIALCUI --version` and one small run.
4. For the Rust port: `rust/compat/compare.sh` with the release's `MSDIALCUI` and real data.
5. Publish the `.tar.gz` files with `LGPL.txt` and `THIRD-PARTY-LICENSE-README.md`.

---

## 10. Conventions

- Comments say **why**, especially for behaviour kept for compatibility. Much of the console's
  history is in its remarks; read them before changing a reader.
- A setting that cannot be applied is reported, never silently replaced by a default.
- Output written as `<file>.partial` and renamed when complete, so a failed run leaves no file
  that looks finished (`AtomicOutputFile`).
- Text output uses invariant culture.
- Decisions that change results or architecture get an ADR in `docs/adr/`.
- Words: use the terms in the context's `CONTEXT.md` ("method file", not "parameter file").
