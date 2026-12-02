//! `msdial`: the MS-DIAL command line, ported from the C# console (`MSDIALCUI`) one command at a time.
//!
//! Each command keeps the C# command's name, options and output, so a script can switch from
//! `MSDIALCUI` to `msdial` for a command once it is here. Commands live in `commands/`; see
//! `commands/mod.rs` for how to add one.

mod commands;

use clap::Command;
use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut root = Command::new("msdial")
        .version(env!("CARGO_PKG_VERSION"))
        .about("MS-DIAL command line (Rust port). Commands keep the names, options and output of MSDIALCUI.")
        .subcommand_required(true)
        .arg_required_else_help(true);
    for command in commands::COMMANDS {
        root = root.subcommand(command.definition());
    }

    let matches = root.get_matches_from(normalize_legacy_flags(std::env::args_os()));
    let (name, sub) = matches.subcommand().expect("a subcommand is required");
    let command = commands::COMMANDS.iter().find(|c| c.name() == name).expect("every subcommand is registered");
    match command.run(sub) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(1)
        }
    }
}

/// The C# console also accepts some long options with one dash (`-target`, `-acquisitiontype`),
/// and scripts use them. clap reads `-target` as `-t -a -r ...`, so those spellings are rewritten
/// to their `--` form first. Only these exact words change.
fn normalize_legacy_flags(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    const LEGACY: &[&str] = &["-target", "-acquisitiontype", "-ionmode", "-overwrite", "-format"];
    args.into_iter()
        .map(|arg| match arg.to_str() {
            Some(s) if LEGACY.contains(&s) => OsString::from(format!("-{s}")),
            _ => arg,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_dash_long_options_become_double_dash() {
        let args = ["msdial", "eic", "raw", "-target", "1", "-i", "x"].map(OsString::from);
        let out: Vec<_> = normalize_legacy_flags(args).into_iter().map(|a| a.into_string().unwrap()).collect();
        assert_eq!(out, ["msdial", "eic", "raw", "--target", "1", "-i", "x"]);
    }
}
