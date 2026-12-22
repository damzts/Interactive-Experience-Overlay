//! The log of this run and of the one before, in files, so that they can be read once the window is
//! closed. Lines with somebody's words in them are left out.

use pulse_link::PRIVATE;
use std::{fs::File, io, path::Path, sync::Mutex};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{Layer, filter::filter_fn, fmt, layer::SubscriberExt, util::SubscriberInitExt};

fn create(folder: &Path) -> io::Result<File> {
    std::fs::create_dir_all(folder)?;
    let file = folder.join("pulse.log");
    match std::fs::rename(&file, folder.join("pulse.old.log")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    File::create(file)
}

/// Shows the log in the window, and keeps it in `folder` if one is given.
pub fn start(folder: Option<&Path>) {
    let file = folder.map(create).transpose();
    let (file, failed) = file.map_or_else(|e| (None, Some(e)), |file| (file, None));
    let kept = file.map(|file| {
        let writer = fmt::layer().with_ansi(false).with_writer(Mutex::new(file));
        writer.with_filter(filter_fn(|line| line.target() != PRIVATE))
    });
    // The file comes first, because the second uses the names of spans as the first wrote them, and
    // the window writes them with colour codes.
    tracing_subscriber::registry().with(LevelFilter::INFO).with(kept).with(fmt::layer()).init();
    if let Some(e) = failed {
        tracing::warn!(%e, "the log of this run is only in this window");
    }
}
