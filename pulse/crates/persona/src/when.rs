//! The day or days that somebody means, in English or Spanish: "last Tuesday", "la semana pasada",
//! "November 17", "hace tres días". Only the past, because it is for looking things up.

use crate::host_gate::fold;
use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct When {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Which words say so.
    at: usize,
    words: usize,
}

const DAYS: [(&str, &str, Weekday); 7] = [
    ("monday", "lunes", Weekday::Mon),
    ("tuesday", "martes", Weekday::Tue),
    ("wednesday", "miercoles", Weekday::Wed),
    ("thursday", "jueves", Weekday::Thu),
    ("friday", "viernes", Weekday::Fri),
    ("saturday", "sabado", Weekday::Sat),
    ("sunday", "domingo", Weekday::Sun),
];

const MONTHS: [(&str, &str); 12] = [
    ("january", "enero"),
    ("february", "febrero"),
    ("march", "marzo"),
    ("april", "abril"),
    ("may", "mayo"),
    ("june", "junio"),
    ("july", "julio"),
    ("august", "agosto"),
    ("september", "septiembre"),
    ("october", "octubre"),
    ("november", "noviembre"),
    ("december", "diciembre"),
];

fn number(word: &str) -> Option<i64> {
    let names: [&[&str]; 10] = [
        &["a", "an", "one", "un", "una"],
        &["two", "dos", "couple"],
        &["three", "tres"],
        &["four", "cuatro"],
        &["five", "cinco"],
        &["six", "seis"],
        &["seven", "siete"],
        &["eight", "ocho"],
        &["nine", "nueve"],
        &["ten", "diez"],
    ];
    let named = || names.iter().position(|names| names.contains(&word)).map(|at| at as i64 + 1);
    word.parse().ok().filter(|n| (1..1_000).contains(n)).or_else(named)
}

/// 8, "8th" and "8vo" as a day of a month.
fn day_number(word: &str) -> Option<u32> {
    let digits = word.trim_end_matches(|c: char| c.is_alphabetic());
    digits.parse().ok().filter(|n| word.len() - digits.len() <= 2 && (1..=31).contains(n))
}

/// The month, and whether it is written out. A short one may be another word, like "mar".
fn month(word: &str) -> Option<(u32, bool)> {
    let whole = MONTHS.iter().position(|(en, es)| word == *en || word == *es).map(|at| (at as u32 + 1, true));
    let short = || MONTHS.iter().position(|(en, es)| word.len() == 3 && (en.starts_with(word) || es.starts_with(word)));
    whole.or_else(|| short().map(|at| (at as u32 + 1, false)))
}

/// The latest such day that is not to come.
fn latest(month: u32, day: u32, year: Option<i32>, today: NaiveDate) -> Option<NaiveDate> {
    let on = |year| NaiveDate::from_ymd_opt(year, month, day);
    match year {
        Some(year) => on(year),
        None => on(today.year()).filter(|day| *day <= today).or_else(|| on(today.year() - 1)),
    }
}

fn whole_month(day: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let first = day.with_day(1)?;
    Some((first, first.checked_add_months(Months::new(1))? - Duration::days(1)))
}

