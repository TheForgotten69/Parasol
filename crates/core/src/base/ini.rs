//! INI files: crosire's lists, and the settings of ReShade and OptiScaler. A change touches its
//! own line only.

use super::error::Result;
use super::feed::Listed;

/// `#` and `;` start a comment only at the start of a line: a value may hold either.
fn is_comment(line: &str) -> bool {
    line.starts_with(['#', ';'])
}

fn section_of(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if is_comment(line) {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.trim()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub entries: Vec<(String, String)>,
}

impl Section {
    pub fn get(&self, key: &str) -> Option<&str> {
        let found = self.entries.iter().find(|(k, _)| k == key)?;
        Some(found.1.as_str()).filter(|value| !value.is_empty())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ini(pub Vec<Section>);

impl Listed for Ini {
    fn parse(text: &str) -> Result<Self> {
        let mut sections: Vec<Section> = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            if let Some(name) = section_of(line) {
                sections.push(Section {
                    name: name.to_string(),
                    entries: Vec::new(),
                });
            } else if let (Some((key, value)), Some(section)) = (entry(line), sections.last_mut()) {
                section.entries.push((key.into(), value.into()));
            }
        }
        match sections.is_empty() {
            true => Err(super::error::Error::format("the list has no entries")),
            false => Ok(Self(sections)),
        }
    }
}

/// The value and where its line is.
fn find(text: &str, section: &str, key: &str) -> Option<(std::ops::Range<usize>, String)> {
    let (mut at, mut inside) = (0, false);
    for line in text.split_inclusive('\n') {
        if let Some(name) = section_of(line) {
            inside = name.eq_ignore_ascii_case(section);
        } else if inside
            && let Some((found, value)) = entry(line)
            && found.eq_ignore_ascii_case(key)
        {
            return Some((at..at + line.len(), value.to_string()));
        }
        at += line.len();
    }
    None
}

pub fn get(text: &str, section: &str, key: &str) -> Option<String> {
    find(text, section, key).map(|(_, value)| value)
}

/// `text` with the key set, or taken out for none.
pub fn set(text: &str, section: &str, key: &str, value: Option<&str>) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = value.map(|value| format!("{key}={value}{end}"));
    let mut out = text.to_string();
    if let Some((at, _)) = find(text, section, key) {
        out.replace_range(at, &line.unwrap_or_default());
        return out;
    }
    let Some(line) = line else {
        return out;
    };
    let mut at = 0;
    for one in text.split_inclusive('\n') {
        at += one.len();
        if section_of(one).is_some_and(|name| name.eq_ignore_ascii_case(section)) {
            let gap = if one.ends_with('\n') { "" } else { end };
            out.insert_str(at, &format!("{gap}{line}"));
            return out;
        }
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(end);
    }
    out + &format!("[{section}]{end}{line}")
}

/// ReShade's lists: parted by commas, with two for one that belongs to the value.
pub fn split_list(value: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ',' if chars.next_if_eq(&',').is_none() => out.push(String::new()),
            c => out.last_mut().expect("never empty").push(c),
        }
    }
    out.retain(|one| !one.is_empty());
    out
}

pub fn join_list(values: &[String]) -> String {
    let values: Vec<_> = values.iter().map(|v| v.replace(',', ",,")).collect();
    values.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_are_read_without_their_comments() {
        let text = "#[00]\r\n#PackageName=Off\r\n[01]\r\nPackageName=A = b\r\nEmpty=\r\n; x=1\r\n";
        let read = Ini::parse(text).unwrap();
        assert_eq!(read.0.len(), 1);
        assert_eq!(read.0[0].get("PackageName"), Some("A = b"));
        assert_eq!(read.0[0].get("Empty"), None);
        assert_eq!(read.0[0].entries.len(), 2);
        assert!(Ini::parse("<html>").is_err());
    }

    #[test]
    fn a_change_leaves_the_rest_as_it_was() {
        let text = "; top\r\n[A]\r\nx=1\r\n\r\n[B]\r\nx=2\r\n";
        assert_eq!(get(text, "b", "X").as_deref(), Some("2"));
        let changed = set(text, "B", "x", Some("3"));
        assert_eq!(changed, "; top\r\n[A]\r\nx=1\r\n\r\n[B]\r\nx=3\r\n");
        assert_eq!(set(&changed, "B", "x", Some("2")), text);
        let added = set(text, "A", "y", Some("4"));
        assert_eq!(added, "; top\r\n[A]\r\ny=4\r\nx=1\r\n\r\n[B]\r\nx=2\r\n");
        assert_eq!(set(&added, "A", "y", None), text);
        assert_eq!(set("", "C", "z", Some("1")), "[C]\nz=1\n");
        assert_eq!(set("[C]", "C", "z", Some("1")), "[C]\nz=1\n");
        assert_eq!(set(text, "A", "none", None), text);
    }

    #[test]
    fn a_comma_in_a_value_is_doubled() {
        let values = ["a".to_string(), "b,c".to_string()];
        assert_eq!(join_list(&values), "a,b,,c");
        assert_eq!(split_list("a,b,,c"), values);
        assert!(split_list("").is_empty());
    }
}
