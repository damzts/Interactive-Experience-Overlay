//! The looks there are. Each is a stylesheet in `world/themes/`, and `plain` is none.

use crate::own;
use pulse_wire::stage::Theme;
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

/// The theme called that, typed or spoken: `Amber terminal.` is `amber-terminal`.
pub fn named(text: &str) -> Option<&'static Theme> {
    let words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let name = words.collect::<Vec<_>>().join("-").to_lowercase();
    all().iter().find(|theme| theme.name() == name)
}

pub fn names() -> String {
    all().iter().map(Theme::name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_is_found_as_it_is_typed_or_said() {
        assert_eq!(all()[0].name(), "plain");
        assert_eq!(named("Amber terminal.").unwrap().name(), "amber-terminal");
        assert!(named("neon").is_none() && named("").is_none());
    }
}
