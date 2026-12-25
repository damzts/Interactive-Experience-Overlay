//! The PC's clock is corrected while she speaks. In a file of its own, because the clock is
//! shared by all tests of a file.

use pulse_core::Passes;
use pulse_hub::{Hub, host};
use pulse_link::{CLOCK_MOVED, unix_ms};
use pulse_persona::{HostGate, MouthNode};
use pulse_settings::cast::{Cast, Persona, Shared};
use serde_json::json;
use std::{
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};

#[tokio::test]
async fn a_line_ends_on_time_when_the_clock_goes_back_an_hour() {
    let hub = Hub::new(Passes::default());
    let cast = Cast::new(Shared::default(), vec![Persona::new("ene", "Ene", "a tease")]).unwrap();
    host(hub.clone(), move || Ok(HostGate::new(Some("7".into()), cast.clone(), false))).await.unwrap();
    host(hub.clone(), || Ok(MouthNode::new("main", &[]))).await.unwrap();
    let said = |topic: &str| hub.bus().recent().any(|s| s.topic == topic);
    let until = async |topic: &str| {
        let started = Instant::now();
        while !said(topic) {
            assert!(started.elapsed() < Duration::from_secs(6), "never: {topic}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let chat = json!({"id":"m","room":"r","login":"u","user_id":"7","display":"U","text":"!say hi"});
    hub.say("twitch", "twitch.chat", chat, None).unwrap();
    until("persona.speak").await;
    let before = unix_ms();
    CLOCK_MOVED.store(-3_600_000, Relaxed);
    assert!(unix_ms() < before);
    until("persona.done").await;
}
