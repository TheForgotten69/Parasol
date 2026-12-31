//! Valve's KeyValues text. A value keeps where it stood, so one can be replaced in Steam's
//! settings without writing the rest again.

use super::error::{Error, Result};
use std::ops::Range;

#[derive(Debug, Default, Clone)]
pub struct Node {
    pub key: String,
    pub value: Option<String>,
    /// The value with its quotes, or the closing brace of a block.
    pub at: Range<usize>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn child(&self, key: &str) -> Option<&Node> {
        self.children
            .iter()
            .find(|n| n.key.eq_ignore_ascii_case(key))
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.child(key)?.value.as_deref()
    }

    pub fn at(&self, keys: &[&str]) -> Option<&Node> {
        keys.iter().try_fold(self, |node, key| node.child(key))
    }
}

enum Token {
    Open,
    Close(usize),
    Text(String, Range<usize>),
}

fn tokens(text: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close(start)),
            '"' => {
                let mut value = String::new();
                let end = loop {
                    match chars.next() {
                        Some((at, '"')) => break at + 1,
                        Some((_, '\\')) => match chars.next() {
                            Some((_, c @ ('\\' | '"'))) => value.push(c),
                            Some((_, 'n')) => value.push('\n'),
                            Some((_, 't')) => value.push('\t'),
                            Some((_, c)) => value.extend(['\\', c]),
                            None => {
                                return Err(Error::format(
                                    "a text string in a VDF file is \
                                                         incomplete",
                                ));
                            }
                        },
                        Some((_, c)) => value.push(c),
                        None => {
                            return Err(Error::format(
                                "a text string in a VDF file is \
                                                         incomplete",
                            ));
                        }
                    }
                };
                out.push(Token::Text(value, start..end));
            }
            '/' if chars.peek().is_some_and(|(_, c)| *c == '/') => {
                while chars.next_if(|(_, c)| *c != '\n').is_some() {}
            }
            c if c.is_whitespace() || c == '\u{feff}' => {}
            c => {
                let mut value = String::from(c);
                let mut end = start + c.len_utf8();
                while let Some((at, c)) =
                    chars.next_if(|(_, c)| !c.is_whitespace() && !matches!(c, '{' | '}' | '"'))
                {
                    value.push(c);
                    end = at + c.len_utf8();
                }
                out.push(Token::Text(value, start..end));
            }
        }
    }
    Ok(out)
}

pub fn parse(text: &str) -> Result<Node> {
    let mut open = vec![Node::default()];
    let mut key: Option<String> = None;
    let misplaced = || Error::format("a brace is in the wrong place in a VDF file");
    for token in tokens(text)? {
        match (token, key.take()) {
            (Token::Text(text, _), None) => key = Some(text),
            (Token::Text(value, at), Some(key)) => {
                let parent = open.last_mut().ok_or_else(misplaced)?;
                parent.children.push(Node {
                    key,
                    value: Some(value),
                    at,
                    children: Vec::new(),
                });
            }
            (Token::Open, Some(key)) => open.push(Node {
                key,
                ..Node::default()
            }),
            (Token::Close(at), None) if open.len() > 1 => {
                let mut done = open.pop().ok_or_else(misplaced)?;
                done.at = at..at + 1;
                open.last_mut().ok_or_else(misplaced)?.children.push(done);
            }
            _ => return Err(misplaced()),
        }
    }
    match (open.len(), key) {
        (1, None) => open.pop().ok_or_else(misplaced),
        _ => Err(Error::format("a VDF file ends too early")),
    }
}

fn text<'a>(take: &mut impl FnMut(usize) -> Result<&'a [u8]>) -> Result<String> {
    let mut out = Vec::new();
    loop {
        match take(1)?[0] {
            0 => return Ok(String::from_utf8_lossy(&out).into_owned()),
            byte => out.push(byte),
        }
    }
}

/// The binary form Steam keeps its caches in. A number is given as its text. With `names`, a key
/// is written as its place among them.
pub fn parse_binary(bytes: &[u8], names: Option<&[String]>) -> Result<Node> {
    let short = || Error::format("a binary VDF file ends too early");
    let mut rest = bytes;
    let mut take = |number: usize| {
        let (taken, left) = rest.split_at_checked(number).ok_or_else(short)?;
        rest = left;
        Ok::<_, Error>(taken)
    };
    let mut open = vec![Node::default()];
    loop {
        let kind = match take(1) {
            Ok(kind) => kind[0],
            // The last block's end is not always written.
            Err(_) if open.len() == 1 => break,
            Err(e) => return Err(e),
        };
        const END: u8 = 8;
        if kind == END {
            let done = open.pop().ok_or_else(short)?;
            match open.last_mut() {
                Some(parent) => parent.children.push(done),
                None => return Ok(done),
            }
            continue;
        }
        let key = match names {
            None => text(&mut take)?,
            Some(names) => {
                let four = take(4)?.try_into().map_err(|_| short())?;
                let nth = usize::try_from(u32::from_le_bytes(four)).ok();
                nth.and_then(|nth| names.get(nth))
                    .cloned()
                    .ok_or_else(|| Error::format("a binary VDF file has a key with no name"))?
            }
        };
        let value = match kind {
            0 => {
                open.push(Node {
                    key,
                    ..Node::default()
                });
                continue;
            }
            1 => text(&mut take)?,
            2 | 4 | 6 => {
                let four = take(4)?.try_into().map_err(|_| short())?;
                i32::from_le_bytes(four).to_string()
            }
            3 => {
                let four = take(4)?.try_into().map_err(|_| short())?;
                f32::from_le_bytes(four).to_string()
            }
            7 | 10 => {
                let eight = take(8)?.try_into().map_err(|_| short())?;
                i64::from_le_bytes(eight).to_string()
            }
            _ => {
                return Err(Error::format(
                    "a binary VDF file contains an unknown value type",
                ));
            }
        };
        open.last_mut().ok_or_else(short)?.children.push(Node {
            key,
            value: Some(value),
            ..Node::default()
        });
    }
    open.pop().ok_or_else(short)
}

pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_binary_form_is_read_and_a_cut_one_refused() {
        let whole = b"\0a\0\x01b\0hi\0\x02n\0\xff\xff\xff\xff\x08\x08";
        let root = parse_binary(whole, None).unwrap();
        assert_eq!(root.at(&["a"]).unwrap().text("b"), Some("hi"));
        assert_eq!(root.at(&["a"]).unwrap().text("n"), Some("-1"));
        assert!(parse_binary(&whole[..9], None).is_err());
        assert!(parse_binary(b"\x55a\0", None).is_err());
    }

    #[test]
    fn values_blocks_and_places_are_read() {
        let text = "// a comment\n\"a\"\n{\n\t\"Path\"\t\"C:\\\\x \\\"y\\\"\"\n\t\"b\" { \"1\" \"2\" }\n}\n";
        let root = parse(text).unwrap();
        let path = root.at(&["A", "path"]).unwrap();
        assert_eq!(path.value.as_deref(), Some("C:\\x \"y\""));
        assert_eq!(&text[path.at.clone()], quoted("C:\\x \"y\""));
        assert_eq!(root.at(&["a", "b"]).unwrap().text("1"), Some("2"));
        assert_eq!(&text[root.child("a").unwrap().at.clone()], "}");
    }

    #[test]
    fn a_broken_file_is_an_error() {
        for text in ["\"a\" {", "}", "\"a\"", "\"a", "\"a\" { \"b\" }", "{ }"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
