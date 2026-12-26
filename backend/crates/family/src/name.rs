//! Circle display names ("Didi"). A name is put in front of a care line, so it is the one piece of
//! family-written text that can reach the feed and the widget. It is checked here, before it is
//! stored, and never changed afterwards (rule 16, X-11).

use rules::copy_guard::scan_string;

/// Longest name, in characters. Matches the CHECK in migration 0003.
pub const MAX_NAME_CHARS: usize = 24;

const ABSENCE_WORDS: &str = include_str!("../data/absence_words.txt");

/// Joining marks of the Indian scripts that Unicode does not count as letters: the virama and
/// nukta signs, needed to write names such as कृष्णा.
const INDIC_MARKS: &[char] = &[
    '\u{93c}', '\u{94d}', '\u{9bc}', '\u{9cd}', '\u{a3c}', '\u{a4d}', '\u{abc}', '\u{acd}',
    '\u{b3c}', '\u{b4d}', '\u{bcd}', '\u{c4d}', '\u{cbc}', '\u{ccd}', '\u{d4d}',
];

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || INDIC_MARKS.contains(&c)
}

/// Lower case, straight apostrophes, everything else that is not part of a word read as a space,
/// with one space at each end so whole phrases can be looked for.
fn words(text: &str) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '\'' | '\u{2019}' => '\'',
            c if is_word_char(c) => c,
            _ => ' ',
        })
        .collect();
    let joined = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(" {joined} ")
}

/// Whether `text` holds a word that speaks of care that did not happen (rule 16).
pub fn speaks_of_absence(text: &str) -> bool {
    let text = words(text);
    ABSENCE_WORDS
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .any(|phrase| text.contains(&format!(" {phrase} ")))
}

/// The name as it will be kept: trimmed, single spaces. `None` when it is empty, too long, has no
/// letter, holds anything but letters, digits, spaces, `'`, `.` and `-` (so no line breaks,
/// invisible characters, markup or placeholders), or would read as absence or blame (rules 3, 16).
pub fn clean(raw: &str) -> Option<String> {
    let allowed = |c: char| is_word_char(c) || matches!(c, ' ' | '\'' | '\u{2019}' | '.' | '-');
    if raw.len() > MAX_NAME_CHARS * 8 || !raw.chars().all(allowed) {
        return None;
    }
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = (1..=MAX_NAME_CHARS).contains(&name.chars().count());
    let kind = !speaks_of_absence(&name) && scan_string("", "widget.name", &name).is_empty();
    (fits && name.chars().any(char::is_alphabetic) && kind).then_some(name)
}
