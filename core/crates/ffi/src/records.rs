//! The plain values that cross to the shells. Codes (behaviour, place, mood) travel as strings:
//! they are animation state names and copy keys on the other side.

use pet_brain::{Event, Interaction};
use pet_model::{LocalDay, LocalMinute, Mode, Timestamp, Treat};

/// Home or Forever (X-04). Chosen by the person; there is no default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PetMode {
    /// The pet is alive.
    Home,
    /// The pet has passed away.
    Forever,
}

impl From<PetMode> for Mode {
    fn from(m: PetMode) -> Self {
        match m {
            PetMode::Home => Mode::Home,
            PetMode::Forever => Mode::Forever,
        }
    }
}

impl From<Mode> for PetMode {
    fn from(m: Mode) -> Self {
        match m {
            Mode::Home => PetMode::Home,
            Mode::Forever => PetMode::Forever,
        }
    }
}

/// What only the device knows about right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Moment {
    /// Seconds since the Unix epoch, in UTC.
    pub now_utc: i64,
    /// The device's offset from UTC in seconds, daylight saving included.
    pub utc_offset_secs: i32,
    /// Whether the device is on do not disturb.
    pub do_not_disturb: bool,
}

impl Moment {
    pub(crate) fn at(&self) -> Timestamp {
        Timestamp(self.now_utc)
    }

    pub(crate) fn day(&self) -> LocalDay {
        LocalDay::from_utc(self.at(), self.utc_offset_secs)
    }

    pub(crate) fn minute(&self) -> LocalMinute {
        LocalMinute::from_utc(self.at(), self.utc_offset_secs)
    }
}

/// Something that happened, as a shell reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PetEvent {
    /// Time passed; ask for an idle behaviour.
    Tick,
    /// One tap on the pet (F-05, F-15).
    Tap,
    /// A stroke (F-14).
    Petted,
    /// A treat or a meal (F-13).
    Fed,
    /// The person called the pet by name (F-05).
    CalledByName,
    /// Press and hold lifted the pet (F-10).
    PickedUp,
    /// The pet was let go here, in thousandths of the screen. This becomes its favourite spot
    /// (F-06, F-10).
    Dropped {
        /// From the left.
        x: u16,
        /// From the top.
        y: u16,
    },
    /// The person threw the ball (F-17).
    BallThrown,
    /// The pet reached the ball (F-17).
    BallReached,
    /// The phone was unlocked (F-12).
    Unlocked,
    /// The app came to the front.
    PersonReturned,
    /// The person finished a nudge (F-21).
    NudgeDone,
}

impl PetEvent {
    pub(crate) fn to_brain(self, today: LocalDay) -> Event {
        match self {
            PetEvent::Tick => Event::Tick,
            PetEvent::Tap => Event::Tap,
            PetEvent::Petted => Event::Interaction(Interaction::Pet),
            PetEvent::Fed => Event::Interaction(Interaction::Feed),
            PetEvent::CalledByName => Event::Interaction(Interaction::CallName),
            PetEvent::PickedUp => Event::PickedUp,
            PetEvent::Dropped { .. } => Event::Dropped,
            PetEvent::BallThrown => Event::BallThrown,
            PetEvent::BallReached => Event::BallReached,
            PetEvent::Unlocked => Event::Unlocked(today),
            PetEvent::PersonReturned => Event::PersonReturned,
            PetEvent::NudgeDone => Event::NudgeDone,
        }
    }

    /// Whether this is something the person did with the pet, which counts today for days
    /// together (F-19, rule 2). Unlocking the phone or opening the app alone does not.
    pub(crate) fn is_with_the_pet(self) -> bool {
        match self {
            PetEvent::Tap
            | PetEvent::Petted
            | PetEvent::Fed
            | PetEvent::CalledByName
            | PetEvent::PickedUp
            | PetEvent::Dropped { .. }
            | PetEvent::BallThrown
            | PetEvent::NudgeDone => true,
            PetEvent::Tick
            | PetEvent::BallReached
            | PetEvent::Unlocked
            | PetEvent::PersonReturned => false,
        }
    }
}

/// A new pet, from onboarding.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NewPet {
    /// A new UUID. The backend uses the same id for photos and paintings.
    pub id: String,
    /// The pet's name.
    pub name: String,
    /// Home or Forever, as the person chose.
    pub mode: PetMode,
    /// `dog` or `cat`.
    pub species: String,
    /// Quiz answers; skipped questions are left out (F-02).
    pub answers: Vec<crate::quiz::QuizAnswer>,
}

/// A rest or pause in progress (F-33).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AwayInfo {
    /// `rest` or `pause`.
    pub kind: String,
    /// When it ends by itself, in UTC seconds, or `None` for as long as the person needs.
    pub until_utc: Option<i64>,
}

/// The pet on this device.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PetCard {
    /// The pet's id.
    pub id: String,
    /// The pet's name.
    pub name: String,
    /// Home or Forever.
    pub mode: PetMode,
    /// `home` or `forever`, the last part of a copy key.
    pub mode_code: String,
    /// `dog` or `cat`.
    pub species: String,
    /// The body template to draw.
    pub template_id: String,
    /// The painting's full path, once it is on the device.
    pub art_path: Option<String>,
    /// The painting job on the backend, once started.
    pub painting_job_id: Option<String>,
    /// Whether the first meeting has been played (F-01).
    pub met: bool,
    /// Days together (F-19, rule 2).
    pub days_together: u32,
    /// The rest or pause in progress.
    pub away: Option<AwayInfo>,
    /// Whether to offer treats (F-13). In Forever mode only once the person turned it on.
    pub feeding: bool,
}

/// What to show now.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PetView {
    /// The behaviour, which is the animation state name.
    pub behaviour: String,
    /// Where on screen it happens.
    pub place: String,
    /// The copy key of the short third-person line for it (rule 6), mode included.
    pub text_key: String,
    /// The vibration to play: `still`, `soft` or `purr`.
    pub haptic: String,
    /// The favourite spot, in thousandths of the screen width.
    pub spot_x: u16,
    /// The favourite spot, in thousandths of the screen height.
    pub spot_y: u16,
    /// Whether the pet would like a snack (F-13). A cue, never a warning.
    pub peckish: bool,
    /// False while visits are paused: the pet is not on the screen at all (F-33).
    pub visible: bool,
    /// Ask again after this many seconds if nothing happens.
    pub next_step_secs: u32,
    /// Days together (F-19).
    pub days_together: u32,
}

/// The first meeting, ready to play (F-01).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FirstMeetingPlan {
    /// True only in Home mode. When false, show a play button and wait (rule 7).
    pub autoplay: bool,
    /// The behaviours to play, in order.
    pub moves: Vec<String>,
    /// The copy key of the line shown with it.
    pub text_key: String,
}

/// A reminder the pet brings now (F-20). It has already been counted.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PetReminder {
    /// `water`, `stretch` or `bedtime`.
    pub kind: String,
    /// The copy key of its text.
    pub text_key: String,
}

/// The codes of the treats on offer (F-13).
#[uniffi::export]
pub fn treats() -> Vec<String> {
    Treat::ALL.iter().map(|t| t.code().to_owned()).collect()
}
