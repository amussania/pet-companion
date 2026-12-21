//! Errors for rule checks and the copy guard.

use thiserror::Error;

/// A hard rule from CLAUDE.md section 2 was broken.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RuleViolation {
    /// Rule 1 or 7: a state, mood or behaviour name contains a forbidden word.
    #[error("rule 1/7: name {name:?} contains forbidden word {word:?}")]
    ForbiddenStateName {
        /// The offending name.
        name: String,
        /// The forbidden token found in it.
        word: String,
    },
    /// Rule 2: days together went down.
    #[error("rule 2: days together went from {before} to {after}")]
    DaysTogetherDecreased {
        /// The count before.
        before: u32,
        /// The count after.
        after: u32,
    },
    /// Rule 7: a behaviour whose tone Forever mode does not allow.
    #[error("rule 7: behaviour {behaviour} is not allowed in Forever mode")]
    NotAllowedInForever {
        /// The behaviour code.
        behaviour: &'static str,
    },
}

/// One banned line found by the copy guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyViolation {
    /// The file, relative to the scanned copy directory.
    pub file: String,
    /// The copy key (dotted path in a JSON file), or empty for a plain-text file.
    pub key: String,
    /// The banned phrase or word that matched.
    pub phrase: String,
    /// Which rule the match breaks.
    pub rule: &'static str,
}

impl std::fmt::Display for CopyViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} [{}] {:?} breaks {}",
            self.file, self.key, self.phrase, self.rule
        )
    }
}

/// The copy guard could not pass the copy directory.
#[derive(Debug, Error)]
pub enum CopyGuardError {
    /// One or more banned phrases were found. Fails the build.
    #[error("copy guard found {} banned line(s): {}", .0.len(), .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Violations(Vec<CopyViolation>),
    /// A file could not be read. The guard never passes what it could not scan.
    #[error("copy guard could not read {path}: {source}")]
    Io {
        /// The path that failed.
        path: String,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A JSON copy file did not parse.
    #[error("copy guard could not parse {path}: {source}")]
    Json {
        /// The path that failed.
        path: String,
        /// The underlying error.
        source: serde_json::Error,
    },
    /// The copy directory held no files, so nothing was checked.
    #[error("copy guard found no copy files in {0}")]
    Empty(String),
}
