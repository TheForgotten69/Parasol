//! Pictures people made for games, from SteamGridDB (steamgriddb.com, its API's version 2), which
//! asks each user for a key of their own.

use crate::base::error::{Error, Result};
use crate::base::web;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

pub const KEY_PAGE: &str = "https://www.steamgriddb.com/profile/preferences/api";
const API: &str = "https://www.steamgriddb.com/api/v2";
const FRESH: Duration = Duration::from_secs(24 * 60 * 60);

/// The shapes Parasol shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Cover,
    Banner,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Grid {
    pub url: String,
    pub thumb: String,
    #[serde(default)]
    pub author: Author,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Author {
    pub name: String,
}

#[derive(Deserialize)]
struct Answer<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct Named {
    id: u64,
}

fn read<T: for<'a> Deserialize<'a>>(text: &str) -> Result<Vec<T>> {
    let answer: Answer<T> = serde_json::from_str(text)
        .map_err(|e| Error::format(format!("Unexpected response from SteamGridDB: {e}")))?;
    Ok(answer.data)
}

fn address(of: &str, shape: Shape) -> String {
    let (what, sizes) = match shape {
        Shape::Cover => ("grids", "dimensions=600x900,342x482,660x930&"),
        Shape::Banner => ("heroes", ""),
    };
    format!(
        "{API}/{what}/{of}?{sizes}types=static&mimes=image/png,image/jpeg&nsfw=false&humor=false&epilepsy=false"
    )
}

/// The best liked first. By Steam's number where the game has one there, or else by its name.
pub fn find(
    cache: &Path,
    key: &str,
    app: Option<&str>,
    name: &str,
    shape: Shape,
) -> Result<Vec<Grid>> {
    find_with(app, name, shape, |url| {
        web::answer_by(cache, url, FRESH, |url| web::text_with(url, key))
    })
}

fn find_with(
    app: Option<&str>,
    name: &str,
    shape: Shape,
    ask: impl Fn(&str) -> Result<String>,
) -> Result<Vec<Grid>> {
    let of = |of: &str| {
        let mut found: Vec<Grid> = read(&ask(&address(of, shape))?)?;
        // They are shown and kept as they are, so from nowhere else.
        let is_theirs = |url: &str| {
            let host = url
                .strip_prefix("https://")
                .and_then(|at| at.split('/').next());
            host.is_some_and(|host| host == "steamgriddb.com" || host.ends_with(".steamgriddb.com"))
        };
        found.retain(|one| is_theirs(&one.url) && is_theirs(&one.thumb));
        Ok(found)
    };
    let by_app = app.map(|app| of(&format!("steam/{app}")));
    match by_app {
        Some(Err(Error::Missing(_))) | None => {}
        Some(found) => return found,
    }
    let search = format!("{API}/search/autocomplete/{}", web::encoded(name));
    let games: Vec<Named> = match ask(&search) {
        Err(Error::Missing(_)) => Vec::new(),
        answer => read(&answer?)?,
    };
    match games.first() {
        Some(game) => of(&format!("game/{}", game.id)),
        None => Ok(Vec::new()),
    }
}

/// Whether SteamGridDB takes the key.
pub fn check(key: &str) -> Result<()> {
    web::text_with(&format!("{API}/search/autocomplete/portal"), key)
        .map(|_| ())
        .map_err(|e| match e {
            Error::Refused(_) => Error::refused("SteamGridDB does not accept this key"),
            other => other,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_game_is_found_by_its_number_or_its_name() {
        let asked = RefCell::new(Vec::new());
        let grids = r#"{"success":true,"data":[
            {"id":1,"url":"https://cdn2.steamgriddb.com/a.png","thumb":"https://cdn2.steamgriddb.com/t.jpg","author":{"name":"x"}},
            {"id":2,"url":"https://elsewhere.com/steamgriddb.com/a.png","thumb":"https://elsewhere.com/a.png"}]}"#;
        let ask = |url: &str| {
            asked.borrow_mut().push(url.to_string());
            match url {
                _ if url.contains("/steam/7") => Err(Error::Missing(url.into())),
                _ if url.contains("/search/") => Ok(r#"{"data":[{"id":42,"name":"A"}]}"#.into()),
                _ => Ok(grids.into()),
            }
        };
        let found = find_with(Some("6"), "A game", Shape::Cover, ask).unwrap();
        assert_eq!((found.len(), found[0].author.name.as_str()), (1, "x"));
        assert_eq!(asked.take().len(), 1);
        assert_eq!(
            find_with(Some("7"), "A game", Shape::Banner, ask)
                .unwrap()
                .len(),
            1
        );
        let asked = asked.take();
        assert!(asked[1].ends_with("/search/autocomplete/A%20game"));
        assert!(asked[2].contains("/heroes/game/42?"));
    }
}
