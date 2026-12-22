//! Writes every signal to a file, one JSON line each, so a bad stream can be replayed.

use pulse_link::{Grant, Node, Out};
use pulse_wire::Signal;
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

pub struct Recorder {
    file: File,
}

impl Recorder {
    /// One new file per run, so a restart never writes over the stream that went wrong.
    pub fn create(dir: &Path, started: u64) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = File::create_new(dir.join(format!("{started}.ndjson")))?;
        Ok(Self { file })
    }

    /// One more that carries on in the same file, for when this one stops.
    pub fn another(&self) -> io::Result<Self> {
        Ok(Self { file: self.file.try_clone()? })
    }
}

impl Node for Recorder {
    const WHO: &str = "recorder";
    const MAY: Grant = Grant { hear: &["**"], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        let written = serde_json::to_string(sig).map_err(io::Error::from).and_then(|l| writeln!(self.file, "{l}"));
        if let Err(e) = written {
            tracing::warn!(error = %e, "a signal was not recorded");
        }
    }
}
