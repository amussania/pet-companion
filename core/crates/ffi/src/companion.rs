//! `PetCore`: one pet's brain and store behind a lock. Every call does one thing: read the
//! moment, ask the core crates, save what changed, return names for the shell to show.

use crate::care_settings::CareSettings;
use crate::error::PetError;
use crate::export::device_export;
use crate::quiz;
use crate::records::{
    AwayInfo, FirstMeetingPlan, Moment, NewPet, PetCard, PetEvent, PetReminder, PetView,
};
use pet_brain::cues::{haptic_for, next_look_secs};
use pet_brain::meeting::first_meeting;
use pet_brain::quiz::traits_from_quiz;
use pet_brain::spots::{default_spot, place_for};
use pet_brain::{Brain, BrainState, Input, reminders};
use pet_model::{
    AwayKind, Behaviour, Pet, PetId, Place, ScreenSpot, Species, TemplateId, Timestamp,
};
use rules::reminders::{ReminderCheck, may_send};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use store::{CareState, Look, Store};

const DB_FILE: &str = "pet.sqlite";
const ART_DIR: &str = "art";
const SECONDS_PER_DAY: i64 = 86_400;

/// The pet on this device, awake in memory.
struct Live {
    pet: Pet,
    look: Look,
    brain: Brain,
}

/// The open store and the pet in it, if onboarding is done.
struct Open {
    store: Store,
    live: Option<Live>,
}

/// The pet core for one device. Safe to call from any thread.
#[derive(uniffi::Object)]
pub struct PetCore {
    dir: PathBuf,
    /// `None` once everything was erased.
    inner: Mutex<Option<Open>>,
}

fn save_care(store: &Store, live: &Live) -> Result<(), PetError> {
    let s = live.brain.state();
    store.save_care(
        live.pet.id(),
        &CareState {
            mood: s.mood,
            last_interaction: s.last_interaction,
            last_fed: s.last_fed,
            hello_day: s.hello_day,
            away: s.away,
        },
    )?;
    Ok(())
}

fn wake(store: &Store, pet: Pet, now: Timestamp) -> Result<Live, PetError> {
    let look = match store.look(pet.id())? {
        Some(look) => look,
        None => new_look(Species::Dog, &pet),
    };
    let settings = CareSettings::load(store)?;
    let seed = now.0.unsigned_abs();
    let brain = match store.care(pet.id())? {
        Some(c) => Brain::restore(
            pet.mode(),
            pet.traits(),
            BrainState {
                mood: c.mood,
                last_interaction: c.last_interaction,
                last_fed: c.last_fed,
                hello_day: c.hello_day,
                away: c.away,
            },
            now,
            seed,
        ),
        None => Brain::new(pet.mode(), pet.traits(), now, seed),
    };
    let mut brain = brain
        .with_species(look.species)
        .with_routine(settings.routine());
    brain.set_feeding(settings.feeding_on);
    let saved = brain.state();
    brain.settle(now);
    let live = Live { pet, look, brain };
    if live.brain.state() != saved {
        save_care(store, &live)?;
    }
    Ok(live)
}

fn new_look(species: Species, pet: &Pet) -> Look {
    Look {
        species,
        template: TemplateId::default_for(species),
        painting_job_id: None,
        art_file: None,
        spot: default_spot(pet.traits().sleep_spot),
        met: false,
    }
}

/// A painting's file name: letters, digits, `-`, `_` and `.` only, so it stays in the art folder.
fn safe_file_name(name: &str) -> bool {
    (1..=80).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

impl PetCore {
    fn lock(&self) -> MutexGuard<'_, Option<Open>> {
        // A panic elsewhere must not lock the person out of their pet.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn db_path(&self) -> PathBuf {
        self.dir.join(DB_FILE)
    }

    fn with_store<T>(
        &self,
        f: impl FnOnce(&mut Store) -> Result<T, PetError>,
    ) -> Result<T, PetError> {
        let mut inner = self.lock();
        f(&mut inner.as_mut().ok_or(PetError::Erased)?.store)
    }

    fn with_pet<T>(
        &self,
        f: impl FnOnce(&mut Store, &mut Live) -> Result<T, PetError>,
    ) -> Result<T, PetError> {
        let mut inner = self.lock();
        let open = inner.as_mut().ok_or(PetError::Erased)?;
        let live = open.live.as_mut().ok_or(PetError::NoPet)?;
        f(&mut open.store, live)
    }

    fn card(&self, store: &Store, live: &Live) -> Result<PetCard, PetError> {
        let art_path = live
            .look
            .art_file
            .as_ref()
            .map(|f| self.dir.join(ART_DIR).join(f))
            .filter(|p| p.is_file())
            .map(|p| p.display().to_string());
        Ok(PetCard {
            id: live.pet.id().as_str().to_owned(),
            name: live.pet.name().to_owned(),
            mode: live.pet.mode().into(),
            mode_code: live.pet.mode().code().to_owned(),
            species: live.look.species.code().to_owned(),
            template_id: live.look.template.as_str().to_owned(),
            art_path,
            painting_job_id: live.look.painting_job_id.clone(),
            met: live.look.met,
            days_together: store.days_together(live.pet.id())?.count(),
            away: live.brain.away().map(|a| AwayInfo {
                kind: a.kind.code().to_owned(),
                until_utc: a.until.map(|t| t.0),
            }),
            feeding: CareSettings::load(store)?.feeding_on,
        })
    }
}

