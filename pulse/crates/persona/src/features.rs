//! Starts the nodes of this crate that are on and need nothing but the hub. It does not know where they run.

use crate::{
    ChatAskerNode, ChatReaderNode, HostCaption, HostGate, IdleNode, NowNode, ThanksNode, ViewerGate, host_gate::Names,
    phrasebook::Phrasebook,
};
use pulse_link::{Error, Place};
use pulse_settings::{Given, effects};
use pulse_wire::world::By;

/// Those that offer a line without a model. The mouth has to be there already.
pub async fn talk(given: Given<'_>, place: &impl Place) -> Result<(), Error> {
    let Given { config, cast: Some(cast), seed, .. } = given else { return Ok(()) };
    if let Some(reader) = config.reader.clone() {
        let (gap, viewer_gap) = (reader.gap_seconds, reader.viewer_gap_seconds);
        let (gap_ms, viewer_gap_ms) = (gap.saturating_mul(1_000), viewer_gap.saturating_mul(1_000));
        let (cast, host_id) = (cast.clone(), config.host.user_id.clone());
        let node = move || {
            let node = ChatReaderNode::new(reader.every, gap_ms, viewer_gap_ms, &cast, host_id.clone());
            Ok(node.by(reader.who.clone()))
        };
        place.node(node).await?;
    }
    if let Some(idle) = config.idle.clone() {
        tracing::info!(seed, "phrasebook picks are seeded");
        let book = Phrasebook::open(given, &idle.phrasebook, cast)?;
        let gap_ms = idle.seconds.saturating_mul(1_000);
        place.node(move || Ok(IdleNode::new(gap_ms, book.clone()).by(idle.who.clone()))).await?;
    }
    if let Some(events) = config.events.clone() {
        tracing::info!(seed, "lines for events are seeded");
        let (book, deny) = (Phrasebook::open(given, &events.phrasebook, cast)?, cast.deny.clone());
        place.node(move || Ok(ThanksNode::new(events.clone(), book.clone(), &deny))).await?;
    }
    if let Some(digest) = config.digest.clone().filter(|digest| digest.ask) {
        let gap_ms = digest.ask_every_minutes.saturating_mul(60_000);
        let (cast, host_id) = (cast.clone(), config.host.user_id.clone());
        let node = move || Ok(ChatAskerNode::new(gap_ms, &cast, host_id.clone()).by(digest.who.clone()));
        place.node(node).await?;
    }
    Ok(())
}

/// Those that say who wants what. Whoever does it has to be there already.
pub async fn listen(given: Given<'_>, place: &impl Place) -> Result<(), Error> {
    let Given { config, cast, .. } = given;
    let host_id = config.host.user_id.clone();
    let open = effects::open_to(&config.effects(), By::Viewer);
    if !open.is_empty() {
        let host_id = host_id.clone();
        place.node(move || Ok(ViewerGate::new(host_id.clone(), open.clone()))).await?;
    }
    let Some(cast) = cast.cloned() else { return Ok(()) };
    let known = cast.clone();
    place.node(move || Ok(NowNode::new(&known))).await?;
    let captions = config.mic.as_ref().is_some_and(|mic| mic.captions);
    let deny = cast.deny.clone();
    let needs_name = config.mic.as_ref().is_none_or(|mic| mic.needs_name);
    let names = Names {
        effects: effects::open_to(&config.effects(), By::Host),
        agents: config.session_agents().into_iter().collect(),
        huddle: config.huddle.is_some(),
    };
    place.node(move || Ok(HostGate::new(host_id.clone(), cast.clone(), needs_name).knowing(names.clone()))).await?;
    if captions {
        place.node(move || Ok(HostCaption::new(&deny))).await?;
    }
    Ok(())
}
