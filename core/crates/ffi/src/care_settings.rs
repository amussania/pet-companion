//! What the person can change in settings, stored as plain key and value. A missing or
//! unreadable value falls back to its default, so a bad row can never stop the app.

use crate::error::PetError;
use pet_brain::tuning::default_routine;
use pet_model::{MinuteWindow, Mode, Routine};
use store::Store;

const MINUTES_IN_DAY: u16 = 1_440;

/// Settings for the pet's day, in local minutes after midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CareSettings {
    /// Whether the pet may bring reminders (F-20).
    pub reminders_on: bool,
    /// Whether the pet sleeps when the person does (F-16).
    pub sleep_on: bool,
    /// Bedtime.
    pub bedtime_minute: u16,
    /// Wake time.
    pub wake_minute: u16,
    /// Start of quiet hours: no pet reminders (rule 3).
    pub quiet_start_minute: u16,
    /// End of quiet hours.
    pub quiet_end_minute: u16,
    /// Start of dinner time (after-dinner zoomies).
    pub dinner_start_minute: u16,
    /// End of dinner time.
    pub dinner_end_minute: u16,
    /// Whether petting vibrates softly (F-14).
    pub vibration_on: bool,
    /// Whether the person wants the pet over other apps.
    pub overlay_on: bool,
    /// Whether the pet has a bowl: treats and the peckish cue (F-13). Feeding is marked high
    /// grief risk, so in Forever mode it stays off until the person turns it on.
    pub feeding_on: bool,
}

impl CareSettings {
    /// The settings a new pet starts with. The overlay is off until the person turns it on.
    pub(crate) fn defaults() -> Self {
        let r = default_routine();
        let sleep = r.sleep.unwrap_or(r.quiet);
        Self {
            reminders_on: true,
            sleep_on: r.sleep.is_some(),
            bedtime_minute: sleep.start.get(),
            wake_minute: sleep.end.get(),
            quiet_start_minute: r.quiet.start.get(),
            quiet_end_minute: r.quiet.end.get(),
            dinner_start_minute: r.dinner.start.get(),
            dinner_end_minute: r.dinner.end.get(),
            vibration_on: true,
            overlay_on: false,
            feeding_on: false,
        }
    }

    pub(crate) fn load(store: &Store) -> Result<Self, PetError> {
        let mut s = Self::defaults();
        s.feeding_on = store.first_pet()?.is_some_and(|p| p.mode() == Mode::Home);
        for (key, slot) in s.flags() {
            match store.setting(key)?.as_deref() {
                Some("1") => *slot = true,
                Some("0") => *slot = false,
                _ => {}
            }
        }
        for (key, slot) in s.minutes() {
            let saved = store.setting(key)?.and_then(|v| v.parse::<u16>().ok());
            if let Some(m) = saved.filter(|m| *m < MINUTES_IN_DAY) {
                *slot = m;
            }
        }
        Ok(s)
    }

    /// Saves every value together. A minute outside the day is refused.
    pub(crate) fn save(mut self, store: &mut Store) -> Result<(), PetError> {
        let mut rows: Vec<(&str, String)> = Vec::with_capacity(11);
        for (key, slot) in self.flags() {
            rows.push((key, u8::from(*slot).to_string()));
        }
        for (key, slot) in self.minutes() {
            if *slot >= MINUTES_IN_DAY {
                return Err(PetError::UnknownCode(format!("{key}: {slot}")));
            }
            rows.push((key, slot.to_string()));
        }
        store.set_settings(&rows)?;
        Ok(())
    }

    pub(crate) fn routine(&self) -> Routine {
        Routine {
            dinner: MinuteWindow::new(self.dinner_start_minute, self.dinner_end_minute),
            sleep: self
                .sleep_on
                .then(|| MinuteWindow::new(self.bedtime_minute, self.wake_minute)),
            quiet: MinuteWindow::new(self.quiet_start_minute, self.quiet_end_minute),
        }
    }

    fn flags(&mut self) -> [(&'static str, &mut bool); 5] {
        [
            ("reminders_on", &mut self.reminders_on),
            ("sleep_on", &mut self.sleep_on),
            ("vibration_on", &mut self.vibration_on),
            ("overlay_on", &mut self.overlay_on),
            ("feeding_on", &mut self.feeding_on),
        ]
    }

    fn minutes(&mut self) -> [(&'static str, &mut u16); 6] {
        [
            ("bedtime_minute", &mut self.bedtime_minute),
            ("wake_minute", &mut self.wake_minute),
            ("quiet_start_minute", &mut self.quiet_start_minute),
            ("quiet_end_minute", &mut self.quiet_end_minute),
            ("dinner_start_minute", &mut self.dinner_start_minute),
            ("dinner_end_minute", &mut self.dinner_end_minute),
        ]
    }
}
