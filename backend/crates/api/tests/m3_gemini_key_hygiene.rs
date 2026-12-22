//! The Gemini key stays where AV said it may be (2026-12-21): read once at startup from the
//! `GEMINI_API_KEY` environment variable and nowhere else; never in tests, fixtures, config
//! files, logs or error messages. Tests use a fake generator and never read the variable.
//!
//! These checks read the backend's source files (no network, no environment), so a later change
//! that reads the variable in a test, logs the key or wires the real adapter into the test harness
//! fails here.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

fn backend() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn rel(p: &Path) -> String {
    p.strip_prefix(backend())
        .expect("inside backend")
        .to_string_lossy()
        .replace('\\', "/")
}

fn sources() -> Vec<(String, String)> {
    let mut files = Vec::new();
    rust_files(&backend(), &mut files);
    files
        .into_iter()
        .map(|p| (rel(&p), fs::read_to_string(&p).expect("utf-8 source")))
        .collect()
}

/// This file names what it looks for, so it is not scanned itself.
const SELF: &str = "api/tests/m3_gemini_key_hygiene.rs";

fn is_test_code(path: &str) -> bool {
    path != SELF && (path.contains("/tests/") || path.ends_with("/testing.rs"))
}

/// Joined so this file itself does not hold the variable's name as one literal.
fn var_name() -> String {
    ["GEMINI", "API", "KEY"].join("_")
}

#[test]
fn no_test_or_test_fake_reads_the_environment_or_names_the_key_variable() {
    let name = var_name();
    for (path, text) in sources() {
        if !is_test_code(&path) {
            continue;
        }
        assert!(
            !text.contains(&name),
            "{path} names the Gemini key variable"
        );
        for read in ["env::var(", "env::var_os(", "env::vars("] {
            assert!(!text.contains(read), "{path} reads the process environment");
        }
        assert!(
            !text.contains("GeminiArtGenerator") && !text.contains("GeminiApiKey"),
            "{path} builds the real Gemini adapter"
        );
    }
}

#[test]
fn only_main_reads_the_environment_and_only_key_rs_names_the_variable() {
    let name = var_name();
    let mut readers = Vec::new();
    for (path, text) in sources() {
        if is_test_code(&path) || path == SELF {
            continue;
        }
        if text.contains("env::var(")
            || text.contains("env::var_os(")
            || text.contains("env::vars(")
        {
            readers.push(path.clone());
        }
        let quoted = format!("\"{name}\"");
        if text.contains(&quoted) {
            assert_eq!(
                path, "pet-studio/src/gemini/key.rs",
                "the variable name is written as a string only in key.rs"
            );
        }
    }
    readers.sort();
    assert_eq!(readers, ["api/src/main.rs", "db/src/bin/migrate.rs"]);
}

#[test]
fn the_key_is_exposed_only_to_build_the_request_header() {
    for (path, text) in sources() {
        if path == SELF {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            // key.rs defines expose() and checks it in its own unit test.
            if line.contains(".expose()") && path != "pet-studio/src/gemini/key.rs" {
                assert_eq!(
                    path,
                    "pet-studio/src/gemini/client.rs",
                    "{path}:{} exposes the key",
                    n + 1
                );
                assert!(line.contains("HeaderValue::from_str"), "{path}:{}", n + 1);
            }
        }
        // Every logging call, taken whole from its macro name to the end of the statement (so a
        // call rustfmt split over several lines is checked as one).
        for mac in [
            "info!(",
            "warn!(",
            "error!(",
            "debug!(",
            "trace!(",
            "println!(",
            "eprintln!(",
            "event!(",
        ] {
            let mut from = 0;
            while let Some(at) = text[from..].find(mac) {
                let start = from + at;
                let end = text[start..].find(");").map_or(text.len(), |e| start + e);
                let call = &text[start..end];
                for bad in [
                    "expose",
                    "gemini_key",
                    "GeminiApiKey",
                    "api_key",
                    "self.key",
                    "x-goog-api-key",
                ] {
                    assert!(
                        !call.contains(bad),
                        "{path}: a logging call carries key material: {call}"
                    );
                }
                from = end.max(start + mac.len());
            }
        }
    }
}

#[test]
fn the_api_harness_uses_the_fake_generator() {
    let harness =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/common/mod.rs"))
            .expect("harness");
    assert!(harness.contains("FakeArtGenerator"));
}
