//! Who is on stream, and which of them somebody called.

use crate::config::Persona;

#[derive(Debug, Clone)]
pub struct Member {
    /// `persona::LEAD`, or the name of the table under `[cast]`.
    pub id: String,
    /// Other spellings that a recognizer writes for the name.
    pub names: Vec<String>,
    pub who: Persona,
}

impl Member {
    /// Every way to call this one, the real name first.
    pub fn called(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.who.name).chain(&self.names).map(String::as_str)
    }
}

/// The lead and the guests. There is always a lead.
#[derive(Debug, Clone)]
pub struct Cast {
    lead: Member,
    guests: Vec<Member>,
}

/// The words of a text, small and without punctuation.
pub(crate) fn words(text: &str) -> Vec<String> {
    let split = text.split(|c: char| !c.is_alphanumeric());
    split.filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

impl Cast {
    pub fn new(lead: Member, guests: Vec<Member>) -> Self {
        Self { lead, guests }
    }

    pub fn members(&self) -> impl Iterator<Item = &Member> {
        std::iter::once(&self.lead).chain(&self.guests)
    }

    pub fn guests(&self) -> &[Member] {
        &self.guests
    }

    /// The one with this id. The lead stands in for nobody, and for an id that is not known.
    pub fn get(&self, id: Option<&str>) -> &Member {
        self.guests.iter().find(|guest| Some(guest.id.as_str()) == id).unwrap_or(&self.lead)
    }

    /// Whoever a chat message names first, as whole words. Of two names that start at the same
    /// word the longer one counts, so "Ana María" is not "Ana".
    pub fn named_in(&self, text: &str) -> Option<&Member> {
        let said = words(text);
        let found = self.members().filter_map(|member| {
            let name = words(&member.who.name);
            let at = said.windows(name.len().max(1)).position(|part| part == name)?;
            Some((at, std::cmp::Reverse(name.len()), member))
        });
        found.min_by_key(|(at, length, _)| (*at, *length)).map(|(.., member)| member)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast(names: &[&str]) -> Cast {
        let member = |name: &&str| Member {
            id: name.to_lowercase(),
            names: vec!["spelling".into()],
            who: Persona { name: name.to_string(), ..Default::default() },
        };
        Cast::new(member(&names[0]), names[1..].iter().map(member).collect())
    }

    #[test]
    fn she_is_spoken_to_only_by_name() {
        let ene = cast(&["ene"]);
        for text in ["ene how are you", "@Ene hi", "what about you, ENE?"] {
            assert!(ene.named_in(text).is_some(), "{text}");
        }
        for text in ["generic question", "energy drink", "scene", "", "spelling"] {
            assert!(ene.named_in(text).is_none(), "{text}");
        }
        let ana = cast(&["Ana María"]);
        assert!(ana.named_in("hola ana-MARÍA!").is_some() && ana.named_in("hola ana").is_none());
    }

    #[test]
    fn the_first_name_in_a_message_is_who_answers() {
        let cast = cast(&["Ana", "Ana María", "Kaz"]);
        let called = |text| cast.named_in(text).map(|m| m.id.as_str());
        assert_eq!(called("Kaz, do you like Ana?"), Some("kaz"));
        assert_eq!(called("ana do you like kaz"), Some("ana"));
        assert_eq!(called("hola ana maría"), Some("ana maría"));
        assert_eq!(called("hello both"), None);
        assert_eq!((cast.get(Some("kaz")).id.as_str(), cast.get(Some("gone")).id.as_str()), ("kaz", "ana"));
    }
}
