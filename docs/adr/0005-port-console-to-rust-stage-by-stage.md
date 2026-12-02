# ADR 0005: Port the console to Rust stage by stage, with byte-identical output

## Status

Accepted. Stage 1 (mzML reader, MS1 extracted ion chromatogram, `eic raw`) is implemented in `rust/`.

## Context

The console should run fast, as one file, with no runtime to install. The .NET console now
publishes as one self-contained executable for Linux and macOS (`build_console.sh`), but it still
needs OpenSSL on Linux, unpacks about 100 MB on first start, and is not faster than before.

MS-DIAL is about a million lines of C#. Rewriting it in one pass could not be checked: its
results would differ from MS-DIAL's in ways nobody could find, and analysts compare
results across versions and with the GUI.

## Decision

- Port one stage at a time into `rust/`, in pipeline order: reader, chromatograms, peak spotting,
  deconvolution, annotation, alignment, exports.
- A stage counts as ported only when `rust/compat/compare.sh` shows the Rust output is byte-identical
  to the C# console's, on probe files and on real data.
- Keep C# behaviour that changes results, including quirks, and list it in `rust/README.md`.
  Changing results is a separate decision, made in C# and Rust together.
- Keep the C# commands' names, options and output formats, and read the same method files, so
  scripts and method files carry over.
- Extension points are traits with a registry (`RawReader`, `CliCommand`): a new format or
  command is one module and one registration line.
- The C# console remains the reference and the complete tool until the Rust port covers a whole run.

## Consequences

- Each stage costs the port plus a comparison harness, and some C# behaviour has to be inferred
  from outputs: the raw data reader (`RawDataHandler`) is a precompiled package.
- Until the port is complete there are two implementations of the ported stages. A change to a
  ported C# stage needs the same change in Rust, or `compare.sh` fails.
- Stage 1 measured 3.6x faster and 45% less memory than C# on a 186 MB file, with identical output.
