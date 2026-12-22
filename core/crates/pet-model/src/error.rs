//! Errors raised by the model when parsing stored codes or validating new values.

use thiserror::Error;

/// A stored code did not match any variant of the named enum.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown {kind} code: {code:?}")]
pub struct ParseError {
    /// The enum that was being parsed, for example `Mode`.
    pub kind: &'static str,
    /// The code that did not match.
    pub code: String,
}

impl ParseError {
    /// Builds a parse error for enum `kind` and the rejected `code`.
    pub fn new(kind: &'static str, code: &str) -> Self {
        Self {
            kind,
            code: code.to_owned(),
        }
    }
}

/// A value could not be used to build a model type.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    /// A pet name was empty or only whitespace.
    #[error("a pet name cannot be empty")]
    EmptyName,
    /// An identifier was empty or only whitespace.
    #[error("an identifier cannot be empty")]
    EmptyId,
    /// A body template id held something other than lower-case letters, digits and underscores.
    #[error("a template id may only hold lower-case letters, digits and underscores")]
    BadTemplateId,
}
