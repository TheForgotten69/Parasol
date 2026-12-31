//! What each release of a Proton says of its own variables: the tables in its README, read at the
//! release that is installed, as builds add, rename and drop them.

use serde::Deserialize;
use std::sync::LazyLock;

/// A variable as its Proton's makers describe it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Described {
    pub name: String,
    /// The heading it stands under.
    pub group: String,
    pub about: String,
    /// What it may be, in their words.
    #[serde(rename = "hint")]
    pub values: Option<String>,
    /// What it is when nobody sets it, in their words.
    pub usual: Option<String>,
}

/// Parasol's own words, for what a release does not describe and for when it cannot be read.
pub static KNOWN: LazyLock<Vec<Described>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/lists/proton.json")).unwrap_or_default()
});

pub fn is_name(text: &str) -> bool {
    text.len() > 3
        && text.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Those in a cell: `A` or `B`, `A=1`,`B=1`.
fn names(cell: &str) -> Vec<String> {
    let words = plain(cell);
    let words = words.split(|c: char| c.is_whitespace() || c == ',');
    let names = words.map(|word| word.split('=').next().unwrap_or(word));
    let names = names.filter(|name| is_name(name)).map(String::from);
    names.collect()
}

/// The cells of a table's line; `\|` is a stroke in one.
fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim().strip_prefix('|')?;
    let line = line.strip_suffix('|').unwrap_or(line).replace("\\|", "\0");
    let cells = line.split('|');
    Some(cells.map(|cell| cell.trim().replace('\0', "|")).collect())
}

/// Markdown and the few tags in it as plain words: `[words](address)` is its words.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['[', '<', '`', '*', '\\']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let link = rest.strip_prefix('[').and_then(|inside| {
            let (words, after) = inside.split_once("](")?;
            Some((words, after.split_once(')')?.1))
        });
        let tag = rest.strip_prefix('<').and_then(|inside| {
            let (tag, after) = inside.split_once('>')?;
            let tag = tag.trim_start_matches('/');
            let is_tag = tag.starts_with(|c: char| c.is_ascii_alphabetic());
            (is_tag && !tag.contains([' ', ':'])).then_some(after)
        });
        if let Some((words, after)) = link {
            out.push_str(&plain(words));
            rest = after;
        } else if let Some(after) = tag {
            rest = after;
        } else {
            let is_kept = rest.starts_with(['[', '<']);
            out.push_str(if is_kept { &rest[..1] } else { "" });
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every table with a column of variables.
pub fn read(text: &str) -> Vec<Described> {
    struct Columns {
        name: usize,
        about: Option<usize>,
        values: Option<usize>,
        usual: Option<usize>,
        /// Of a table of what is no more: what took its place.
        now: Option<usize>,
    }
    let mut out: Vec<Described> = Vec::new();
    let (mut group, mut columns, mut before) = (String::new(), None, "");
    for line in text.lines() {
        let Some(cells) = cells(line) else {
            columns = None;
            let is_rule = line.len() > 3 && line.chars().all(|c| matches!(c, '-' | '='));
            if let Some(title) = line.strip_prefix('#') {
                group = plain(title.trim_start_matches('#'));
            } else if is_rule && !before.trim().is_empty() {
                group = plain(before);
            }
            before = line;
            continue;
        };
        let Some(now) = &columns else {
            let titles: Vec<_> = cells.iter().map(|one| plain(one).to_lowercase()).collect();
            let find = |words: &[&str]| {
                titles
                    .iter()
                    .position(|title| words.iter().any(|word| title.contains(word)))
            };
            columns = Some(find(&["variable"]).map(|name| {
                Columns {
                    name,
                    about: find(&["description", "what it does"]),
                    values: find(&["values"]),
                    usual: find(&["default"]),
                    now: titles
                        .iter()
                        .position(|title| title.contains("new") && title.contains("variable")),
                }
            }));
            continue;
        };
        let Some(now) = now else { continue };
        let cell = |nth: Option<usize>| {
            let text = plain(cells.get(nth?)?);
            Some(text).filter(|text| !text.is_empty())
        };
        let Some(name) = cells.get(now.name) else {
            continue;
        };
        for name in names(name) {
            if out.iter().any(|one| one.name == name) {
                continue;
            }
            let instead = now.now.filter(|nth| *nth != now.name);
            let instead = cell(instead).filter(|new| is_name(new));
            out.push(Described {
                name,
                group: group.clone(),
                about: match instead {
                    Some(new) => format!("No longer used. Replaced by {new}."),
                    None => cell(now.about).unwrap_or_default(),
                },
                values: cell(now.values),
                usual: cell(now.usual),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_makers_tables_are_read() {
        // Wineland's, GE's and CachyOS' own ways, from their READMEs.
        let read = read(
            "### Desktop\n\n\
             | Variable | Values | Default | What it does |\n| --- | --- | --- | --- |\n\
             | `PROTON_ENABLE_WAYLAND` | `0` or `1` | On in a Wayland session | Selects [Wine's driver](docs/A.md#b). |\n\
             | `PROTON_HUD` | `0` or `1` to `5` | Off | Shows a preset. |\n\n\
             ## Options\n\n| Compat config string | Environment Variable | Description |\n| :-- | :-- | :-- |\n\
             | <tt>wined3d</tt> | <tt>PROTON_USE_WINED3D</tt> | Use `nvngx_dlss(d\\|g).dll`, see <https://a.b>. |\n\
             | `sdl` | `PROTON_USE_SDL` or `PROTON_PREFER_SDL=1` | Uses SDL. |\n\
             | `noforcelgadd` | | Disable it. |\n\n\
             Retired environment variables\n-----------------\n\
             | **Old** Environment Variable | **New** Environment Variable | Description |\n|:--|:--|:--|\n\
             | `PROTON_ENABLE_HDR` | `DXVK_HDR` | |\n| `PROTON_HUD` | N/A | |\n\n\
             | Name | SteamDB link |\n| --- | --- |\n| NOT_ONE | x |\n",
        );
        let names: Vec<_> = read.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "PROTON_ENABLE_WAYLAND",
                "PROTON_HUD",
                "PROTON_USE_WINED3D",
                "PROTON_USE_SDL",
                "PROTON_PREFER_SDL",
                "PROTON_ENABLE_HDR"
            ]
        );
        assert_eq!(read[0].about, "Selects Wine's driver.");
        assert_eq!(read[0].usual.as_deref(), Some("On in a Wayland session"));
        assert_eq!(read[1].values.as_deref(), Some("0 or 1 to 5"));
        assert_eq!(read[2].about, "Use nvngx_dlss(d|g).dll, see <https://a.b>.");
        assert_eq!(read[2].group, "Options");
        assert_eq!(read[5].about, "No longer used. Replaced by DXVK_HDR.");
        assert_eq!(read[5].group, "Retired environment variables");
    }

    #[test]
    fn parasols_own_list_reads() {
        assert!(KNOWN.len() > 50);
        assert!(
            KNOWN
                .iter()
                .all(|one| is_name(&one.name) && !one.about.is_empty())
        );
    }
}
