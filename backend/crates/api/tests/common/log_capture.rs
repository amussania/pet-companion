//! Collects the log of one test, for the tests that check what must never be logged.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex, OnceLock};
use tracing::level_filters::LevelFilter;
use tracing::subscriber::DefaultGuard;
use tracing::{Dispatch, Level};

/// A second log that wants nothing, kept for the life of the test binary.
///
/// `tracing` remembers for each log statement whether any log wants it. While only one log has ever
/// been made, it asks just the thread that reaches the statement first; a test running beside this
/// one has no log, so the answer kept for the whole binary would be "nobody", and this thread's
/// lines would be lost. With two logs alive it asks every log, whichever thread comes first.
/// The level is OFF so that making this one does not itself let other threads start asking.
static SECOND_LOG: OnceLock<Dispatch> = OnceLock::new();

/// The log lines this thread writes, from [`LogCapture::start`] until this is dropped.
pub struct LogCapture {
    lines: Lines,
    _guard: DefaultGuard,
}

impl LogCapture {
    /// Collects every line up to and including `level`.
    pub fn start(level: Level) -> Self {
        SECOND_LOG.get_or_init(|| {
            let nothing = tracing_subscriber::fmt().with_max_level(LevelFilter::OFF);
            Dispatch::new(nothing.finish())
        });
        let lines = Lines::default();
        let sink = lines.clone();
        let log = tracing_subscriber::fmt()
            .with_max_level(level)
            .with_writer(move || sink.clone())
            .finish();
        Self {
            lines,
            _guard: tracing::subscriber::set_default(log),
        }
    }

    /// Everything logged so far.
    pub fn text(&self) -> String {
        String::from_utf8(self.lines.0.lock().expect("log").clone()).expect("utf-8")
    }
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
