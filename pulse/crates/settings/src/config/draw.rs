use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// What a setting is, or a text with `{name}` where a value of the fact goes.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged, expecting = "a number or a text")]
pub enum Fill {
    Number(f64),
    Text(String),
}

/// How a component of the owner draws the facts of one kind, without a file of its own. It is named after the shape of what
/// it draws and never after what that means, so that it fits anything. `world/drawn.js` does it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "as", rename_all = "snake_case", deny_unknown_fields)]
pub enum Draw {
    /// One value, with a bar if there is a most.
    Number {
        shows: String,
        title: Option<Fill>,
        value: Fill,
        unit: Option<Fill>,
        least: Option<Fill>,
        most: Option<Fill>,
        /// It takes the colour of a failure there. Without these no value is good or bad.
        warn_above: Option<Fill>,
        warn_below: Option<Fill>,
    },
    /// One value on a round dial, to read from far away.
    Dial {
        shows: String,
        title: Option<Fill>,
        value: Fill,
        unit: Option<Fill>,
        least: Option<Fill>,
        /// Without it a dial has no end.
        most: Fill,
        warn_above: Option<Fill>,
        warn_below: Option<Fill>,
    },
    Text {
        shows: String,
        title: Option<Fill>,
        text: Fill,
        note: Option<Fill>,
    },
    /// A picture of the owner, from the folder `media`.
    Image {
        shows: String,
        /// Its path in there. With `{name}` the fact picks one of several.
        file: Option<String>,
        /// In place of `file`, a number picks one of the `steps`.
        value: Option<Fill>,
        #[serde(default)]
        steps: Vec<Step>,
    },
    /// A picture of the owner as many times as a value says.
    Count {
        shows: String,
        file: String,
        value: Fill,
        /// What is missing to it is dim. Without it, nothing is.
        most: Option<Fill>,
    },
    /// A line for each of several things, in their order.
    List {
        shows: String,
        title: Option<Fill>,
        /// Where they are in the fact.
        rows: Fill,
        /// Of each of them.
        text: Fill,
        value: Option<Fill>,
        #[serde(default = "five")]
        at_most: u32,
    },
    /// Several things compared, with a bar for each, in their order.
    Bars {
        shows: String,
        title: Option<Fill>,
        rows: Fill,
        text: Fill,
        value: Fill,
        /// Where a bar is full. Without it, that is the longest one.
        most: Option<Fill>,
        #[serde(default = "five")]
        at_most: u32,
    },
    /// A light for each of several things.
    Lights {
        shows: String,
        title: Option<Fill>,
        rows: Fill,
        text: Fill,
        lit: Fill,
        #[serde(default = "five")]
        at_most: u32,
    },
    /// How a value went. The page remembers it for as long as it is open.
    Trend {
        shows: String,
        title: Option<Fill>,
        value: Fill,
        unit: Option<Fill>,
        least: Option<Fill>,
        most: Option<Fill>,
        #[serde(default = "five")]
        minutes: u32,
    },
    /// To a time or since one, in milliseconds of 1970 or as a date.
    Timer {
        shows: String,
        title: Option<Fill>,
        until: Option<Fill>,
        since: Option<Fill>,
    },
}

/// Which picture there is from a value on, until the next step.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    from: f64,
    file: String,
}

fn five() -> u32 {
    5
}

impl Draw {
    const ROWS: RangeInclusive<u32> = 1..=20;
    const MINUTES: RangeInclusive<u32> = 1..=240;
    const STEPS: usize = 20;
    /// `world/kinds/count.js` draws no more either, whatever a fact says.
    const PICTURES: RangeInclusive<f64> = 1.0..=20.0;

