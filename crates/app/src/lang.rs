//! The words shown. The English ones are RHI's own wherever it has the same thing to say, so its
//! translations fit; `tools/rhi_strings.py` picks those out, and lists what only Parasol says.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;

type Words = HashMap<String, String>;

pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    pub translators: &'static str,
    words: &'static str,
}

macro_rules! languages {
    ($($code:literal $name:literal $translators:literal,)*) => {
        /// Those RHI's users translated it to.
        pub const LANGUAGES: &[Language] = &[$(Language {
            code: $code,
            name: $name,
            translators: $translators,
            words: include_str!(concat!("../assets/languages/", $code, ".json")),
        }),*];
    };
}

languages![
    "ar" "العربية" "ds1s1s1",
    "de" "Deutsch" "Claude",
    "es" "Español" "Chace2005",
    "fr" "Français" "Guillaume0398, Ilithy",
    "mt" "Malti" "RankFTW",
    "pl" "Polski" "GS",
    "pt-BR" "Português (Brasil)" "Lagarto",
    "ru" "Русский" "evstouq",
    "sco" "Scots" "RankFTW",
    "zh-CN" "简体中文" "HuaHua-Technophile, Juij, DC1024",
];

thread_local! {
    static NOW: Cell<Option<&'static Words>> = const { Cell::new(None) };
}

fn read(language: &Language) -> Words {
    serde_json::from_str(language.words).unwrap_or_default()
}

/// Shows this language from now on; English when none, or one there is not.
pub fn choose(code: Option<&str>) {
    let language = code.and_then(|code| LANGUAGES.iter().find(|one| one.code == code));
    // Each is chosen a few times in a run at most, and is small.
    let words = language.map(|language| &*Box::leak(Box::new(read(language))));
    NOW.set(words);
}

/// A text in the language shown, or as it is where that has none.
pub fn l(text: &'static str) -> &'static str {
    NOW.get()
        .and_then(|words| words.get(text))
        .map_or(text, String::as_str)
}

/// Words from a list or the core, in the user's language where that has them.
pub fn l_of(text: &str) -> String {
    let known = NOW.get().and_then(|words| words.get(text));
    known.map_or_else(|| text.to_string(), Clone::clone)
}

/// The same with `{0}`, `{1}` in it, which languages put in their own order.
pub fn lf(text: &'static str, holds: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = l(text);
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((mark, after)) = after.split_once('}') else {
            rest = after;
            break;
        };
        // RHI's marks may say how a number is written (`{1:00}`); here that is done before.
        let nth = mark
            .split(':')
            .next()
            .and_then(|nth| nth.parse::<usize>().ok());
        if let Some(one) = nth.and_then(|nth| holds.get(nth)) {
            out.push_str(&one.to_string());
        }
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(text: &str) -> Vec<&str> {
        let marks = text.split('{').skip(1).filter_map(|t| t.split_once('}'));
        let mut marks: Vec<_> = marks.map(|(mark, _)| &mark[..1]).collect();
        marks.sort_unstable();
        marks.dedup();
        marks
    }

    #[test]
    fn every_language_is_read_and_keeps_the_marks() {
        for language in LANGUAGES {
            let words = read(language);
            assert!(words.len() > 100, "{} has {}", language.code, words.len());
            for (text, other) in words {
                assert_eq!(marks(&text), marks(&other), "{}: {text}", language.code);
            }
        }
    }

    #[test]
    fn a_text_is_told_in_the_language_chosen_or_in_english() {
        assert_eq!(lf("{0}h {1:00}m ago", &[&2, &"05"]), "2h 05m ago");
        choose(Some("de"));
        assert_eq!(l("Settings"), "Einstellungen");
        assert_eq!(l("Said by nobody"), "Said by nobody");
        choose(Some("xx"));
        assert_eq!(l("Settings"), "Settings");
    }
}
