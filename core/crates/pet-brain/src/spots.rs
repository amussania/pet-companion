//! Where on screen things happen: the favourite spot (F-06) and the place of each behaviour.

use pet_model::{Behaviour, Place, ScreenSpot, SleepSpot};

/// The favourite spot a new pet picks from its quiz answer, until the person drops it somewhere
/// else (F-06). Every spot keeps clear of the middle of the screen.
pub const fn default_spot(sleep_spot: SleepSpot) -> ScreenSpot {
    match sleep_spot {
        SleepSpot::Bed => ScreenSpot::new(880, 820),
        SleepSpot::Sofa => ScreenSpot::new(120, 760),
        // Up high, just under the notification bar.
        SleepSpot::SunnyWindow => ScreenSpot::new(880, 90),
        SleepSpot::Lap => ScreenSpot::new(500, 860),
        SleepSpot::UnderTable => ScreenSpot::new(120, 900),
        SleepSpot::Anywhere => ScreenSpot::new(880, 600),
    }
}

/// Where a behaviour happens. A peckish pet naps by its bowl (F-13).
pub const fn place_for(behaviour: Behaviour, peckish: bool) -> Place {
    match behaviour {
        Behaviour::SitByBowl | Behaviour::EatHappily => Place::Bowl,
        Behaviour::Nap | Behaviour::NapInFavouriteSpot if peckish => Place::Bowl,
        Behaviour::NapInFavouriteSpot | Behaviour::SleepCurled | Behaviour::MorningHello => {
            Place::HomeSpot
        }
        Behaviour::Wander | Behaviour::Zoomies | Behaviour::WhistleDash => Place::Roam,
        Behaviour::OddNap => Place::Somewhere,
        Behaviour::SulkyTurnAway => Place::Edge,
        Behaviour::IdleSit
        | Behaviour::Stretch
        | Behaviour::Yawn
        | Behaviour::Nap
        | Behaviour::Wag
        | Behaviour::HappyWiggle
        | Behaviour::RollOver
        | Behaviour::HeadTilt
        | Behaviour::EarPerk
        | Behaviour::PlayWithToy
        | Behaviour::ComicHuff
        | Behaviour::Purr
        | Behaviour::HappySpin
        | Behaviour::HeldUp
        | Behaviour::ShakeOff
        | Behaviour::SoftLanding
        | Behaviour::ChaseBall
        | Behaviour::BringBall
        | Behaviour::BorrowIcon => Place::Here,
    }
}
