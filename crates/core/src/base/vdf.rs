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
                            None => return Err(Error::format("unfinished text in a VDF file")),
                        },
                        Some((_, c)) => value.push(c),
                        None => return Err(Error::format("unfinished text in a VDF file")),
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
    let misplaced = || Error::format("a brace is misplaced in a VDF file");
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

pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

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
