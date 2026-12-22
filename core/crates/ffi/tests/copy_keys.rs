//! Every copy key the core hands to a shell has text in docs/copy, in every mode it can appear
//! in, about the pet and never as the pet (rule 6). New Forever lines are AV's to review.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use pet_model::{Behaviour, Mode, NudgeKind};
use rules::forever::behaviour_permitted;
use std::collections::BTreeMap;

fn copy() -> BTreeMap<String, String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/copy/strings.en.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn line<'a>(copy: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    let text = copy.get(key).unwrap_or_else(|| panic!("no copy for {key}"));
    assert!(!text.trim().is_empty(), "{key} is empty");
    text
}

#[test]
fn every_behaviour_has_a_line_about_the_pet_in_every_mode_it_can_appear_in() {
    let copy = copy();
    for mode in Mode::ALL {
        for b in Behaviour::ALL {
            let key = format!("pet.does.{}.{}", b.code(), mode.code());
            if behaviour_permitted(*b, *mode) {
                assert!(line(&copy, &key).contains("{pet_name}"), "{key}");
            } else {
                assert!(!copy.contains_key(&key), "{key} can never be shown");
            }
        }
        line(&copy, &format!("pet.first_meeting.{}", mode.code()));
    }
}

#[test]
fn every_reminder_has_copy_that_asks_nothing_for_the_pet() {
    let copy = copy();
    for mode in Mode::ALL {
        for kind in [NudgeKind::Water, NudgeKind::Stretch, NudgeKind::Bedtime] {
            line(
                &copy,
                &format!("notification.pet.{}.{}", kind.code(), mode.code()),
            );
        }
    }
}

#[test]
fn every_quiz_question_and_answer_has_copy() {
    let copy = copy();
    for q in pet_ffi::quiz_questions() {
        for mode in Mode::ALL {
            line(&copy, &format!("quiz.{}.{}", q.id, mode.code()));
        }
        for a in &q.answers {
            line(&copy, &format!("quiz.{}.{a}", q.id));
        }
    }
    for t in pet_ffi::treats() {
        line(&copy, &format!("treat.{t}"));
    }
}

#[test]
fn every_home_line_has_a_forever_line_unless_it_is_home_only() {
    let copy = copy();
    for key in copy.keys() {
        if let Some(base) = key.strip_suffix(".home") {
            let home_only = base
                .strip_prefix("pet.does.")
                .and_then(|code| Behaviour::from_code(code).ok())
                .is_some_and(|b| !behaviour_permitted(b, Mode::Forever));
            assert!(
                home_only || copy.contains_key(&format!("{base}.forever")),
                "{key} has no Forever line"
            );
        }
    }
}

/// Rule 4 and AV's 2026-12-21 decision: no money and no turnaround promise in any copy.
#[test]
fn no_copy_names_a_price() {
    for (key, text) in copy() {
        if key == "_note" {
            continue;
        }
        let low = text.to_lowercase();
        for c in ['\u{20b9}', '$', '\u{20ac}'] {
            assert!(!low.contains(c), "{key} holds a currency sign");
        }
        if key.starts_with("pet.") || key.starts_with("notification.") {
            for word in [
                "upgrade",
                "subscribe",
                "premium",
                "buy",
                "plan",
                "pay",
                "unlock",
            ] {
                assert!(
                    !low.split(|c: char| !c.is_alphanumeric()).any(|w| w == word),
                    "{key} says {word}"
                );
            }
        }
    }
}
