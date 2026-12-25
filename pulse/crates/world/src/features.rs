//! Starts the nodes of this crate that are on. It does not know where they run.

use crate::{Backstage, ChatWall, DeskNode, Herald, HintsNode, ThemeNode, VoteNode, WorldKeeper};
use pulse_link::{Error, Place};
use pulse_settings::{Given, viewers};
use pulse_wire::vote::Subject;

/// Listeners come before those who speak to them.
pub async fn start(given: Given<'_>, place: &impl Place) -> Result<(), Error> {
    let Given { config, cast, seed, .. } = given;
    let language = given.language();
    if let Some(chat) = config.chat.clone() {
        place.node(move || Ok(ChatWall::new(&chat))).await?;
    }
    let theme = config.world.theme.clone();
    place.node(move || Ok(ThemeNode::new(theme.clone()))).await?;
    let (effects, rest) = (config.effects(), config.world.viewers_rest_seconds);
    let kept = effects.clone();
    place.node(move || Ok(WorldKeeper::new(kept.clone()).viewers_rest(rest))).await?;
    place.node(move || Ok(Herald::new(effects.clone()))).await?;
    if let Some(hints) = &config.hints {
        let (every, can) = (hints.every_minutes, viewers::can(config));
        place.node(move || Ok(HintsNode::new(every, &can, language))).await?;
    }
    if let Some(mut vote) = config.vote.clone() {
        let (weathers, cast) = (config.weathers(), cast.cloned());
        vote.about.retain(|subject| *subject != Subject::Weather || !weathers.is_empty());
        tracing::info!(seed, "ties in a vote are seeded");
        place.node(move || Ok(VoteNode::new(vote.clone(), weathers.clone(), cast.clone(), seed))).await?;
    }
    if config.backstage.is_some() {
        let desk = config.desk.is_some();
        place.node(move || Ok(Backstage::new(language).beside_desk(desk))).await?;
    }
    if let Some(desk) = &config.desk {
        let cooldown_ms = desk.cooldown_seconds.saturating_mul(1_000);
        place.node(move || Ok(DeskNode::new(cooldown_ms, language))).await?;
    }
    Ok(())
}