fn view(
    store: &Store,
    live: &Live,
    event: PetEvent,
    moment: &Moment,
    behaviour: Behaviour,
) -> Result<PetView, PetError> {
    let away = live.brain.away();
    let peckish = live.brain.is_peckish();
    let vibrate = CareSettings::load(store)?.vibration_on && !moment.do_not_disturb;
    let place = if event == PetEvent::CalledByName && away.is_none() {
        Place::Person
    } else {
        place_for(behaviour, peckish)
    };
    Ok(PetView {
        behaviour: behaviour.code().to_owned(),
        place: place.code().to_owned(),
        text_key: format!("pet.does.{}.{}", behaviour.code(), live.pet.mode().code()),
        haptic: haptic_for(event.to_brain(moment.day()), behaviour, vibrate)
            .code()
            .to_owned(),
        spot_x: live.look.spot.x(),
        spot_y: live.look.spot.y(),
        peckish,
        visible: away.is_none_or(|a| a.kind == AwayKind::Rest),
        next_step_secs: next_look_secs(behaviour, away.is_some()),
        days_together: store.days_together(live.pet.id())?.count(),
    })
}

#[uniffi::export]
impl PetCore {
    /// Opens the core in a private folder of the app and loads the pet, if there is one.
    /// The folder belongs to the core: `erase_everything` removes what is in it.
    #[uniffi::constructor]
    pub fn open(data_dir: String, moment: Moment) -> Result<Arc<Self>, PetError> {
        let dir = PathBuf::from(data_dir);
        std::fs::create_dir_all(dir.join(ART_DIR)).map_err(|e| PetError::Storage(e.to_string()))?;
        let store = Store::open(&dir.join(DB_FILE))?;
        let live = match store.first_pet()? {
            Some(pet) => Some(wake(&store, pet, moment.at())?),
            None => None,
        };
        Ok(Arc::new(Self {
            dir,
            inner: Mutex::new(Some(Open { store, live })),
        }))
    }

    /// The pet on this device, or `None` before onboarding. A rest or pause whose time is up
    /// has ended by the time this returns (F-33).
    pub fn pet(&self, moment: Moment) -> Result<Option<PetCard>, PetError> {
        let mut inner = self.lock();
        let Open { store, live } = inner.as_mut().ok_or(PetError::Erased)?;
        let Some(live) = live.as_mut() else {
            return Ok(None);
        };
        let before = live.brain.state();
        live.brain.settle(moment.at());
        if live.brain.state() != before {
            save_care(store, live)?;
        }
        self.card(store, live).map(Some)
    }

    /// Creates the pet from onboarding (F-02). The mode is the person's own choice (X-04).
    pub fn create_pet(&self, new_pet: NewPet, moment: Moment) -> Result<PetCard, PetError> {
        let mut inner = self.lock();
        let Open { store, live } = inner.as_mut().ok_or(PetError::Erased)?;
        if live.is_some() {
            return Err(PetError::PetExists);
        }
        let traits = traits_from_quiz(&quiz::read(&new_pet.answers)?);
        let species = Species::from_code(&new_pet.species)?;
        let pet = Pet::new(
            PetId::new(new_pet.id)?,
            new_pet.name,
            new_pet.mode.into(),
            traits,
            moment.at(),
        )?;
        let look = new_look(species, &pet);
        let state = BrainState::just_met(moment.at(), moment.day());
        store.insert_new_pet(
            &pet,
            &look,
            &CareState {
                mood: state.mood,
                last_interaction: state.last_interaction,
                last_fed: state.last_fed,
                hello_day: state.hello_day,
                away: state.away,
            },
        )?;
        let made = live.insert(wake(store, pet, moment.at())?);
        self.card(store, made)
    }

