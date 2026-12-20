//! Where the panel's log lines go. The app that shows the panel decides
//! (its own log file), by calling [`set_logger`] once at startup; until
//! then lines are dropped. Lines say what the owner did and what failed.

use std::sync::OnceLock;

/// Receives (level, message); level is "INFO" or "ERROR".
pub type Logger = fn(&str, &str);

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// Send the panel's log lines to `logger`. Only the first call counts.
pub fn set_logger(logger: Logger) {
    let _ = LOGGER.set(logger);
}

pub fn info(message: impl AsRef<str>) {
    write("INFO", message.as_ref());
}

pub fn error(message: impl AsRef<str>) {
    write("ERROR", message.as_ref());
}

fn write(level: &str, message: &str) {
    if let Some(logger) = LOGGER.get() {
        logger(level, message);
    }
}
