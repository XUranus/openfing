use std::time::{SystemTime, UNIX_EPOCH};

/// Returns the current time as seconds since the UNIX epoch.
pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
