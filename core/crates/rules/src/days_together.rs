//! Rule 2: days together never goes down.

use crate::error::RuleViolation;
use pet_model::DaysTogether;

/// Checks that days together did not go down between two readings (rule 2).
pub fn check_never_decreases(
    before: DaysTogether,
    after: DaysTogether,
) -> Result<(), RuleViolation> {
    if after < before {
        Err(RuleViolation::DaysTogetherDecreased {
            before: before.count(),
            after: after.count(),
        })
    } else {
        Ok(())
    }
}

/// The value to show after a new reading: never lower than what was shown before (rule 2).
pub fn next_shown(previous: DaysTogether, observed: DaysTogether) -> DaysTogether {
    previous.merged_with(observed)
}
