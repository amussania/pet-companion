//! Rule 2: the shown days-together count never goes down, whatever readings arrive.

use pet_model::DaysTogether;
use proptest::prelude::*;
use rules::days_together::{check_never_decreases, next_shown};

#[test]
fn a_drop_is_a_violation() {
    let ten = DaysTogether::from_count(10);
    let nine = DaysTogether::from_count(9);
    assert!(check_never_decreases(ten, nine).is_err());
    assert!(check_never_decreases(nine, ten).is_ok());
    assert!(check_never_decreases(ten, ten).is_ok());
}

proptest! {
    #[test]
    fn shown_count_never_decreases(readings in proptest::collection::vec(0u32..10_000, 0..300)) {
        let mut shown = DaysTogether::ZERO;
        for r in readings {
            let next = next_shown(shown, DaysTogether::from_count(r));
            prop_assert!(check_never_decreases(shown, next).is_ok());
            shown = next;
        }
    }
}
