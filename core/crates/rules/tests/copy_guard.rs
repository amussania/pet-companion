//! X-03 copy guard tests: the real docs/copy passes, and every kind of banned line fails.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rules::copy_guard::{check_dir, scan_string};
use rules::{CopyGuardError, banned_copy};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn copy_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/copy")
}

/// A fresh, empty temp directory for one test.
fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "pet-copy-guard-{}-{}-{}",
        std::process::id(),
        name,
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_real_copy_directory_passes() {
    let report = check_dir(&copy_dir()).expect("docs/copy must pass the copy guard");
    assert!(report.files >= 1);
    assert!(report.strings >= 1);
}

#[test]
fn every_banned_phrase_is_caught_in_any_casing() {
    for phrase in banned_copy() {
        let line = format!("Bruno looks up. {} Then naps.", phrase.to_uppercase());
        assert!(
            !scan_string("f.json", "pet.x", &line).is_empty(),
            "missed {phrase:?}"
        );
    }
}

#[test]
fn curly_apostrophes_and_extra_spaces_do_not_slip_through() {
    assert!(!scan_string("f", "k", "Don\u{2019}t leave Bruno alone").is_empty());
    assert!(!scan_string("f", "k", "Bruno  misses\tyou").is_empty());
    assert!(!scan_string("f", "k", "Please COME\nBACK").is_empty());
}

#[test]
fn matches_are_word_bounded() {
    // "hurtle" contains a banned word but is not it.
    assert!(scan_string("f", "k", "Bruno hurtles after the ball").is_empty());
    assert!(scan_string("f", "k", "Bruno found a sunny spot by the window.").is_empty());
}

#[test]
fn hungry_is_banned_in_notifications_and_widgets_only() {
    assert!(!scan_string("f", "notification.pet.snack", "Bruno is hungry").is_empty());
    assert!(!scan_string("f", "widget.family.line", "Bruno is hungry").is_empty());
    assert!(scan_string("f", "pet.feed.cue", "Bruno looks hungry for a biscuit").is_empty());
}

#[test]
fn pet_lines_cannot_be_first_person() {
    for line in [
        "I want a biscuit",
        "Pet me please",
        "That is my ball",
        "I\u{2019}m right here",
    ] {
        assert!(
            !scan_string("f", "pet.line", line).is_empty(),
            "missed {line:?}"
        );
    }
    assert!(scan_string("f", "pet.line", "Bruno wags.").is_empty());
    // Settings copy is the app's voice, not the pet's.
    assert!(scan_string("f", "settings.export", "Export my memories").is_empty());
}

#[test]
fn a_banned_line_in_any_language_file_fails_the_directory() {
    let dir = temp_dir("lang");
    fs::write(dir.join("strings.en.json"), r#"{"pet.ok": "Bruno wags."}"#).unwrap();
    fs::create_dir_all(dir.join("hi")).unwrap();
    fs::write(
        dir.join("hi").join("strings.hi.json"),
        r#"{"notification": {"pet": {"line": "Bruno misses you"}}}"#,
    )
    .unwrap();
    match check_dir(&dir) {
        Err(CopyGuardError::Violations(v)) => {
            assert_eq!(v.len(), 1);
            assert_eq!(v[0].file, "hi/strings.hi.json");
            assert_eq!(v[0].key, "notification.pet.line");
            assert_eq!(v[0].phrase, "misses you");
        }
        other => panic!("expected violations, got {other:?}"),
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plain_text_copy_files_are_scanned_too() {
    let dir = temp_dir("txt");
    fs::write(dir.join("store-listing.txt"), "Bruno is waiting for you").unwrap();
    assert!(matches!(
        check_dir(&dir),
        Err(CopyGuardError::Violations(_))
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bad_json_and_empty_directories_never_pass() {
    let dir = temp_dir("badjson");
    fs::write(dir.join("strings.en.json"), "{ not json").unwrap();
    assert!(matches!(check_dir(&dir), Err(CopyGuardError::Json { .. })));
    let _ = fs::remove_dir_all(&dir);

    let empty = temp_dir("empty");
    assert!(matches!(check_dir(&empty), Err(CopyGuardError::Empty(_))));
    let _ = fs::remove_dir_all(&empty);

    let missing = temp_dir("missing").join("nope");
    assert!(matches!(
        check_dir(&missing),
        Err(CopyGuardError::Io { .. })
    ));
}
