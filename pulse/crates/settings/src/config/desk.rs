use super::Table;
use serde::Deserialize;

/// A window for the viewer's question she works on.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Desk {
    /// The least time from the end of one window to the next. A question within it is only answered.
    pub cooldown_seconds: u64,
}

impl Table for Desk {}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    const ENE: &str = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";

    #[test]
    fn a_desk_needs_somebody_who_answers_and_rests_only_if_told() {
        let claude = format!("{ENE}[claude]\napi_key = 'k'\n");
        let rest = |more: &str| {
            Config::parse(&format!("{claude}[responder]\n[desk]\n{more}")).unwrap().desk.unwrap().cooldown_seconds
        };
        assert_eq!((rest(""), rest("cooldown_seconds = 90")), (0, 90));
        assert!(Config::parse(&format!("{claude}[desk]")).unwrap_err().contains("[responder]"));
        assert!(Config::parse(&format!("{claude}[responder]\n[desk]\nwindows = 3")).is_err());
    }
}