    /// The kind of facts that it draws.
    pub fn shows(&self) -> &str {
        match self {
            Self::Number { shows, .. }
            | Self::Dial { shows, .. }
            | Self::Text { shows, .. }
            | Self::Image { shows, .. }
            | Self::Count { shows, .. }
            | Self::List { shows, .. }
            | Self::Bars { shows, .. }
            | Self::Lights { shows, .. }
            | Self::Trend { shows, .. }
            | Self::Timer { shows, .. } => shows,
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        let within = |name: &str, value: &u32, range: RangeInclusive<u32>| match range.contains(value) {
            true => Ok(()),
            false => Err(format!("`{name}` must be {} to {}", range.start(), range.end())),
        };
        match self {
            Self::List { at_most, .. } | Self::Bars { at_most, .. } | Self::Lights { at_most, .. } => {
                within("at_most", at_most, Self::ROWS)
            }
            Self::Trend { minutes, .. } => within("minutes", minutes, Self::MINUTES),
            Self::Image { file, value, steps, .. } => match (file, value, steps.len()) {
                (Some(_), None, 0) => Ok(()),
                (None, Some(_), 1..=Self::STEPS) if steps.is_sorted_by(|one, next| one.from < next.from) => Ok(()),
                (None, Some(_), 1..=Self::STEPS) => Err("each of the `steps` must begin above the one before".into()),
                (None, Some(_), _) => Err(format!("`steps` must be 1 to {}", Self::STEPS)),
                _ => Err("an image needs `file`, or `value` and `steps`, and not both".into()),
            },
            Self::Count { most: Some(Fill::Number(most)), .. } if !Self::PICTURES.contains(most) => {
                Err(format!("`most` must be {} to {}", Self::PICTURES.start(), Self::PICTURES.end()))
            }
            Self::Timer { until, since, .. } if until.is_some() == since.is_some() => {
                Err("a timer needs `until` or `since`, and not both".into())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    fn room(draw: &str) -> Result<Config, String> {
        Config::read(
            "[chat]",
            Some(&format!("[views.wide]\nroom = {{ x = 40 }}\n[components.room.draw]\nshows = 'room'\n{draw}")),
        )
    }

    #[test]
    fn a_table_is_a_component_without_files() {
        let config = room("as = 'number'\nvalue = '{celsius}'\nmost = 40").unwrap();
        let world = &config.world;
        let shown = serde_json::to_value(&world.views()[0].components[0]).unwrap();
        assert_eq!((&shown["name"], &shown["at"]["x"]), (&"room".into(), &40.0.into()));
        let shown = serde_json::to_value(config.listed(world).last().unwrap()).unwrap();
        assert_eq!((&shown["draw"]["as"], &shown["draw"]["value"]), (&"number".into(), &"{celsius}".into()));
        assert_eq!(shown["draw"]["most"], 40.0);
        assert!(world.shows("room") && !world.shows("vote"));
    }

    #[test]
    fn the_page_is_told_each_shape_by_its_name() {
        for (draw, named, value) in [
            ("as = 'dial'\nvalue = '{a}'\nmost = '{b}'", "most", "{b}"),
            ("as = 'bars'\nrows = '{a}'\ntext = '{b}'\nvalue = '{c}'", "value", "{c}"),
            ("as = 'lights'\nrows = '{a}'\ntext = '{b}'\nlit = '{c}'", "lit", "{c}"),
            ("as = 'image'\nfile = '{a}.png'", "file", "{a}.png"),
            ("as = 'image'\nvalue = '{a}'\nsteps = [{ from = 0, file = 'b.png' }]", "value", "{a}"),
            ("as = 'count'\nfile = 'a.png'\nvalue = '{b}'\nmost = '{c}'", "most", "{c}"),
        ] {
            let config = room(draw).unwrap();
            let world = &config.world;
            let told = serde_json::to_value(&config.listed(world).last().unwrap().draw).unwrap();
            assert!(draw.contains(told["as"].as_str().unwrap()), "{told}");
            assert_eq!(told[named], value);
            assert!(world.shows("room"));
        }
    }

    #[test]
    fn a_table_that_cannot_work_says_why() {
        for (draw, says) in [
            ("as = 'pie'\nvalue = 1", "`number`"),
            ("as = 'number'", "missing field `value`"),
            ("as = 'number'\nvalue = 1\nminutes = 3", "unknown field `minutes`"),
            ("as = 'number'\nvalue = [1]", "a number or a text"),
            ("as = 'list'\nrows = '{a}'\ntext = '{b}'\nat_most = 0", "[components.room] `at_most` must be 1 to 20"),
            ("as = 'dial'\nvalue = 1", "missing field `most`"),
            ("as = 'bars'\nrows = '{a}'\ntext = '{b}'", "missing field `value`"),
            ("as = 'bars'\nrows = '{a}'\ntext = '{b}'\nvalue = 1\nat_most = 21", "`at_most` must be 1 to 20"),
            ("as = 'lights'\nrows = '{a}'\ntext = '{b}'", "missing field `lit`"),
            ("as = 'lights'\nrows = '{a}'\ntext = '{b}'\nlit = 1\nat_most = 0", "`at_most` must be 1 to 20"),
            ("as = 'trend'\nvalue = '{a}'\nminutes = 999", "`minutes` must be 1 to 240"),
            ("as = 'image'", "an image needs `file`, or `value` and `steps`"),
            ("as = 'image'\nfile = 'a.png'\nvalue = 1", "and not both"),
            ("as = 'image'\nvalue = 1", "`steps` must be 1 to 20"),
            (
                "as = 'image'\nvalue = 1\nsteps = [{ from = 5, file = 'a' }, { from = 5, file = 'b' }]",
                "`steps` must begin above the one before",
            ),
            ("as = 'count'\nvalue = 1", "missing field `file`"),
            ("as = 'count'\nvalue = 1\nfile = 'a.png'\nmost = 21", "`most` must be 1 to 20"),
            ("as = 'timer'", "`until` or `since`"),
        ] {
            let why = room(draw).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        let world = |text: &str| Config::read("[chat]", Some(text)).unwrap_err();
        let draw = "draw = { shows = 'a', as = 'text', text = 'b' }";
        assert!(world(&format!("[components.chat]\n{draw}")).contains("has a look already"));
        assert!(world(&format!("[components.effects]\n{draw}")).contains("another name"));
        assert!(world(&format!("[components.Room]\n{draw}")).contains("small letters"));
        assert!(world("[components.room]").contains("a line in a view"));
    }
}
