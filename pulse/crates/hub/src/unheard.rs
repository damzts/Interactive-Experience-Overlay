//! Tells the host when her voice has nowhere to play, which is easy to miss from behind a game.

use crate::hub::Hub;
use std::{sync::Arc, time::Duration};

/// OBS needs a moment to open the page, and a page that lost the hub is back in seconds.
const PATIENCE: u32 = 30;

/// Seconds in a row without a page that plays sound.
#[derive(Default)]
struct Silence(u32);

impl Silence {
    /// Called once a second. True when it is time to say so, which is once for each absence.
    fn look(&mut self, audible: bool) -> bool {
        self.0 = if audible { 0 } else { self.0.saturating_add(1) };
        self.0 == PATIENCE
    }
}

/// Only for a hub where a persona has a voice.
pub fn watch(hub: Arc<Hub>) {
    tokio::spawn(async move {
        let mut silence = Silence::default();
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if silence.look(hub.bus().is_audible()) {
                tracing::warn!(
                    "nobody can hear her: no overlay that plays sound is connected. Is the browser source in OBS on?"
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_said_once_for_each_time_the_overlay_is_gone() {
        let mut silence = Silence::default();
        let mut told = |audible, seconds| (0..seconds).filter(|_| silence.look(audible)).count();
        assert_eq!(told(false, PATIENCE - 1), 0, "OBS is still starting");
        assert_eq!(told(true, 1), 0);
        assert_eq!(told(false, PATIENCE * 10), 1);
        assert_eq!(told(true, 100), 0);
        assert_eq!(told(false, PATIENCE * 10), 1);
    }
}
