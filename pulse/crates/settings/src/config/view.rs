//! A view: which components are on one canvas, and where. The owner has as many as they like, each with a browser source in OBS.

use crate::components::Component;
use indexmap::IndexMap;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{Error, MapAccess, Visitor},
};
use std::{fmt, ops::RangeInclusive};

/// The canvas of a view that says none.
const CANVAS: [u32; 2] = [1920, 1080];
const SIDE: RangeInclusive<u32> = 100..=8000;
const TEXT: RangeInclusive<f64> = 0.2..=5.0;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// In pixels. The editor shows it so. In OBS the size of the source counts.
    canvas: [u32; 2],
    /// Whether its page plays the voices. Only the first does by itself, so that nobody hears them twice.
    sound: Option<bool>,
    /// Back to front.
    components: IndexMap<String, Placed>,
}

/// Where a component is, in percent of the canvas. Without this it is in the middle, in its own size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Placed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Its letters are so many times as large as they would be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<f64>,
}

/// A view, as the page is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShownView {
    pub name: String,
    pub canvas: [u32; 2],
    pub sound: bool,
    /// Back to front.
    pub components: Vec<ShownOne>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShownOne {
    pub name: String,
    /// Without one it fills the canvas.
    pub at: Option<Position>,
    pub text: f64,
}

/// In percent of the canvas, from the top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A name stands beside `canvas` and `sound`, so it is read by hand. Then a mistake still has its line.
impl<'de> Deserialize<'de> for View {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Lines;
        impl<'de> Visitor<'de> for Lines {
            type Value = View;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a table with a line for each component")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut lines: A) -> Result<View, A::Error> {
                let mut view = View { canvas: CANVAS, sound: None, components: IndexMap::new() };
                while let Some(name) = lines.next_key::<String>()? {
                    match name.as_str() {
                        "canvas" => view.canvas = lines.next_value()?,
                        "sound" => view.sound = Some(lines.next_value()?),
                        _ if view.components.contains_key(&name) => return Err(A::Error::custom("it is there twice")),
                        _ => drop(view.components.insert(name, lines.next_value()?)),
                    }
                }
                Ok(view)
            }
        }
        from.deserialize_map(Lines)
    }
}

impl Placed {
    fn at(&self, one: &Component) -> Result<Option<Position>, String> {
        let Some(size) = one.size else {
            let set = [self.x, self.y, self.width, self.height, self.text].iter().any(Option::is_some);
            return if set { Err("fills the canvas, so it takes no settings here".into()) } else { Ok(None) };
        };
        let (width, height) = (self.width.unwrap_or(size.width), self.height.unwrap_or(size.height));
        let middle = |size: f64| (100.0 - size) / 2.0;
        let (x, y) = (self.x.unwrap_or(middle(width)), self.y.unwrap_or(middle(height)));
        for (from, at, long, size) in [("x", x, "width", width), ("y", y, "height", height)] {
            // Written so that a NaN is refused too.
            if !(1.0..=200.0).contains(&size) {
                return Err(format!("`{long}` must be 1 to 200, in percent of the canvas"));
            }
            if !(at < 100.0 && at + size > 0.0) {
                return Err(format!("`{from}` puts it outside of the canvas"));
            }
        }
        if !TEXT.contains(&self.text.unwrap_or(1.0)) {
            return Err(format!("`text` must be {} to {}", TEXT.start(), TEXT.end()));
        }
        Ok(Some(Position { x, y, width, height }))
    }
}

/// Part of an address, and of a table in a file.
pub(super) fn is_name(name: &str) -> bool {
    let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    (1..=30).contains(&name.len()) && name.chars().all(fits)
}

impl View {
    pub(super) fn has(&self, name: &str) -> bool {
        self.components.contains_key(name)
    }

    pub(super) fn check(&self, name: &str, all: &[Component]) -> Result<(), String> {
        if !is_name(name) {
            return Err("a view has a name of small letters, digits and `-`".into());
        }
        if !self.canvas.iter().all(|side| SIDE.contains(side)) {
            return Err(format!("`canvas` must be two numbers of {} to {}", SIDE.start(), SIDE.end()));
        }
        for (name, placed) in &self.components {
            let Some(one) = all.iter().find(|one| one.name == *name) else {
                let names: Vec<&str> = all.iter().map(|one| one.name.as_str()).collect();
                return Err(format!("`{name}` is no component. There are: {}", names.join(", ")));
            };
            placed.at(one).map_err(|why| format!("`{name}`: {why}"))?;
        }
        Ok(())
    }

    /// What [`View::check`] refuses is not there.
    pub(super) fn shown(&self, name: &str, is_first: bool, all: &[Component]) -> ShownView {
        let one = |(name, placed): (&String, &Placed)| {
            let at = placed.at(all.iter().find(|one| one.name == *name)?).ok()?;
            Some(ShownOne { name: name.clone(), at, text: placed.text.unwrap_or(1.0) })
        };
        ShownView {
            name: name.into(),
            canvas: self.canvas,
            sound: self.sound.unwrap_or(is_first),
            components: self.components.iter().filter_map(one).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{components, config::World};

    #[test]
    fn a_view_keeps_the_order_of_its_lines_and_what_is_left_out_is_in_the_middle() {
        let world = "[views.wide]\ndeck-job = {}\nchat = { x = 4, y = 8, text = 2 }\ndeck-now = {}\n\
                     [views.a-phone]\ncanvas = [1080, 1920]\nchat = { x = -5, width = 120 }";
        let views = World::parse(world).unwrap().views();
        let names: Vec<_> = views[0].components.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["deck-job", "chat", "deck-now"], "later lines are in front");
        assert_eq!(views[0].components[1].text, 2.0);
        let now = views[0].components[2].at.unwrap();
        assert_eq!(now.x * 2.0 + now.width, 100.0);
        assert_eq!((views[1].name.as_str(), views[1].canvas), ("a-phone", [1080, 1920]));
        assert_eq!((views[0].sound, views[1].sound), (true, false), "nobody hears a voice twice");
        assert!(World::parse("[views.a]\n[views.b]\nsound = true").unwrap().views()[1].sound);
    }

    #[test]
    fn one_without_a_size_fills_the_canvas_and_takes_no_place() {
        let one = Component { size: None, ..components::all()[0].clone() };
        let at = |text: &str| toml::from_str::<Placed>(text).unwrap().at(&one).map(|at| at.is_none());
        assert_eq!(at(""), Ok(true));
        assert!(at("x = 3").unwrap_err().contains("fills the canvas"));
    }

    #[test]
    fn a_view_that_cannot_work_says_why() {
        for (text, says) in [
            ("[views.wide]\nchar = {}", "[views.wide] `char` is no component. There are: caption, chat, deck-cast"),
            ("[views.wide]\nchat = { x = 100 }", "`x` puts it outside"),
            ("[views.wide]\nchat = { y = -90, height = 20 }", "`y` puts it outside"),
            ("[views.wide]\nchat = { height = 0.5 }", "`height` must be 1 to 200"),
            ("[views.wide]\nchat = { width = nan }", "`width` must be"),
            ("[views.wide]\nchat = { text = 9 }", "`text` must be 0.2 to 5"),
            ("[views.wide]\nchat = { left = 80 }", "line 2: unknown field `left`"),
            ("[views.wide]\ncanvas = [1920]", "line 2"),
            ("[views.wide]\ncanvas = [1920, 9]", "`canvas` must be two numbers of 100 to 8000"),
            ("[views.Wide]", "small letters"),
        ] {
            let why = World::parse(text).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }
}
