//! Writes what the editor says into the text of `world.toml`. The comments of the owner stay, and so does all that it says
//! nothing about, such as the effects.

use super::{
    view::{Placed, is_name},
    world::World,
};
use pulse_wire::stage::Theme;
use serde::Deserialize;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Key, Table, TableLike, Value};

/// All views as they should be. One that is not here goes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    theme: Theme,
    views: Vec<EditedView>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditedView {
    name: String,
    canvas: [u32; 2],
    sound: bool,
    /// Back to front.
    components: Vec<EditedOne>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditedOne {
    name: String,
    /// Nothing for one that fills the canvas.
    #[serde(default)]
    at: Placed,
}

/// So many places after the point are finer than a pixel.
fn number(n: f64) -> Value {
    let n = (n * 100.0).round() / 100.0;
    if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) }
}

fn line(at: &Placed) -> InlineTable {
    let all = [("x", at.x), ("y", at.y), ("width", at.width), ("height", at.height), ("text", at.text)];
    all.into_iter().filter_map(|(name, n)| Some((name, number(n?)))).collect()
}

/// Whether the owner's line says that already, however it is written.
fn is_same(old: &Item, new: &InlineTable) -> bool {
    let Some(old) = old.as_table_like() else { return false };
    let read = |item: &Item| item.as_float().or(item.as_integer().map(|n| n as f64));
    old.len() == new.len() && old.iter().all(|(key, item)| read(item) == TableLike::get(new, key).and_then(read))
}

/// `to` in the place of `old`, with the comment behind it.
fn instead(old: Option<&Item>, mut to: Value) -> Item {
    if let Some(decor) = old.and_then(Item::as_value).map(Value::decor) {
        *to.decor_mut() = decor.clone();
    }
    Item::Value(to)
}

fn write(table: &mut Table, view: &EditedView, is_first: bool) {
    let mut old: Vec<(Key, Item)> = vec![];
    let names: Vec<String> = table.iter().map(|(name, _)| name.to_string()).collect();
    names.iter().for_each(|name| old.extend(table.remove_entry(name)));
    let mut put =
        |name: &str, to: Value, is_same: &dyn Fn(&Item) -> bool| match old.iter().find(|(k, _)| k.get() == name) {
            Some((key, item)) if is_same(item) && item.is_value() => drop(table.insert_formatted(key, item.clone())),
            Some((key, item)) => drop(table.insert_formatted(key, instead(Some(item), to))),
            None => drop(table.insert(name, Item::Value(to))),
        };
    put("canvas", view.canvas.iter().map(|side| i64::from(*side)).collect::<Array>().into(), &|_| false);
    if view.sound != is_first {
        put("sound", view.sound.into(), &|_| false);
    }
    for one in &view.components {
        let new = line(&one.at);
        put(&one.name, new.clone().into(), &|old| is_same(old, &new));
    }
}

impl Edit {
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The new text, which [`World::parse`] takes. `text` has to be one that it takes too.
    pub fn apply(&self, text: &str) -> Result<String, String> {
        let before = World::parse(text)?;
        let mut file: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        if before.theme != self.theme {
            let old = file.get("theme").cloned();
            file.insert("theme", instead(old.as_ref(), self.theme.name().into()));
        }
        if let Some(wrong) = self.views.iter().find(|view| !is_name(&view.name)) {
            return Err(format!("{:?} is no name of a view. It has small letters, digits and `-`", wrong.name));
        }
        let views = file.entry("views").or_insert_with(|| {
            let mut views = Table::new();
            views.set_implicit(true);
            Item::Table(views)
        });
        let views = views.as_table_mut().ok_or("write each view as a table of its own, such as [views.wide]")?;
        views.retain(|name, _| self.views.iter().any(|view| view.name == name));
        for (nth, view) in self.views.iter().enumerate() {
            let table = views.entry(&view.name).or_insert_with(toml_edit::table);
            let table = table.as_table_mut().ok_or("write each view as a table of its own, such as [views.wide]")?;
            write(table, view, nth == 0);
        }
        let text = file.to_string();
        World::parse(&text)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FILE: &str = "# Mine.\ntheme = \"plain\"  # for now\n\n# The big one.\n[views.wide]\ncanvas = [1920, 1080]\n\
                        # what they say\nchat = { x = 4.0, y=8 } # keep\ndeck-job = {}\n\n[views.phone]\nchat = {}\n\n\
                        [effects.rain]\non = false # no\n";

    fn edited(views: serde_json::Value) -> Result<String, String> {
        serde_json::from_value::<Edit>(json!({"theme": "plain", "views": views})).unwrap().apply(FILE)
    }

    fn view(name: &str, components: serde_json::Value) -> serde_json::Value {
        json!({"name": name, "canvas": [1920, 1080], "sound": name == "wide", "components": components})
    }

    #[test]
    fn what_did_not_change_is_left_as_it_was() {
        let chat = json!({"name": "chat", "at": {"x": 4, "y": 8}});
        let same = json!([view("wide", json!([chat, {"name": "deck-job"}])), view("phone", json!([{"name": "chat"}]))]);
        assert_eq!(edited(same).unwrap(), FILE.replace("[views.phone]\n", "[views.phone]\ncanvas = [1920, 1080]\n"));
    }

    #[test]
    fn a_change_keeps_the_comments_and_the_order_is_that_of_the_editor() {
        let chat = json!({"name": "chat", "at": {"x": 4.006, "y": 10, "width": 50.0, "height": 30.5}});
        let text = edited(json!([
            view("wide", json!([{"name": "deck-job"}, chat, {"name": "deck-now", "at": {"x": 1}}])),
            view("square", json!([]))
        ]))
        .unwrap();
        let wide = "# The big one.\n[views.wide]\ncanvas = [1920, 1080]\ndeck-job = {}\n# what they say\n\
                    chat = { x = 4.01, y = 10, width = 50, height = 30.5 } # keep\ndeck-now = { x = 1 }\n";
        assert!(text.contains(wide), "{text}");
        assert!(text.starts_with("# Mine.\ntheme = \"plain\"  # for now\n") && text.contains("on = false # no"));
        assert!(text.contains("[views.square]") && !text.contains("phone"), "{text}");
        let names: Vec<_> = World::parse(&text).unwrap().views().into_iter().map(|view| view.name).collect();
        assert_eq!(names, ["wide", "square"]);
    }

    #[test]
    fn the_shipped_file_can_be_edited_and_a_file_with_nothing_too() {
        for text in [super::super::world::SHIPPED, "", "[effects.rain]\non = false\n"] {
            let edit = json!({"theme": "signal-ghost", "views": [view("wide", json!([{"name": "chat"}]))]});
            let new = serde_json::from_value::<Edit>(edit).unwrap().apply(text).unwrap();
            let world = World::parse(&new).unwrap();
            assert_eq!((world.theme.name(), world.names()), ("signal-ghost", vec!["chat".to_string()]), "{new}");
        }
    }

    #[test]
    fn what_cannot_work_changes_nothing() {
        for (views, says) in [
            (json!([view("wide", json!([{"name": "nope"}]))]), "no component"),
            (json!([view("wide", json!([{"name": "chat", "at": {"x": 200}}]))]), "outside"),
            (json!([view("a.b", json!([]))]), "no name of a view"),
        ] {
            let why = edited(views).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        let edit: Edit = serde_json::from_value(json!({"theme": "plain", "views": []})).unwrap();
        assert!(edit.apply("theme = 3").is_err(), "a file with a mistake is the owner's to correct");
        assert!(serde_json::from_value::<Edit>(json!({"theme": "../x", "views": []})).is_err());
    }
}