/// What begins at the first of the words, and how many of them it is.
fn starts(words: &[&str], before: Option<&str>, today: NaiveDate) -> Option<(NaiveDate, NaiveDate, usize)> {
    let ago = |days: i64| today - Duration::days(days);
    let one = |day: NaiveDate, words: usize| Some((day, day, words));
    let is = |phrase: &str| {
        let phrase: Vec<&str> = phrase.split(' ').collect();
        words.starts_with(&phrase).then_some(phrase.len())
    };
    let any = |phrases: &[&str]| phrases.iter().find_map(|phrase| is(phrase));
    let monday = ago(today.weekday().num_days_from_monday().into());

    if let Some(n) = any(&["day before yesterday", "anteayer", "antier", "antes de ayer"]) {
        return one(ago(2), n);
    }
    if let Some(n) = any(&["yesterday", "last night", "ayer", "anoche"]) {
        return one(ago(1), n);
    }
    if let Some(n) = any(&["today", "tonight", "hoy", "esta noche"]) {
        return one(today, n);
    }
    if let Some(n) = any(&["last week", "semana pasada"]) {
        return Some((monday - Duration::days(7), monday - Duration::days(1), n));
    }
    if let Some(n) = any(&["this week", "esta semana"]) {
        return Some((monday, today, n));
    }
    if let Some(n) = any(&["last month", "mes pasado"]) {
        let (from, to) = whole_month(today.with_day(1)? - Duration::days(1))?;
        return Some((from, to, n));
    }
    if let Some(n) = any(&["this month", "este mes"]) {
        return Some((today.with_day(1)?, today, n));
    }
    // "three days ago", "hace tres dias"
    let (count, spanish) = if words[0] == "hace" { (words.get(1), 1) } else { (words.first(), 0) };
    let ends = spanish == 1 || words.get(2) == Some(&"ago");
    if let (Some(n), Some(unit), true) = (count.and_then(|word| number(word)), words.get(1 + spanish), ends) {
        match *unit {
            "day" | "days" | "dia" | "dias" => return one(ago(n), 3),
            // Nobody counts the days exactly when they say this.
            "week" | "weeks" | "semana" | "semanas" => return Some((ago(n * 7 + 3), ago(n * 7 - 3), 3)),
            "month" | "months" | "mes" | "meses" => {
                let (from, to) = whole_month(today.checked_sub_months(Months::new(n as u32))?)?;
                return Some((from, to, 3));
            }
            _ => {}
        }
    }
    // "2026-12-08", whose signs are gone by now
    if words[0].len() == 8
        && let Ok(day) = NaiveDate::parse_from_str(words[0], "%Y%m%d")
    {
        return one(day, 1);
    }
    let to_come =
        |word: Option<&&str>| word.is_some_and(|w| ["next", "proximo", "proxima", "que", "viene"].contains(w));
    if let Some((.., weekday)) =
        DAYS.iter().find(|(en, es, _)| words[0] == *en || words[0] == *es || words[0].strip_suffix('s') == Some(en))
    {
        if to_come(before.as_ref()) || to_come(words.get(1)) {
            return None;
        }
        let back = (today.weekday().num_days_from_monday() + 7 - weekday.num_days_from_monday()) % 7;
        return one(ago(if back == 0 { 7 } else { back.into() }), 1);
    }
    let year = |word: Option<&&str>| word?.parse::<i32>().ok().filter(|year| (2_000..2_200).contains(year));
    // "8 de diciembre de 2026", "8 december"
    if let Some(day) = day_number(words[0]) {
        let of = usize::from(matches!(words.get(1), Some(&("de" | "of"))));
        if let Some((month, _)) = words.get(1 + of).and_then(|word| month(word)) {
            let gap = usize::from(matches!(words.get(2 + of), Some(&("de" | "del"))));
            let year = year(words.get(2 + of + gap));
            let used = 2 + of + year.map_or(0, |_| gap + 1);
            return one(latest(month, day, year, today)?, used);
        }
    }
    let (month, written) = month(words[0])?;
    if let Some(day) = words.get(1).and_then(|word| day_number(word)) {
        let year = year(words.get(2));
        return one(latest(month, day, year, today)?, 2 + usize::from(year.is_some()));
    }
    // Alone, "may" and "march" are other words, unless they come after "in".
    let clear = written && (!["may", "march"].contains(&words[0]) || before == Some("in"));
    if !clear || to_come(before.as_ref()) {
        return None;
    }
    let year = year(words.get(1));
    let (from, to) = whole_month(latest(month, 1, year, today)?)?;
    Some((from, to, 1 + usize::from(year.is_some())))
}

/// The first day or days that the words speak of. The words are folded, one by one.
pub fn when(words: &[String], today: NaiveDate) -> Option<When> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    (0..words.len()).find_map(|at| {
        let before = at.checked_sub(1).map(|before| words[before]);
        let (from, to, count) = starts(&words[at..], before, today)?;
        (from <= today).then_some(When { from, to, at, words: count })
    })
}

