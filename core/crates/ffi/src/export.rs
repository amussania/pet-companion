//! Everything about the pet that is kept on this device, as readable JSON (X-02, rule 10). The
//! account's own export comes from the backend; the shell puts both in one file.

use crate::care_settings::CareSettings;
use crate::error::PetError;
use pet_model::{Pet, SleepSpot, Toy};
use serde_json::json;
use store::Store;

/// The export of one pet and its memories. Times are UTC seconds.
pub(crate) fn device_export(store: &Store, pet: &Pet) -> Result<String, PetError> {
    let t = pet.traits();
    let look = store.look(pet.id())?;
    let care = store.care(pet.id())?;
    let s = CareSettings::load(store)?;
    let memories: Vec<_> = store
        .memories(pet.id())?
        .into_iter()
        .map(|m| {
            json!({
                "id": m.id.as_str(),
                "saved_at_utc": m.created_at.0,
                "kind": m.kind.code(),
                "text": m.body,
            })
        })
        .collect();
    let value = json!({
        "pet": {
            "id": pet.id().as_str(),
            "name": pet.name(),
            "mode": pet.mode().code(),
            "met_at_utc": pet.created_at().0,
            "days_together": store.days_together(pet.id())?.count(),
            "species": look.as_ref().map(|l| l.species.code()),
            "body": look.as_ref().map(|l| l.template.as_str()),
            "painting_file": look.as_ref().and_then(|l| l.art_file.as_deref()),
            "painting_job_id": look.as_ref().and_then(|l| l.painting_job_id.as_deref()),
            "last_time_together_utc": care.map(|c| c.last_interaction.0),
            "last_fed_utc": care.map(|c| c.last_fed.0),
            "resting_or_paused": care.and_then(|c| c.away).map(|a| a.kind.code()),
        },
        "quirks": {
            "energy": t.energy.code(),
            "affection": t.affection.code(),
            "sleeping_spot": SleepSpot::code(t.sleep_spot),
            "favourite_toy": t.favourite_toy.map(Toy::code),
            "head_tilt": t.head_tilt,
            "pressure_cooker_whistle": t.whistle_reaction,
            "post_dinner_zoomies": t.zoomies_after_dinner,
        },
        "settings": {
            "reminders_on": s.reminders_on,
            "sleep_on": s.sleep_on,
            "bedtime_minute": s.bedtime_minute,
            "wake_minute": s.wake_minute,
            "quiet_start_minute": s.quiet_start_minute,
            "quiet_end_minute": s.quiet_end_minute,
            "dinner_start_minute": s.dinner_start_minute,
            "dinner_end_minute": s.dinner_end_minute,
            "vibration_on": s.vibration_on,
            "overlay_on": s.overlay_on,
            "feeding_on": s.feeding_on,
        },
        "memories": memories,
    });
    Ok(format!("{value:#}"))
}
