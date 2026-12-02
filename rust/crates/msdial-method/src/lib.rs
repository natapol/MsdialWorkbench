//! MS-DIAL console method files: plain text, one `Key: value` per line.
//!
//! The same files the C# console reads, read by the same rules (`ConfigParser.ReadFieldValues`):
//!
//! - a line starting with `#` (after leading blanks) is a comment, as is a line shorter than two
//!   characters or without a separator;
//! - the separator is the first `:` or `=`, whichever comes first;
//! - key and value are trimmed, and one pair of matching quotes around the value is removed;
//! - keys are not case-sensitive, and when a key is written twice the last non-blank value counts;
//! - relative paths are resolved against the folder of the method file.
//!
//! Each processing stage reads its own keys through [`MethodFile::take`], which records that the key
//! was used. [`MethodFile::unused`] then lists the keys nothing read, which the console reports,
//! because a misspelt key otherwise silently leaves its default in force.

use anyhow::{bail, Context, Result};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// One `Key: value` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub value: String,
    /// 1-based.
    pub line: usize,
}

/// A parsed method file.
#[derive(Debug)]
pub struct MethodFile {
    path: PathBuf,
    entries: Vec<Entry>,
    used: RefCell<HashSet<String>>,
}

/// Split one line as `ConfigParser.ReadFieldValues` does; `None` for a line that holds no setting.
pub fn parse_line(line: &str) -> Option<(String, String)> {
    if line.chars().count() < 2 || line.trim_start().starts_with('#') {
        return None;
    }
    let separator = match (line.find(':'), line.find('=')) {
        (Some(c), Some(e)) => c.min(e),
        (Some(c), None) => c,
        (None, Some(e)) => e,
        (None, None) => return None,
    };
    let key = line[..separator].trim().to_owned();
    let mut value = line[separator + 1..].trim();
    let quoted = value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"')) || (value.starts_with('\'') && value.ends_with('\'')));
    if quoted {
        value = value[1..value.len() - 1].trim();
    }
    Some((key, value.to_owned()))
}

impl MethodFile {
    pub fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read(path).with_context(|| format!("{}: cannot read the method file", path.display()))?;
        Ok(Self::parse(path, &String::from_utf8_lossy(&text)))
    }

    /// `path` is where the text came from; relative paths in it are resolved against its folder.
    pub fn parse(path: &Path, text: &str) -> Self {
        let entries = text
            .lines()
            .enumerate()
            .filter_map(|(i, line)| parse_line(line).map(|(key, value)| Entry { key, value, line: i + 1 }))
            .collect();
        Self { path: path.to_path_buf(), entries, used: RefCell::new(HashSet::new()) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The value of `key` (any letter case): the last non-blank line that sets it. Marks the key used.
    pub fn take(&self, key: &str) -> Option<&str> {
        let key = key.trim().to_ascii_lowercase();
        let found = self.entries.iter().rev().find(|e| e.key.to_ascii_lowercase() == key && !e.value.is_empty());
        self.used.borrow_mut().insert(key);
        found.map(|e| e.value.as_str())
    }

    /// `take` and parse. A value that does not parse is an error naming the key and line, never a
    /// silent default.
    pub fn take_parsed<T: FromStr>(&self, key: &str) -> Result<Option<T>>
    where
        T::Err: std::fmt::Display,
    {
        let Some(value) = self.take(key) else { return Ok(None) };
        match value.parse::<T>() {
            Ok(v) => Ok(Some(v)),
            Err(e) => {
                let line = self.entries.iter().rev().find(|x| x.key.eq_ignore_ascii_case(key.trim()) && x.value == value).map_or(0, |x| x.line);
                bail!("{} line {line}: '{key}: {value}' cannot be used: {e}", self.path.display())
            }
        }
    }

    /// A boolean the way the C# reader takes one: `true` or `false`, any letter case.
    pub fn take_bool(&self, key: &str) -> Result<Option<bool>> {
        let Some(value) = self.take(key) else { return Ok(None) };
        match value.to_ascii_lowercase().as_str() {
            "true" => Ok(Some(true)),
            "false" => Ok(Some(false)),
            _ => bail!("{}: '{key}: {value}' cannot be used: write true or false", self.path.display()),
        }
    }

    /// A path, resolved against the folder of the method file.
    pub fn take_path(&self, key: &str) -> Option<PathBuf> {
        self.take(key).map(|value| self.resolve(value))
    }

    pub fn resolve(&self, value: &str) -> PathBuf {
        let folder = self.path.parent().unwrap_or(Path::new(""));
        folder.join(value)
    }

    /// Keys set to a value that no stage has asked for, in file order, each once.
    pub fn unused(&self) -> Vec<&Entry> {
        let used = self.used.borrow();
        let mut seen = HashSet::new();
        self.entries
            .iter()
            .filter(|e| !e.value.is_empty())
            .filter(|e| !used.contains(&e.key.to_ascii_lowercase()))
            .filter(|e| seen.insert(e.key.to_ascii_lowercase()))
            .collect()
    }
}

/// What a processing command runs on and where it writes, as the C# console's `RunSettings`:
/// `Input`, `Output`, `Save project`, `Target m/z`. A value given on the command line wins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunSettings {
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub save_project: Option<bool>,
    /// Single precision, as the C# console reads and passes it.
    pub target_mz: Option<f32>,
}