    /// The first meeting (F-01). `autoplay` is false in Forever mode, always (rule 7).
    pub fn first_meeting(&self) -> Result<FirstMeetingPlan, PetError> {
        self.with_pet(|_, live| {
            let mode = live.pet.mode();
            let plan = first_meeting(mode, live.pet.traits());
            Ok(FirstMeetingPlan {
                autoplay: plan.autoplay,
                moves: plan.moves.iter().map(|b| b.code().to_owned()).collect(),
                text_key: format!("pet.first_meeting.{}", mode.code()),
            })
        })
    }

    /// Marks the first meeting as played. Meeting the pet counts as a day together (F-19).
    pub fn finish_first_meeting(&self, moment: Moment) -> Result<(), PetError> {
        self.with_pet(|store, live| {
            let look = Look {
                met: true,
                ..live.look.clone()
            };
            store.save_look(live.pet.id(), &look)?;
            live.look = look;
            store.record_interaction(live.pet.id(), moment.day())?;
            Ok(())
        })
    }

    /// Tells the pet what happened and returns what to show (rules 1 and 7 are enforced in the
    /// brain). While the pet rests or is paused nothing changes, not even days together (F-33).
    pub fn step(&self, event: PetEvent, moment: Moment) -> Result<PetView, PetError> {
        self.with_pet(|store, live| {
            let before = live.brain.state();
            live.brain.set_do_not_disturb(moment.do_not_disturb);
            let behaviour = live.brain.step(Input {
                now: moment.at(),
                local_minute: moment.minute(),
                event: event.to_brain(moment.day()),
            });
            if live.brain.away().is_none() {
                if event.is_with_the_pet() {
                    store.record_interaction(live.pet.id(), moment.day())?;
                }
                if let PetEvent::Dropped { x, y } = event {
                    live.look.spot = ScreenSpot::new(x, y);
                    store.save_look(live.pet.id(), &live.look)?;
                }
            }
            if live.brain.state() != before {
                save_care(store, live)?;
            }
            view(store, live, event, &moment, behaviour)
        })
    }

    /// Lets the pet rest (`rest`) or pauses visits (`pause`), for some days or, with `None`, as
    /// long as the person needs (F-33). Free forever; nothing changes meanwhile.
    pub fn begin_away(
        &self,
        kind: String,
        days: Option<u32>,
        moment: Moment,
    ) -> Result<PetCard, PetError> {
        let kind = AwayKind::from_code(&kind)?;
        self.with_pet(|store, live| {
            let until = days.map(|d| {
                Timestamp(
                    moment
                        .now_utc
                        .saturating_add(i64::from(d).saturating_mul(SECONDS_PER_DAY)),
                )
            });
            live.brain.begin_away(kind, moment.at(), until);
            save_care(store, live)?;
            self.card(store, live)
        })
    }

    /// Ends a rest or pause. The pet is as it was, and glad (F-33, rule 1).
    pub fn end_away(&self, moment: Moment) -> Result<PetCard, PetError> {
        self.with_pet(|store, live| {
            live.brain.end_away(moment.at());
            save_care(store, live)?;
            self.card(store, live)
        })
    }

    /// The settings for the pet's day.
    pub fn settings(&self) -> Result<CareSettings, PetError> {
        self.with_store(|store| CareSettings::load(store))
    }

    /// Saves the settings and uses them at once.
    pub fn save_settings(&self, settings: CareSettings) -> Result<(), PetError> {
        let mut inner = self.lock();
        let Open { store, live } = inner.as_mut().ok_or(PetError::Erased)?;
        settings.save(store)?;
        if let Some(live) = live {
            live.brain.set_routine(settings.routine());
            live.brain.set_feeding(settings.feeding_on);
        }
        Ok(())
    }

