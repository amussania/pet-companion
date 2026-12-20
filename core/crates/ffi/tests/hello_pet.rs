//! Integration tests: the exported hello_pet() line comes from docs/copy/ and nowhere else.

// Test-only helper below may panic on a broken copy file; that is the failure we want.
#![allow(clippy::expect_used)]

use std::{fs, path::PathBuf};

fn copy_line(key: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/copy/strings.en.json");
    let text = fs::read_to_string(&path).expect("docs/copy/strings.en.json is readable");
    let strings: serde_json::Value = serde_json::from_str(&text).expect("copy file is valid JSON");
    strings
        .get(key)
        .and_then(serde_json::Value::as_str)
        .expect("copy key exists and is a string")
        .to_owned()
}

#[test]
fn hello_pet_matches_the_copy_file() {
    assert_eq!(pet_ffi::hello_pet(), copy_line("dev.hello_pet"));
}

#[test]
fn hello_pet_is_not_first_person() {
    // Rule 6: the pet does not speak for itself. Even the smoke-test line stays out of first person.
    let line = pet_ffi::hello_pet().to_lowercase();
    for word in line.split(|c: char| !c.is_alphanumeric() && c != '\'') {
        assert!(
            !matches!(word, "i" | "me" | "my" | "i'm"),
            "first-person word in: {line}"
        );
    }
}
