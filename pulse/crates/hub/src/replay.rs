//! Feeds a recording into a fresh hub. Only `stage.*` is replayed, because it is what
//! viewers saw and it needs no node to run again.

use crate::Hub;
use pulse_wire::{Signal, topic};
use std::time::Duration;

/// Returns how many signals the hub accepted. `paced` keeps the recorded gaps.
pub async fn replay(hub: &Hub, recording: &str, paced: bool) -> Result<usize, String> {
    let (mut last, mut accepted) = (None, 0);
    for (i, line) in recording.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let sig: Signal = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        // The hub's own expiry runs again here, from the recorded `ttl_ms`.
        if sig.from == "hub" || !topic::matches("stage.*", &sig.topic) {
            continue;
        }
        if let Some(before) = last.filter(|_| paced) {
            tokio::time::sleep(Duration::from_millis(sig.at.saturating_sub(before))).await;
        }
        last = Some(sig.at);
        match hub.say(&sig.from, &sig.topic, sig.body, None) {
            Ok(_) => accepted += 1,
            Err(e) => tracing::warn!(line = i + 1, code = ?e.code, why = %e.why, "replay refused"),
        }
    }
    Ok(accepted)
}
