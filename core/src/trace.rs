//! Lines about slow or broken network work, for the app's log. `core` has no
//! log of its own: the app gives it one with `set_sink` (none: dropped).

use std::{sync::OnceLock, time::Duration};

static SINK: OnceLock<fn(&str)> = OnceLock::new();

pub fn set_sink(sink: fn(&str)) {
    let _ = SINK.set(sink);
}

pub fn note(line: impl AsRef<str>) {
    if let Some(sink) = SINK.get() {
        sink(line.as_ref());
    }
}

/// A request that takes longer than this is worth a line.
pub const SLOW: Duration = Duration::from_secs(3);

/// "4.2s"
pub fn secs(time: Duration) -> String {
    format!("{:.1}s", time.as_secs_f32())
}
