//! Which reminder the pet brings, and when (F-20). Whether it may is decided by
//! `rules::reminders::may_send`; this module only picks the kind and the next time to look.

use crate::tuning::{
    BEDTIME_LEAD_MINUTES, REMINDER_RETRY_SECS, STRETCH_END_MINUTE, STRETCH_START_MINUTE,
    WATER_END_MINUTE, WATER_START_MINUTE,
};
use pet_model::{LocalDay, LocalMinute, MinuteWindow, NudgeKind, Routine, Timestamp};

/// The reminders planned for a local day: two of water, stretch and bedtime, taking turns, so
/// the pet varies and never needs more than the daily cap.
pub fn plan(day: LocalDay, routine: &Routine) -> [NudgeKind; 2] {
    if routine.sleep.is_none() {
        return [NudgeKind::Water, NudgeKind::Stretch];
    }
    match day.0.rem_euclid(3) {
        0 => [NudgeKind::Water, NudgeKind::Bedtime],
        1 => [NudgeKind::Water, NudgeKind::Stretch],
        _ => [NudgeKind::Stretch, NudgeKind::Bedtime],
    }
}

/// The local window in which a reminder makes sense, or `None` if it never does.
pub fn window(kind: NudgeKind, routine: &Routine) -> Option<MinuteWindow> {
    match kind {
        NudgeKind::Water => Some(MinuteWindow::new(WATER_START_MINUTE, WATER_END_MINUTE)),
        NudgeKind::Stretch => Some(MinuteWindow::new(STRETCH_START_MINUTE, STRETCH_END_MINUTE)),
        NudgeKind::Bedtime => routine.sleep.map(|s| s.lead_in(BEDTIME_LEAD_MINUTES)),
        // A family note is never the pet's own idea (F-23, M5).
        NudgeKind::FamilyNote => None,
    }
}

/// The reminder due at this minute, leaving out kinds already sent today. A window that runs
/// past midnight ends at midnight here, so one bedtime can never bring a second reminder that
/// the next day's count would not know about.
pub fn due(
    day: LocalDay,
    minute: LocalMinute,
    routine: &Routine,
    sent_today: &[NudgeKind],
) -> Option<NudgeKind> {
    plan(day, routine).into_iter().find(|kind| {
        !sent_today.contains(kind)
            && window(*kind, routine).is_some_and(|w| w.contains(minute) && minute >= w.start)
    })
}

/// The next time worth asking again, in UTC, for a device at `utc_offset_seconds`. If a
/// reminder is due but was held back, that is a little later; otherwise the start of the next
/// planned window. `None` only when nothing is planned in the next three days.
pub fn next_check(
    now: Timestamp,
    utc_offset_seconds: i32,
    routine: &Routine,
    sent_today: &[NudgeKind],
) -> Option<Timestamp> {
    let today = LocalDay::from_utc(now, utc_offset_seconds);
    let minute = LocalMinute::from_utc(now, utc_offset_seconds);
    if due(today, minute, routine, sent_today).is_some() {
        return Some(Timestamp(now.0.saturating_add(REMINDER_RETRY_SECS)));
    }
    (0..=3)
        .flat_map(|ahead| {
            let day = LocalDay(today.0.saturating_add(ahead));
            plan(day, routine).into_iter().filter_map(move |kind| {
                if ahead == 0 && sent_today.contains(&kind) {
                    return None;
                }
                let start = window(kind, routine)?.start;
                Some(
                    i64::from(day.0) * 86_400 + i64::from(start.get()) * 60
                        - i64::from(utc_offset_seconds),
                )
            })
        })
        .filter(|at| *at > now.0)
        .min()
        .map(Timestamp)
}