impl When {
    /// The words without those that say when.
    pub fn rest<'a>(&self, words: &'a [String]) -> Vec<&'a str> {
        let said = self.at..self.at + self.words;
        words.iter().enumerate().filter(|(at, _)| !said.contains(at)).map(|(_, word)| word.as_str()).collect()
    }
}

/// Words around a day that change nothing: "all of last Tuesday", "lo del martes pasado".
const AROUND: [&str; 28] = [
    "about",
    "all",
    "of",
    "on",
    "the",
    "day",
    "date",
    "stream",
    "from",
    "last",
    "everything",
    "what",
    "happened",
    "was",
    "lo",
    "que",
    "paso",
    "de",
    "del",
    "el",
    "la",
    "todo",
    "dia",
    "fecha",
    "pasado",
    "pasada",
    "sobre",
    "a",
];

/// The one day that the text is about, if it names one and says nothing else.
pub fn one_day(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let words: Vec<String> = text.split_whitespace().map(fold).filter(|word| !word.is_empty()).collect();
    let when = when(&words, today)?;
    let alone = when.rest(&words).iter().all(|word| AROUND.contains(word));
    (when.from == when.to && alone).then_some(when.from)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On 2026-12-22, a Tuesday.
    fn meant(text: &str) -> Option<String> {
        let words: Vec<String> = text.split_whitespace().map(fold).collect();
        when(&words, NaiveDate::from_ymd_opt(2026, 12, 22).unwrap())
            .map(|when| if when.from == when.to { when.from.to_string() } else { format!("{} {}", when.from, when.to) })
    }

    #[test]
    fn days_are_understood_in_both_languages() {
        for (text, is) in [
            ("what did we do yesterday?", "2026-12-21"),
            ("¿qué pasó anoche?", "2026-12-21"),
            ("anteayer", "2026-12-20"),
            ("what did we play last Tuesday?", "2026-12-15"),
            ("on Friday", "2026-12-18"),
            ("el sábado pasado", "2026-12-19"),
            ("¿qué jugamos la semana pasada?", "2026-12-14 2026-12-20"),
            ("this week", "2026-12-21 2026-12-22"),
            ("el mes pasado", "2026-11-01 2026-11-30"),
            ("three days ago", "2026-12-19"),
            ("hace 2 semanas", "2026-12-05 2026-12-11"),
            ("a month ago", "2026-11-01 2026-11-30"),
            ("2026-12-08", "2026-12-08"),
            ("on November 17", "2026-11-17"),
            ("dec 8th", "2026-12-08"),
            ("el 10 de noviembre", "2026-11-10"),
            ("30 de diciembre", "2025-12-30"),
            ("3 de marzo de 2025", "2025-03-03"),
            ("what did we play in October?", "2026-10-01 2026-10-31"),
            ("in may", "2026-05-01 2026-05-31"),
        ] {
            assert_eq!(meant(text).as_deref(), Some(is), "{text}");
        }
    }

    #[test]
    fn what_is_no_day_in_the_past_is_none() {
        for text in [
            "next Thursday",
            "el jueves que viene",
            "may I ask",
            "march on",
            "mar",
            "hi",
            "one more try",
            "hace calor",
            "2026-12-30",
            "I have 3 cats",
            "",
        ] {
            assert_eq!(meant(text), None, "{text}");
        }
    }
    #[test]
    fn a_day_to_forget_is_one_day_and_nothing_else() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        for (text, day) in [
            ("yesterday", Some("2026-12-21")),
            ("about last Tuesday.", Some("2026-12-15")),
            ("the stream from December 8", Some("2026-12-08")),
            ("2026-12-08", Some("2026-12-08")),
            ("lo de ayer", Some("2026-12-21")),
            ("lo del martes pasado", Some("2026-12-15")),
            ("today", Some("2026-12-22")),
            ("last week", None),
            ("December", None),
            ("what I said yesterday", None),
            ("yesterday and Monday", None),
            ("everything", None),
            ("next Tuesday", None),
            ("the boss", None),
        ] {
            assert_eq!(one_day(text, today).map(|day| day.to_string()).as_deref(), day, "{text}");
        }
    }
}
