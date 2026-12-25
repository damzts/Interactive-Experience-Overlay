use crate::{Language, cast::Cast, config::Config};
use std::path::Path;

/// What features are started with, wherever they run.
#[derive(Clone, Copy)]
pub struct Given<'a> {
    pub config: &'a Config,
    /// Nobody can be on stream.
    pub cast: Option<&'a Cast>,
    /// The folder of the settings.
    pub home: &'a Path,
    /// Of every random choice.
    pub seed: u64,
    pub demo: bool,
}

impl Given<'_> {
    /// Of what is shown and names nobody.
    pub fn language(&self) -> Language {
        self.cast.map(|cast| cast.main().language()).unwrap_or_default()
    }
}
