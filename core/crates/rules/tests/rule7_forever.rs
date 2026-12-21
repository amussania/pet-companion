//! Rule 7: Forever mode only ever shows calm, playful or comic behaviours.

use pet_model::{Behaviour, Mode, Mood, Tone};
use rules::forever::*;

#[test]
fn shaped_behaviour_is_always_permitted_in_its_mode() {
    for &mode in Mode::ALL {
        for &b in Behaviour::ALL {
            let shaped = shape_behaviour(b, mode);
            assert!(
                behaviour_permitted(shaped, mode),
                "{b} -> {shaped} in {mode}"
            );
            assert!(check_behaviour(shaped, mode).is_ok());
        }
    }
}

#[test]
fn home_mode_is_unchanged() {
    for &b in Behaviour::ALL {
        assert_eq!(shape_behaviour(b, Mode::Home), b);
    }
}

#[test]
fn forever_forbids_sulk_and_startle_tones() {
    for &b in Behaviour::ALL {
        let ok = behaviour_permitted(b, Mode::Forever);
        assert_eq!(ok, !matches!(b.tone(), Tone::Sulk | Tone::Startle), "{b}");
    }
    assert!(check_behaviour(Behaviour::WhistleDash, Mode::Forever).is_err());
    assert!(check_behaviour(Behaviour::SulkyTurnAway, Mode::Forever).is_err());
}

#[test]
fn five_tap_grumble_stays_comic_in_forever() {
    assert_eq!(
        shape_behaviour(Behaviour::ComicHuff, Mode::Forever),
        Behaviour::ComicHuff
    );
    assert_eq!(Behaviour::ComicHuff.tone(), Tone::Comic);
}

#[test]
fn pressure_cooker_whistle_is_only_curiosity_in_forever() {
    assert_eq!(
        shape_behaviour(Behaviour::WhistleDash, Mode::Forever),
        Behaviour::EarPerk
    );
}

#[test]
fn forever_never_holds_a_sulky_mood() {
    for &m in Mood::ALL {
        let shaped = shape_mood(m, Mode::Forever);
        assert!(mood_permitted(shaped, Mode::Forever));
        assert_ne!(shaped, Mood::Sulky);
        assert_eq!(shape_mood(m, Mode::Home), m);
    }
}
