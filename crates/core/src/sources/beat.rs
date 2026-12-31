//! How long a game takes: what IGDB's users said, as RHI gathers it each week in one file.

use crate::base::error::{Error, Result};
use crate::base::files::plain_name;
use crate::base::web;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const LIST: &str = "https://raw.githubusercontent.com/RankFTW/RHI/main/database/time_to_beat.json";
const FRESH: Duration = Duration::from_secs(24 * 60 * 60);

/// In minutes; 0 for one nobody told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beat {
    pub story: u64,
    pub extras: u64,
    pub all: u64,
    pub players: u64,
    pub page: Option<String>,
}

fn list(cache: &Path) -> Result<Value> {
    serde_json::from_str(&web::answer(cache, LIST, FRESH)?)
        .map_err(|e| Error::format(format!("Times to beat from RHI: {e}")))
}

pub fn of(cache: &Path, name: &str, app: Option<&str>) -> Result<Option<Beat>> {
    Ok(find(&list(cache)?, name, app))
}

/// Steam's number for a game of another store; none when two games have the name.
pub fn steam_app(cache: &Path, name: &str) -> Result<Option<String>> {
    Ok(app_of(&list(cache)?, name))
}

fn app_of(list: &Value, name: &str) -> Option<String> {
    let name = plain_name(name);
    let games = list["games"].as_array()?.iter();
    let mut same = games.filter(|game| {
        let is_same = game[0].as_str().is_some_and(|one| plain_name(one) == name);
        is_same && !apps(game).is_empty()
    });
    match (same.next(), same.next()) {
        (Some(game), None) => apps(game).first().map(u64::to_string),
        _ => None,
    }
}

fn apps(game: &Value) -> Vec<u64> {
    let apps = game[5].as_array().into_iter().flatten();
    apps.filter_map(Value::as_u64).collect()
}

/// Each is `[name, story, extras, all, players, [Steam's numbers], IGDB's page]`.
fn find(list: &Value, name: &str, app: Option<&str>) -> Option<Beat> {
    let games = list["games"].as_array()?;
    let app = app.and_then(|app| app.parse::<u64>().ok());
    let name = plain_name(name);
    let same = |game: &&Value| game[0].as_str().is_some_and(|one| plain_name(one) == name);
    let by_app = app.and_then(|app| games.iter().find(|game| apps(game).contains(&app)));
    // One of the same name with another number on Steam is another game.
    let by_name = || {
        let same = games.iter().filter(same);
        same.filter(|game| app.is_none() || apps(game).is_empty())
            .max_by_key(|game| game[4].as_u64())
    };
    let game = by_app.or_else(by_name)?;
    let number = |nth: usize| game[nth].as_u64().unwrap_or_default();
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let page = game[6]
        .as_str()
        .filter(|page| !page.is_empty() && page.chars().all(is_plain));
    let beat = Beat {
        story: number(1),
        extras: number(2),
        all: number(3),
        players: number(4),
        page: page.map(|page| format!("https://www.igdb.com/games/{page}")),
    };
    (beat.story + beat.extras + beat.all > 0).then_some(beat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_game_is_found_by_its_number_before_its_name() {
        let list = json!({"games": [
            ["Prey", 600, 0, 0, 9, [1], "prey"],
            ["Prey", 1000, 1500, 2000, 5, [2], "../x"],
            ["Own", 60, 0, 0, 1, [], "own"],
            ["Empty", 0, 0, 0, 1, [], "empty"],
        ]});
        let prey = find(&list, "Prey", Some("2")).unwrap();
        assert_eq!((prey.story, prey.players, prey.page), (1000, 5, None));
        assert_eq!(find(&list, "Prey", Some("3")), None);
        assert_eq!(find(&list, "PREY", None).unwrap().story, 600);
        let own = find(&list, "Own", Some("7")).unwrap();
        assert_eq!(own.page.as_deref(), Some("https://www.igdb.com/games/own"));
        assert_eq!(find(&list, "Empty", None), None);
        assert_eq!(app_of(&list, "prey"), None);
        assert_eq!(app_of(&list, "Own"), None);
        let list = json!({"games": [["The Game", 1, 0, 0, 1, [7, 8], ""]]});
        assert_eq!(app_of(&list, "the game").as_deref(), Some("7"));
    }
}
