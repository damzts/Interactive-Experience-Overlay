//! What can be on the canvas. Each has a folder in `world/components/`, whose `component.toml` says all that Pulse has
//! to know of it, so that a new one needs no change here. With a `draw` in it, the folder has no other file.

use crate::{config::Draw, own};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    /// Of its folder.
    #[serde(skip)]
    pub name: String,
    /// The kinds of props that it draws. With a `draw`, that says it.
    #[serde(default)]
    pub shows: Vec<String>,
    /// Tables of `pulse.toml`. Without all of them it has nothing to show.
    #[serde(default)]
    pub needs: Vec<String>,
    /// Without one it fills the canvas, and one with a `draw` is where [`DRAWN`] says.
    pub position: Option<Position>,
    /// How the page draws it. Without this it has a file for that.
    pub draw: Option<Draw>,
}

const DRAWN: Position = Position { x: 4.0, y: 4.0, width: 26.0, height: 24.0 };

impl Component {
    /// One of the owner that is only a table in `world.toml`.
    pub(crate) fn drawn(name: &str, draw: &Draw) -> Result<Self, String> {
        Self { name: String::new(), shows: vec![], needs: vec![], position: None, draw: Some(draw.clone()) }.named(name)
    }

    fn named(mut self, name: &str) -> Result<Self, String> {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
            return Err("a component has a name of small letters and `-`".into());
        }
        if TAKEN.contains(&name) {
            return Err("the page has a part of that name already, so give it another name".into());
        }
        self.name = name.into();
        if let Some(draw) = &self.draw {
            draw.check()?;
            if !self.shows.is_empty() {
                return Err("`draw` says what it shows, so delete the other `shows`".into());
            }
            self.shows = vec![draw.shows().into()];
            self.position = self.position.or(Some(DRAWN));
        }
        self.position.iter().try_for_each(Position::check)?;
        Ok(self)
    }

    pub(crate) fn shows(&self, kind: &str) -> bool {
        self.shows.iter().any(|shown| shown == kind)
    }
}

/// In percent of the canvas, from the top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Position {
    pub(crate) fn check(&self) -> Result<(), String> {
        let edges = [("x", self.x, self.width, "width"), ("y", self.y, self.height, "height")];
        for (from, at, size, long) in edges {
            // Written so that a NaN is refused too.
            if !(at >= 0.0 && size >= 1.0 && at + size <= 100.0) {
                return Err(format!(
                    "`{from}` must be 0 or more, `{long}` at least 1, and both together at most 100, which is the \
                     whole canvas"
                ));
            }
        }
        Ok(())
    }
}

#[derive(rust_embed::RustEmbed)]
#[folder = "../../world/components/"]
#[include = "*/component.toml"]
struct Folders;

/// The page itself has parts with these names.
const TAKEN: [&str; 2] = ["effects", "theme"];

pub(crate) fn parse(name: &str, text: &str) -> Result<Component, String> {
    toml::from_str::<Component>(text).map_err(|e| e.to_string())?.named(name)
}

/// Every component there is, those of the owner last.
pub fn all() -> &'static [Component] {
    static ALL: LazyLock<Vec<Component>> = LazyLock::new(|| [shipped(), own::get().components.as_slice()].concat());
    &ALL
}

/// Those that come with Pulse, by name.
pub(crate) fn shipped() -> &'static [Component] {
    static ALL: LazyLock<Vec<Component>> = LazyLock::new(|| {
        let mut paths: Vec<_> = Folders::iter().collect();
        paths.sort();
        let read = |path: &str| {
            let name = path.split('/').next().unwrap_or_default();
            let file = Folders::get(path).ok_or("it is gone")?;
            parse(name, std::str::from_utf8(&file.data).map_err(|e| e.to_string())?)
        };
        paths.iter().map(|path| read(path).unwrap_or_else(|e| panic!("world/components/{path}: {e}"))).collect()
    });
    &ALL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_work_says_why() {
        assert!(parse("chat", "shows = ['message']").unwrap().position.is_none());
        for (name, text, says) in [
            ("Chat", "shows = []", "small letters"),
            ("chat", "show = []", "show"),
            ("chat", "shows = ['a']\ndraw = { shows = 'a', as = 'text', text = 'b' }", "delete the other `shows`"),
            ("chat", "draw = { shows = 'a', as = 'trend', value = 1, minutes = 0 }", "`minutes`"),
            ("chat", "shows = []\nposition = { x = 60, y = 0, width = 50, height = 9 }", "`x`"),
            ("chat", "shows = []\nposition = { x = 0, y = 0, width = 50, height = nan }", "`y`"),
        ] {
            let why = parse(name, text).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    #[test]
    fn one_with_a_draw_shows_what_that_says_and_has_a_place() {
        let one = parse("raid", "draw = { shows = 'raid', as = 'text', text = '{viewers}' }").unwrap();
        assert_eq!((one.shows("raid"), one.position), (true, Some(DRAWN)));
    }

    #[test]
    fn every_folder_is_read() {
        let names: Vec<_> = all().iter().map(|one| one.name.as_str()).collect();
        assert!(["chat", "job-card", "wires"].iter().all(|name| names.contains(name)), "{names:?}");
    }
}
