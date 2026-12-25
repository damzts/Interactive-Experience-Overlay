//! The features that can run in any place. Each has one function here, which starts what its table asks for.

use crate::{HintsNode, VoteNode};
use pulse_link::{Error, Place};
use pulse_settings::{
    config::{Config, Hints, Vote},
    viewers,
};
use pulse_wire::vote::Subject;

/// Starts those that are on. Listeners come before those who speak to them.
pub async fn start(config: &Config, seed: u64, place: &impl Place) -> Result<(), Error> {
    if let Some(table) = &config.hints {
        hints(table, config, place).await?;
    }
    if let Some(table) = &config.vote {
        vote(table, config, seed, place).await?;
    }
    Ok(())
}

async fn hints(table: &Hints, config: &Config, place: &impl Place) -> Result<(), Error> {
    let (every, can) = (table.every_minutes, viewers::can(config));
    let language = config.cast()?.map(|cast| cast.main().language()).unwrap_or_default();
    place.node(move || Ok(HintsNode::new(every, &can, language))).await
}

async fn vote(table: &Vote, config: &Config, seed: u64, place: &impl Place) -> Result<(), Error> {
    let (mut table, weathers, cast) = (table.clone(), config.weathers(), config.cast()?);
    table.about.retain(|subject| *subject != Subject::Weather || !weathers.is_empty());
    tracing::info!(seed, "ties in a vote are seeded");
    place.node(move || Ok(VoteNode::new(table.clone(), weathers.clone(), cast.clone(), seed))).await
}