impl RunSettings {
    pub const INPUT: &'static str = "Input";
    pub const OUTPUT: &'static str = "Output";
    pub const SAVE_PROJECT: &'static str = "Save project";
    pub const TARGET_MZ: &'static str = "Target m/z";

    pub fn read(method: &MethodFile) -> Result<Self> {
        let target_mz = method.take_parsed::<f32>(Self::TARGET_MZ)?;
        if let Some(mz) = target_mz {
            if mz <= 0.0 || !mz.is_finite() {
                bail!("{}: 'Target m/z: {mz}' cannot be used: write a positive number", method.path().display());
            }
        }
        Ok(Self {
            input: method.take_path(Self::INPUT),
            output: method.take_path(Self::OUTPUT),
            save_project: method.take_bool(Self::SAVE_PROJECT)?,
            target_mz,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_split_as_the_csharp_reader_splits_them() {
        assert_eq!(parse_line("Minimum peak height: 1000"), Some(("Minimum peak height".into(), "1000".into())));
        assert_eq!(parse_line("a = b: c"), Some(("a".into(), "b: c".into())));
        assert_eq!(parse_line("Msp file path: \"C:\\lib\\x.msp\""), Some(("Msp file path".into(), "C:\\lib\\x.msp".into())));
        assert_eq!(parse_line("Name: ' padded '"), Some(("Name".into(), "padded".into())));
        assert_eq!(parse_line("   # Input: raw"), None);
        assert_eq!(parse_line("no separator"), None);
        assert_eq!(parse_line("x"), None);
        assert_eq!(parse_line("Key:"), Some(("Key".into(), "".into())));
    }

    #[test]
    fn last_non_blank_value_wins_and_keys_ignore_case() {
        let m = MethodFile::parse(Path::new("/runs/a/method.txt"), "Ion mode: Positive\nION MODE: Negative\nion mode:\n");
        assert_eq!(m.take("Ion mode"), Some("Negative"));
    }

    #[test]
    fn unused_keys_are_reported_once() {
        let m = MethodFile::parse(Path::new("m.txt"), "Used: 1\nMisspelt: 2\nmisspelt: 3\nBlank:\n");
        m.take("used");
        let unused: Vec<_> = m.unused().iter().map(|e| e.key.clone()).collect();
        assert_eq!(unused, vec!["Misspelt"]);
    }

    #[test]
    fn run_settings_resolve_against_the_method_file() {
        let m = MethodFile::parse(Path::new("/runs/a/method.txt"), "input: raw\nOutput = /abs/out\nSave project: True\nTarget m/z: 760.5851\n");
        let r = RunSettings::read(&m).unwrap();
        assert_eq!(r.input, Some(PathBuf::from("/runs/a/raw")));
        assert_eq!(r.output, Some(PathBuf::from("/abs/out")));
        assert_eq!(r.save_project, Some(true));
        assert_eq!(r.target_mz, Some(760.5851_f32));
        assert!(m.unused().is_empty());
    }

    #[test]
    fn unusable_run_settings_are_errors() {
        for text in ["Save project: yes", "Target m/z: abc", "Target m/z: -5"] {
            let m = MethodFile::parse(Path::new("m.txt"), text);
            assert!(RunSettings::read(&m).is_err(), "{text}");
        }
    }
}
