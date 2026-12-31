//! RHI's own list of shader packs, which is C# source: `new(Id: "…", Url: "…", …)` for each. One
//! written in a way that is not known here is an error, so the last good list stays.

use super::packs::{Kind, Pack};
use crate::Result;
use crate::base::error::Error;
use std::collections::{BTreeMap, BTreeSet};
use std::iter::Peekable;
use std::vec::IntoIter;

/// RHI has over 70.
const FEWEST: usize = 50;

#[derive(Debug, PartialEq)]
enum Token {
    Text(String),
    Word(String),
    Mark(char),
}

enum Value {
    /// A text, or a constant: of `SourceKind.DirectUrl`, the end.
    One(String),
    List(Vec<String>),
}

fn unknown(what: &str) -> Error {
    Error::format(format!(
        "RHI writes its shader packs in another way: {what}"
    ))
}

fn tokens(source: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        let end = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").ok_or_else(|| unknown("a comment"))? + 2
        } else if first == '"' {
            let mut is_escaped = false;
            let end = rest[1..].find(|c| {
                let is_end = c == '"' && !is_escaped;
                is_escaped = c == '\\' && !is_escaped;
                is_end
            });
            let end = end.ok_or_else(|| unknown("a text"))? + 2;
            // The escapes in use are JSON's too.
            let text = serde_json::from_str(&rest[..end]).map_err(|_| unknown(&rest[..end]))?;
            out.push(Token::Text(text));
            end
        } else if is_word(first) {
            let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            out.push(Token::Word(rest[..end].into()));
            end
        } else {
            out.push(Token::Mark(first));
            first.len_utf8()
        };
        rest = rest[end..].trim_start();
    }
    Ok(out)
}

struct Reader(Peekable<IntoIter<Token>>);

impl Reader {
    fn has(&mut self, mark: char) -> bool {
        self.0.next_if_eq(&Token::Mark(mark)).is_some()
    }

    fn want(&mut self, mark: char) -> Result<()> {
        match self.has(mark) {
            true => Ok(()),
            false => Err(unknown(&format!("{:?} in place of {mark}", self.0.peek()))),
        }
    }

    fn word(&mut self) -> Result<String> {
        match self.0.next() {
            Some(Token::Word(word)) => Ok(word),
            other => Err(unknown(&format!("{other:?} in place of a name"))),
        }
    }

    fn value(&mut self) -> Result<Value> {
        let word = match self.0.next() {
            Some(Token::Text(text)) => return Ok(Value::One(text)),
            Some(Token::Word(word)) => word,
            other => return Err(unknown(&format!("{other:?} in place of a value"))),
        };
        if word != "new" {
            let end = word.rsplit('.').next().unwrap_or(&word);
            return Ok(Value::One(end.into()));
        }
        for mark in ['[', ']', '{'] {
            self.want(mark)?;
        }
        let mut all = Vec::new();
        while !self.has('}') {
            match self.0.next() {
                Some(Token::Text(text)) => all.push(text),
                other => return Err(unknown(&format!("{other:?} in a list"))),
            }
            self.has(',');
        }
        Ok(Value::List(all))
    }

    fn pack(&mut self) -> Result<Pack> {
        let mut found = BTreeMap::new();
        while !self.has(')') {
            let name = self.word()?;
            self.want(':')?;
            found.insert(name, self.value()?);
            self.has(',');
        }
        let mut text = |name: &str| match found.remove(name) {
            Some(Value::One(text)) => Some(text),
            _ => None,
        };
        let id = text("Id").ok_or_else(|| unknown("a pack without Id"))?;
        let mut needed = |name: &str| {
            let missing = || unknown(&format!("{id} has no {name}"));
            text(name).ok_or_else(missing)
        };
        let (name, kind, url) = (needed("DisplayName")?, needed("Kind")?, needed("Url")?);
        Ok(Pack {
            name,
            url,
            kind: Kind::named(&kind)
                .ok_or_else(|| unknown(&format!("{id} is of the kind {kind}")))?,
            asset: text("AssetExt").filter(|end| end != "null"),
            about: text("Description").unwrap_or_default(),
            category: text("Category").unwrap_or_default(),
            default: text("IsMinimum").as_deref() == Some("true"),
            requires: match found.remove("Requires") {
                Some(Value::List(all)) => all,
                _ => Vec::new(),
            },
            id,
            ..Pack::default()
        })
    }
}

pub fn read(source: &str) -> Result<Vec<Pack>> {
    let body = source
        .split_once("DefaultPacks =")
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map(|(body, _)| body)
        .ok_or_else(|| unknown("no DefaultPacks"))?;
    let mut reader = Reader(tokens(body)?.into_iter().peekable());
    reader.want('{')?;
    let mut packs = Vec::new();
    while reader.0.peek().is_some() {
        if reader.word()? != "new" {
            return Err(unknown("a pack that is not new"));
        }
        reader
            .0
            .next_if(|one| *one == Token::Word("ShaderPack".into()));
        reader.want('(')?;
        packs.push(reader.pack()?);
        reader.has(',');
    }
    packs.retain(|pack| !pack.url.is_empty());
    check(&packs)?;
    Ok(packs)
}

fn check(packs: &[Pack]) -> Result<()> {
    let ids: BTreeSet<&String> = packs.iter().map(|pack| &pack.id).collect();
    if packs.len() < FEWEST || ids.len() != packs.len() {
        let told = format!("{} packs with {} names", packs.len(), ids.len());
        return Err(unknown(&told));
    }
    let mut required = packs.iter().flat_map(|pack| &pack.requires);
    if let Some(missing) = required.find(|id| !ids.contains(id)) {
        return Err(unknown(&format!("{missing} is needed and not there")));
    }
    match packs.iter().any(|pack| pack.default) {
        true => Ok(()),
        false => Err(unknown("none is chosen by default")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RHI: &str = include_str!("../../assets/rhi/ShaderPackService.cs");

    #[test]
    fn rhis_source_is_read_whole() {
        let packs = read(RHI).unwrap();
        let entries = RHI.matches("Id          :").count();
        assert!(
            packs.len() >= 70 && packs.len() <= entries,
            "{}",
            packs.len()
        );
        let first = &packs[0];
        assert_eq!((first.id.as_str(), first.kind), ("Lilium", Kind::Release));
        assert_eq!(first.asset.as_deref(), Some(".7z"));
        assert_eq!(first.category, "Essential");
        assert!(first.default && first.url.starts_with("https://"));
        assert!(packs.iter().any(|pack| !pack.requires.is_empty()));
    }

    #[test]
    fn each_way_of_writing_one_is_known_or_told() {
        let one = |body: &str| {
            let mut reader = Reader(tokens(body).unwrap().into_iter().peekable());
            reader.pack()
        };
        let pack = one(
            "Id: \"A\", // why\n DisplayName: \"a \\\"b\\\" // c\", Kind: K.DirectUrl, \
             Url: \"https://x\", Requires: new[] { \"B\", \"C\" }, AssetExt: null)",
        )
        .unwrap();
        assert_eq!(pack.name, "a \"b\" // c");
        assert_eq!(pack.requires, ["B", "C"]);
        assert_eq!((pack.asset, pack.default), (None, false));
        assert!(
            one("Id: \"A\", DisplayName: \"a\", Kind: K.Torrent, Url: \"https://x\")").is_err()
        );
        assert!(one("Id: \"A\", Url: \"https://x\")").is_err());
        assert!(read("nothing").is_err());
        let fewer = RHI.replacen("Id          :", "Name        :", 1);
        assert!(read(&fewer).is_err());
    }
}
