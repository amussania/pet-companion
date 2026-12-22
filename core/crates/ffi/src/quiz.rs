//! The quirk quiz as data (F-02): the shells draw whatever questions the core lists, so a new
//! question never needs shell logic. Wording is in docs/copy under `quiz.<question>` and
//! `quiz.<question>.<answer>`.

use crate::error::PetError;
use pet_model::{CuddleAnswer, EnergyAnswer, QuizAnswers, SleepSpot, Toy};

const YES: &str = "yes";
const NO: &str = "no";
const NO_TOY: &str = "none";

/// One quiz question and the answers it offers. Every question can be skipped.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QuizQuestion {
    /// The question's code.
    pub id: String,
    /// The codes of its answers, in the order to show them.
    pub answers: Vec<String>,
}

/// An answer the person picked.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QuizAnswer {
    /// The question's code.
    pub question: String,
    /// The answer's code.
    pub answer: String,
}

fn question(id: &str, answers: impl IntoIterator<Item = &'static str>) -> QuizQuestion {
    QuizQuestion {
        id: id.to_owned(),
        answers: answers.into_iter().map(str::to_owned).collect(),
    }
}

/// Every quirk quiz question, in order (F-02).
#[uniffi::export]
pub fn quiz_questions() -> Vec<QuizQuestion> {
    vec![
        question("energy", EnergyAnswer::ALL.iter().map(|a| a.code())),
        question("cuddles", CuddleAnswer::ALL.iter().map(|a| a.code())),
        question("sleeping_spot", SleepSpot::ALL.iter().map(|a| a.code())),
        question(
            "favourite_toy",
            Toy::ALL.iter().map(|a| a.code()).chain([NO_TOY]),
        ),
        question("head_tilt", [YES, NO]),
        question("pressure_cooker_whistle", [YES, NO]),
        question("post_dinner_zoomies", [YES, NO]),
    ]
}

fn yes_no(a: &QuizAnswer) -> Result<bool, PetError> {
    match a.answer.as_str() {
        YES => Ok(true),
        NO => Ok(false),
        other => Err(PetError::UnknownCode(format!("{}: {other}", a.question))),
    }
}

/// Reads the shell's answers. A question left out was skipped; an unknown code is an error,
/// never a guess.
pub(crate) fn read(answers: &[QuizAnswer]) -> Result<QuizAnswers, PetError> {
    let mut out = QuizAnswers::default();
    for a in answers {
        match a.question.as_str() {
            "energy" => out.energy = Some(EnergyAnswer::from_code(&a.answer)?),
            "cuddles" => out.cuddles = Some(CuddleAnswer::from_code(&a.answer)?),
            "sleeping_spot" => out.sleeping_spot = Some(SleepSpot::from_code(&a.answer)?),
            "favourite_toy" => {
                out.favourite_toy = Some(if a.answer == NO_TOY {
                    None
                } else {
                    Some(Toy::from_code(&a.answer)?)
                });
            }
            "head_tilt" => out.head_tilt = Some(yes_no(a)?),
            "pressure_cooker_whistle" => out.pressure_cooker_whistle = Some(yes_no(a)?),
            "post_dinner_zoomies" => out.post_dinner_zoomies = Some(yes_no(a)?),
            other => return Err(PetError::UnknownCode(format!("quiz question {other}"))),
        }
    }
    Ok(out)
}
