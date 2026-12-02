//! The commands of `msdial`.
//!
//! # Adding a command
//!
//! 1. Write a module here with a unit struct that implements [`CliCommand`].
//! 2. Add it to [`COMMANDS`].
//!
//! The command's work belongs in the library crates (`msdial-core` for algorithms, `msdial-io` for
//! file formats); the command only reads its options, calls them and writes the result. That keeps
//! every algorithm testable without a command line and usable from any future command.

mod eic;

use clap::{ArgMatches, Command};

/// One top-level command (`msdial <name> ...`).
pub trait CliCommand: Sync {
    fn name(&self) -> &'static str;

    /// The command's options and subcommands. Its name must be [`CliCommand::name`].
    fn definition(&self) -> Command;

    /// Run with the parsed options. Returns the process exit code; an `Err` is reported and exits 1.
    fn run(&self, matches: &ArgMatches) -> anyhow::Result<u8>;
}

/// Every command, in the order `msdial --help` lists them.
pub static COMMANDS: &[&dyn CliCommand] = &[&eic::Eic];

/// The exit code the C# console returns as -1, as the process sees it.
pub const CSHARP_MINUS_ONE: u8 = 255;
