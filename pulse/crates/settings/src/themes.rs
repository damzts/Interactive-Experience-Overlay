//! The looks there are. Each is a stylesheet in `world/themes/`, and `plain` is none.

use crate::own;
use pulse_wire::stage::{Theme, ThemeProps};
use serde_json::{Map, Value};
use std::sync::LazyLock;

/// A vote takes one digit.
pub(crate) const MOST: usize = 9;

#[derive(rust_embed::RustEmbed)]
#[folder = "../../world/themes/"]
#[include = "*.css"]
struct Sheets;

pub(crate) fn shipped() -> Vec<Theme> {
    let mut names: Vec<_> = Sheets::iter().map(|file| file.trim_end_matches(".css").to_string()).collect();
    names.sort();
    let read = |name: String| Theme::try_from(name).unwrap_or_else(|e| panic!("world/themes: {e}"));
    std::iter::once(Theme::default()).chain(names.into_iter().map(read)).collect()
}

/// Every theme, those of the owner last.
pub fn all() -> &'static [Theme] {
    static ALL: LazyLock<Vec<Theme>> = LazyLock::new(|| [shipped(), own::get().themes.clone()].concat());
    &ALL
}

/// The theme called that, however it is typed: `Amber terminal` is `amber-terminal`.
pub fn named(text: &str) -> Option<&'static Theme> {
    let words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let name = words.collect::<Vec<_>>().join("-").to_lowercase();
    all().iter().find(|theme| theme.name() == name)
}

/// Whether these props name a theme. The name becomes an address, so the hub asks before it lets one on stage.
pub fn vet(props: &Map<String, Value>) -> Result<(), String> {
    let look: ThemeProps = serde_json::from_value(Value::Object(props.clone())).map_err(|e| e.to_string())?;
    all().contains(&look.name).then_some(()).ok_or_else(|| format!("{:?} is no theme", look.name.name()))
}

pub fn names() -> String {
    all().iter().map(Theme::name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_theme_is_found_as_it_is_typed_or_said() {
        assert_eq!(all()[0].name(), "plain");
        assert_eq!(named("Amber terminal.").unwrap().name(), "amber-terminal");
        assert!(named("neon").is_none() && named("").is_none());
    }

    #[test]
    fn a_theme_on_stage_is_a_known_name_because_it_becomes_an_address() {
        let is_let_on = |props: Value| vet(props.as_object().unwrap()).is_ok();
        for bad in [json!({"name": "../world"}), json!({"name": "neon"}), json!({"name": 1}), json!({})] {
            assert!(!is_let_on(bad.clone()), "{bad}");
        }
        assert!(is_let_on(json!({"name": "signal-ghost"})));
    }
}
