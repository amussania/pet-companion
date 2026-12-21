//! Keeps the rules crate's word lists a superset of the deterministic gate's lists, so the
//! build-time copy guard is never weaker than tools/qc-gate.js.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

/// Returns the quoted strings inside `const <name> = [ ... ];` in the gate script.
fn gate_array(name: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/qc-gate.js");
    let src = std::fs::read_to_string(path).expect("tools/qc-gate.js is readable");
    let start = src
        .find(&format!("const {name} = ["))
        .unwrap_or_else(|| panic!("{name} not found in the gate"));
    let body = &src[start..];
    let body = &body[body.find('[').unwrap() + 1..body.find("];").unwrap()];
    let mut out = Vec::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c == '\'' || c == '"' {
            let mut s = String::new();
            for d in chars.by_ref() {
                if d == c {
                    break;
                }
                s.push(d);
            }
            out.push(s.to_lowercase());
        }
    }
    assert!(!out.is_empty(), "{name} parsed empty");
    out
}

#[test]
fn banned_copy_covers_the_gate_list() {
    let ours = rules::banned_copy();
    for phrase in gate_array("BANNED") {
        assert!(
            ours.contains(&phrase.as_str()),
            "missing banned phrase {phrase:?}"
        );
    }
}

#[test]
fn notification_words_cover_the_gate_list() {
    let ours = rules::notification_only_banned();
    for word in gate_array("BANNED_NEEDS_CONTEXT") {
        assert!(ours.contains(&word.as_str()), "missing {word:?}");
    }
}

#[test]
fn forbidden_state_words_cover_the_gate_lists() {
    let ours = rules::forbidden_state_words();
    for word in gate_array("FORBIDDEN_STATES")
        .into_iter()
        .chain(gate_array("WARN_STATES"))
    {
        assert!(ours.contains(&word.as_str()), "missing state word {word:?}");
    }
}
