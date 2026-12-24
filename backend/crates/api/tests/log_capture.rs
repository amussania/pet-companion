//! The log capture itself. A capture that silently loses lines would let the "never logged"
//! checks in `m4_local_studio.rs` and `m4_local_art_file.rs` pass on an empty log.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "common/log_capture.rs"]
mod log_capture;

use log_capture::LogCapture;
use tracing::Level;

/// One log statement, so both threads below share its place in the code.
fn say(who: &str) {
    tracing::info!("hello from {who}");
}

/// Tests in one binary run at the same time, and most of them collect no log. Such a test may be
/// the first to reach a log statement while another test is collecting; `tracing` remembers per
/// statement whether anyone wants it, and must not remember "nobody" for the whole binary.
#[test]
fn a_statement_first_reached_by_a_thread_without_a_log_is_still_collected() {
    let log = LogCapture::start(Level::DEBUG);
    std::thread::spawn(|| say("the other test"))
        .join()
        .expect("thread");
    say("this test");
    let text = log.text();
    assert!(text.contains("hello from this test"), "collected: {text:?}");
    assert!(!text.contains("the other test"), "only this thread: {text}");
}
