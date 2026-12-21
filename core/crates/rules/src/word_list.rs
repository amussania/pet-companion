//! Loads the word lists in `data/`. Lists live in text files so the gate does not flag them.

/// Banned copy phrases (rules 3, 6, 7, 16). Source: `data/banned_copy.txt`.
const BANNED_COPY: &str = include_str!("../data/banned_copy.txt");
/// Words banned only in notification and widget copy (rule 3).
const NOTIFICATION_ONLY: &str = include_str!("../data/notification_only_banned.txt");
/// Tokens no state, mood or behaviour name may contain (rules 1 and 7).
const FORBIDDEN_STATE_WORDS: &str = include_str!("../data/forbidden_state_words.txt");

fn parse(text: &'static str) -> Vec<&'static str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// Banned copy phrases, lower case, as listed in `data/banned_copy.txt`.
pub fn banned_copy() -> Vec<&'static str> {
    parse(BANNED_COPY)
}

/// Words banned in notification and widget copy only, lower case.
pub fn notification_only_banned() -> Vec<&'static str> {
    parse(NOTIFICATION_ONLY)
}

/// Tokens that no pet state, mood or behaviour name may contain, lower case.
pub fn forbidden_state_words() -> Vec<&'static str> {
    parse(FORBIDDEN_STATE_WORDS)
}