    /// The reminder to bring right now, if rule 3 allows one (F-20). It is counted before it is
    /// returned, under one lock, so at most 2 a day ever come out of here, restarts included.
    pub fn claim_reminder(&self, moment: Moment) -> Result<Option<PetReminder>, PetError> {
        self.with_pet(|store, live| {
            // Never before the person chose to meet the pet (F-01, rule 7).
            if !live.look.met {
                return Ok(None);
            }
            let settings = CareSettings::load(store)?;
            let routine = settings.routine();
            let sent = store.reminders_sent_on(moment.day())?;
            let Some(kind) = reminders::due(moment.day(), moment.minute(), &routine, &sent) else {
                return Ok(None);
            };
            let allowed = may_send(&ReminderCheck {
                enabled: settings.reminders_on,
                away: live
                    .brain
                    .away()
                    .is_some_and(|a| a.until.is_none_or(|t| t > moment.at())),
                do_not_disturb: moment.do_not_disturb,
                minute: moment.minute(),
                quiet: routine.quiet,
                sent_today: u32::try_from(sent.len()).unwrap_or(u32::MAX),
            });
            if allowed.is_err() {
                return Ok(None);
            }
            store.record_reminder(moment.day(), kind, moment.at())?;
            Ok(Some(PetReminder {
                kind: kind.code().to_owned(),
                text_key: format!(
                    "notification.pet.{}.{}",
                    kind.code(),
                    live.pet.mode().code()
                ),
            }))
        })
    }

    /// When to call `claim_reminder` next, in UTC seconds, or `None` while reminders are off or
    /// the person has not met a pet yet.
    pub fn next_reminder_check(&self, moment: Moment) -> Result<Option<i64>, PetError> {
        let inner = self.lock();
        let Open { store, live } = inner.as_ref().ok_or(PetError::Erased)?;
        let settings = CareSettings::load(store)?;
        let met = live.as_ref().is_some_and(|l| l.look.met);
        if !met || !settings.reminders_on {
            return Ok(None);
        }
        let sent = store.reminders_sent_on(moment.day())?;
        let next = reminders::next_check(
            moment.at(),
            moment.utc_offset_secs,
            &settings.routine(),
            &sent,
        );
        Ok(next.map(|t| t.0))
    }

    /// Remembers the painting job started on the backend, so the app can ask about it later.
    pub fn painting_started(&self, job_id: String) -> Result<(), PetError> {
        self.with_pet(|store, live| {
            let look = Look {
                painting_job_id: Some(job_id),
                ..live.look.clone()
            };
            store.save_look(live.pet.id(), &look)?;
            live.look = look;
            Ok(())
        })
    }

    /// The painting has arrived: its file is in `art_dir()` and the backend chose this body.
    pub fn painting_ready(
        &self,
        template_id: String,
        art_file: String,
    ) -> Result<PetCard, PetError> {
        if !safe_file_name(&art_file) {
            return Err(PetError::UnknownCode("painting file name".to_owned()));
        }
        let template = TemplateId::new(template_id)?;
        self.with_pet(|store, live| {
            let look = Look {
                template,
                art_file: Some(art_file),
                ..live.look.clone()
            };
            store.save_look(live.pet.id(), &look)?;
            live.look = look;
            self.card(store, live)
        })
    }

    /// The person deleted the painting: forgets it and removes its files from this device. The
    /// pet is drawn as the plain stand-in again.
    pub fn painting_removed(&self) -> Result<PetCard, PetError> {
        self.with_pet(|store, live| {
            let look = Look {
                painting_job_id: None,
                art_file: None,
                ..live.look.clone()
            };
            store.save_look(live.pet.id(), &look)?;
            live.look = look;
            remove_dir(&self.dir.join(ART_DIR))?;
            self.card(store, live)
        })
    }

    /// The private folder paintings are saved in.
    pub fn art_dir(&self) -> String {
        self.dir.join(ART_DIR).display().to_string()
    }

    /// Everything about the pet kept on this device, as readable JSON (X-02, rule 10).
    pub fn export_memories(&self) -> Result<String, PetError> {
        self.with_pet(|store, live| device_export(store, &live.pet))
    }

    /// Deletes everything on this device for good: the whole database file and the paintings
    /// (X-02, rule 10). The shell asks the person first and says it cannot be undone. If a file
    /// could not be removed this returns an error and can be called again.
    pub fn erase_everything(&self) -> Result<(), PetError> {
        let mut inner = self.lock();
        let db = self.db_path();
        match inner.take() {
            Some(open) => open.store.erase(&db)?,
            None => Store::remove_files(&db)?,
        }
        remove_dir(&self.dir.join(ART_DIR))
    }
}

/// Removes everything a `PetCore` kept in `data_dir` without opening it, for when its database
/// cannot be read (X-02). The same promise as `erase_everything`; no `PetCore` may be open there.
#[uniffi::export]
pub fn erase_data_dir(data_dir: String) -> Result<(), PetError> {
    let dir = PathBuf::from(data_dir);
    Store::remove_files(&dir.join(DB_FILE))?;
    remove_dir(&dir.join(ART_DIR))
}

fn remove_dir(dir: &Path) -> Result<(), PetError> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(PetError::Storage(e.to_string())),
    }
}
