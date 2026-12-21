//! Rule 2 property tests for the DaysTogether value: merging never lowers the count.

use pet_model::DaysTogether;
use proptest::prelude::*;

proptest! {
    #[test]
    fn merging_any_sequence_never_decreases(observations in proptest::collection::vec(any::<u32>(), 0..200)) {
        let mut days = DaysTogether::ZERO;
        for o in observations {
            let next = days.merged_with(DaysTogether::from_count(o));
            prop_assert!(next >= days);
            prop_assert!(next.count() >= o);
            days = next;
        }
    }
}
