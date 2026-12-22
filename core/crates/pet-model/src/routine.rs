//! The person's daily routine, set by them and kept on the device.

use crate::time::MinuteWindow;

/// When dinner, sleep and quiet hours are, in the device's local time. Every value can be
/// changed in settings; the defaults live in pet-brain's tuning module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Routine {
    /// Dinner time, for the after-dinner zoomies (AV, 2026-12-21: changeable in settings).
    pub dinner: MinuteWindow,
    /// Bedtime to wake time (F-16). `None` when the person switched sleeping along off.
    pub sleep: Option<MinuteWindow>,
    /// No pet reminder is sent in these hours (F-20, rule 3).
    pub quiet: MinuteWindow,
}
