//! Rule 1 (and the state side of rule 7) as checkable code.
//!
//! Every mood and behaviour name is split into tokens and compared with the forbidden word
//! list in `data/forbidden_state_words.txt`. The model already has no such variant; this check
//! makes sure nobody adds one later, under any spelling of the name.

use crate::error::RuleViolation;
use crate::word_list::forbidden_state_words;
use pet_model::{Behaviour, Mood};

/// Splits a name such as `NapInFavouriteSpot` or `nap_in_favourite_spot` into lower-case tokens.
pub fn name_tokens(name: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut prev_lower_or_digit = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            prev_lower_or_digit = false;
            continue;
        }
        if c.is_uppercase() && prev_lower_or_digit && !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
        prev_lower_or_digit = c.is_lowercase() || c.is_ascii_digit();
        current.extend(c.to_lowercase());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Checks one name against rule 1. Returns the first forbidden token found, as an error.
pub fn check_name(name: &str) -> Result<(), RuleViolation> {
    let words = forbidden_state_words();
    let tokens = name_tokens(name);
    let joined = tokens.concat();
    for word in words {
        if tokens.iter().any(|t| t == word) || joined == word {
            return Err(RuleViolation::ForbiddenStateName {
                name: name.to_owned(),
                word: word.to_owned(),
            });
        }
    }
    Ok(())
}

/// Rule 1: checks every mood and behaviour, by both its code and its Rust variant name.
pub fn check_all_state_names() -> Result<(), RuleViolation> {
    for mood in Mood::ALL {
        check_name(mood.code())?;
        check_name(&format!("{mood:?}"))?;
    }
    for behaviour in Behaviour::ALL {
        check_name(behaviour.code())?;
        check_name(&format!("{behaviour:?}"))?;
    }
    Ok(())
}
