//! Rule 1: no mood or behaviour name describes illness, injury, starvation, leaving or death.

use rules::pet_state::{check_all_state_names, check_name, name_tokens};

#[test]
fn every_mood_and_behaviour_name_is_clean() {
    check_all_state_names().unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn forbidden_names_are_caught_in_any_spelling() {
    for bad in [
        "Sick", "sick", "is_dead", "Dead", "Dying", "Starving", "Hungry", "Thin", "Gone",
        "RunAway", "run_away", "Runaway", "Injured", "Hurt", "in_pain", "Crying", "Scared", "Sad",
        "Lonely", "LostPet",
    ] {
        assert!(check_name(bad).is_err(), "accepted {bad:?}");
    }
}

#[test]
fn safe_names_pass() {
    for ok in [
        "Sleepy",
        "Sulky",
        "Wander",
        "HeadTilt",
        "nap_in_favourite_spot",
        "EarPerk",
    ] {
        assert!(check_name(ok).is_ok(), "rejected {ok:?}");
    }
}

#[test]
fn tokenizer_splits_camel_and_snake_case() {
    assert_eq!(
        name_tokens("NapInFavouriteSpot"),
        ["nap", "in", "favourite", "spot"]
    );
    assert_eq!(
        name_tokens("nap_in_favourite_spot"),
        ["nap", "in", "favourite", "spot"]
    );
}
