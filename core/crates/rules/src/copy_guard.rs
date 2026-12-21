//! The copy guard (X-03): scans every file and language under docs/copy/ for banned lines.
//!
//! It runs at build time from the pet-ffi build script, so a banned phrase fails the build of
//! every app. Checks, all case-insensitive and word-bounded:
//! - every string: the banned phrases in `data/banned_copy.txt` (rules 3, 6, 7, 16);
//! - keys under `notification.` and `widget.`: also `data/notification_only_banned.txt` (rule 3);
//! - keys under `pet.`: no first-person words, because the pet never speaks for itself (rule 6).
//!
//! JSON files are scanned string by string with their dotted key. Any other file is scanned as
//! plain text. A file that cannot be read or parsed is an error, never a pass.

use crate::error::{CopyGuardError, CopyViolation};
use crate::word_list::{banned_copy, notification_only_banned};
use std::fs;
use std::path::{Path, PathBuf};

const RULE_BANNED: &str = "rules 3/6/7/16 (banned copy)";
const RULE_NOTIFICATION: &str = "rule 3 (notification or widget copy)";
const RULE_FIRST_PERSON: &str = "rule 6 (pet speaks in the third person)";
const NOTIFICATION_PREFIXES: [&str; 2] = ["notification.", "widget."];
const PET_PREFIX: &str = "pet.";
const FIRST_PERSON: [&str; 9] = [
    "i", "i'm", "i'll", "i've", "i'd", "me", "my", "mine", "myself",
];

/// What a passing scan covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyGuardReport {
    /// Files scanned.
    pub files: usize,
    /// Strings scanned (one per JSON string, one per plain-text file).
    pub strings: usize,
}

/// Lower-cases, turns curly apostrophes straight and collapses whitespace runs to one space.
fn normalise(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = false;
    for c in text.chars() {
        let c = match c {
            '\u{2018}' | '\u{2019}' | '\u{02bc}' => '\'',
            c if c.is_whitespace() => ' ',
            c => c,
        };
        if c == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// Whether `phrase` occurs in `text` (both normalised) with no letter or digit on either side.
fn contains_phrase(text: &str, phrase: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = text[from..].find(phrase) {
        let start = from + pos;
        let end = start + phrase.len();
        let before_ok = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = text[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        from = start + phrase.chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Scans one copy string. `key` is its dotted key ("" for plain text). Returns every match.
pub fn scan_string(file: &str, key: &str, text: &str) -> Vec<CopyViolation> {
    let norm = normalise(text);
    let mut found = Vec::new();
    let mut push = |phrase: &str, rule: &'static str| {
        found.push(CopyViolation {
            file: file.to_owned(),
            key: key.to_owned(),
            phrase: phrase.to_owned(),
            rule,
        });
    };
    for phrase in banned_copy() {
        if contains_phrase(&norm, phrase) {
            push(phrase, RULE_BANNED);
        }
    }
    if NOTIFICATION_PREFIXES.iter().any(|p| key.starts_with(p)) {
        for word in notification_only_banned() {
            if contains_phrase(&norm, word) {
                push(word, RULE_NOTIFICATION);
            }
        }
    }
    if key.starts_with(PET_PREFIX) {
        let words = norm.split(|c: char| !c.is_alphanumeric() && c != '\'');
        for word in words {
            let word = word.trim_matches('\'');
            if FIRST_PERSON.contains(&word) {
                push(word, RULE_FIRST_PERSON);
            }
        }
    }
    found
}

/// Collects every JSON string under `value` with its dotted key.
fn json_strings(prefix: &str, value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    let join = |k: &str| {
        if prefix.is_empty() {
            k.to_owned()
        } else {
            format!("{prefix}.{k}")
        }
    };
    match value {
        serde_json::Value::String(s) => out.push((prefix.to_owned(), s.clone())),
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                json_strings(&join(k), v, out);
            }
        }
        serde_json::Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                json_strings(&join(&i.to_string()), v, out);
            }
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}

/// Lists every regular file under `dir`, recursively. Symbolic links are never followed.
fn list_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CopyGuardError> {
    let io = |source| CopyGuardError::Io {
        path: dir.display().to_string(),
        source,
    };
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(io)?
        .collect::<Result<_, _>>()
        .map_err(io)?;
    entries.sort_by_key(fs::DirEntry::path);
    for entry in entries {
        let kind = entry.file_type().map_err(io)?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            list_files(&entry.path(), out)?;
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
    Ok(())
}

/// Scans one file. JSON is scanned per string value; anything else as plain text.
pub fn scan_file(root: &Path, path: &Path) -> Result<(usize, Vec<CopyViolation>), CopyGuardError> {
    let shown = path
        .strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/");
    let text = fs::read_to_string(path).map_err(|source| CopyGuardError::Io {
        path: shown.clone(),
        source,
    })?;
    let is_json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if !is_json {
        return Ok((1, scan_string(&shown, "", &text)));
    }
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|source| CopyGuardError::Json {
            path: shown.clone(),
            source,
        })?;
    let mut strings = Vec::new();
    json_strings("", &value, &mut strings);
    let violations = strings
        .iter()
        .flat_map(|(key, s)| scan_string(&shown, key, s))
        .collect();
    Ok((strings.len(), violations))
}

/// Scans every file under `dir` (X-03). Any banned line, unreadable file, bad JSON or an empty
/// directory is an error, so the build script that calls this fails the build.
pub fn check_dir(dir: &Path) -> Result<CopyGuardReport, CopyGuardError> {
    let mut files = Vec::new();
    list_files(dir, &mut files)?;
    if files.is_empty() {
        return Err(CopyGuardError::Empty(dir.display().to_string()));
    }
    let mut strings = 0;
    let mut violations = Vec::new();
    for file in &files {
        let (count, found) = scan_file(dir, file)?;
        strings += count;
        violations.extend(found);
    }
    if violations.is_empty() {
        Ok(CopyGuardReport {
            files: files.len(),
            strings,
        })
    } else {
        Err(CopyGuardError::Violations(violations))
    }
}
