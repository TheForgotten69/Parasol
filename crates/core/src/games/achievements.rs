//! A Steam game's achievements, as Steam keeps them on this computer.

use super::steam;
use crate::base::error::{Error, Result};
use crate::base::{files, vdf, web};
use jiff::Timestamp;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

const FRESH: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, PartialEq)]
pub struct Achievement {
    /// Steam's own name for it, which its public numbers go by.
    pub id: String,
    pub name: String,
    pub about: String,
    /// Its makers would not have it told before it is earned.
    pub is_secret: bool,
    pub is_earned: bool,
    pub earned: Option<Timestamp>,
    /// How many in a hundred players have it.
    pub rarity: Option<f64>,
    /// Where its picture is: in colour once earned.
    pub picture: Option<String>,
}

/// Those earned first, the newest first; then the others in the game's order. None when Steam
/// keeps none for the app.
pub fn of(root: &Path, cache: &Path, app: &str) -> Result<Vec<Achievement>> {
    let stats = root.join("appcache/stats");
    let schema = stats.join(format!("UserGameStatsSchema_{app}.bin"));
    if !schema.is_file() {
        return Ok(Vec::new());
    }
    let schema = vdf::parse_binary(&files::read(&schema)?, None)?;
    let earned = steam::account(root)
        .and_then(|user| std::fs::read(stats.join(format!("UserGameStats_{user}_{app}.bin"))).ok())
        .and_then(|bytes| vdf::parse_binary(&bytes, None).ok())
        .unwrap_or_default();
    let mut out = read(&schema, &earned, app);
    if !out.is_empty() {
        // Without them the list still says the rest.
        let rarity = rarity(cache, app).unwrap_or_default();
        for one in &mut out {
            one.rarity = rarity.get(&one.id).copied();
        }
    }
    Ok(out)
}

fn read(schema: &vdf::Node, earned: &vdf::Node, app: &str) -> Vec<Achievement> {
    let number = |node: &vdf::Node, key: &str| node.text(key)?.parse::<i64>().ok();
    let blocks = schema.at(&[app, "stats"]);
    let mut out = Vec::new();
    for block in blocks.into_iter().flat_map(|blocks| &blocks.children) {
        let mine = earned.at(&["cache", &block.key]);
        // One bit for each, in a number written as if it had a sign.
        let done = mine.and_then(|mine| number(mine, "data")).unwrap_or(0) as u64;
        let bits = block.child("bits");
        for bit in bits.into_iter().flat_map(|bits| &bits.children) {
            let Some(nth) = bit.key.parse::<u32>().ok().filter(|nth| *nth < 64) else {
                continue;
            };
            let Some(id) = bit.text("name") else {
                continue;
            };
            let shown = bit.child("display");
            let text = |key: &str| {
                let told = shown?.child(key)?;
                // A text alone, or one for each language.
                let told = told.value.as_deref().or_else(|| told.text("english"))?;
                Some(told.trim().to_string()).filter(|text| !text.is_empty())
            };
            let is_earned = done & (1 << nth) != 0;
            let when = mine
                .filter(|_| is_earned)
                .and_then(|mine| number(mine.child("AchievementTimes")?, &bit.key))
                .filter(|at| *at > 0);
            let grey = text("icon_gray").filter(|_| !is_earned);
            out.push(Achievement {
                name: text("name").unwrap_or_else(|| id.to_string()),
                about: text("desc").unwrap_or_default(),
                is_secret: shown.and_then(|shown| shown.text("hidden")) == Some("1"),
                is_earned,
                earned: when.and_then(|at| Timestamp::from_second(at).ok()),
                rarity: None,
                picture: grey
                    .or_else(|| text("icon"))
                    .and_then(|name| picture(app, &name)),
                id: id.to_string(),
            });
        }
    }
    out.sort_by_key(|one| (!one.is_earned, std::cmp::Reverse(one.earned)));
    out
}

/// The name comes from the game, so it may be nothing more than a file's.
fn picture(app: &str, name: &str) -> Option<String> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    let (stem, ending) = name.rsplit_once('.')?;
    let fits = !stem.is_empty()
        && stem.chars().all(is_plain)
        && ["jpg", "jpeg", "png"].contains(&ending.to_ascii_lowercase().as_str());
    fits.then(|| {
        format!("https://cdn.steamstatic.com/steamcommunity/public/images/apps/{app}/{name}")
    })
}

fn rarity(cache: &Path, app: &str) -> Result<BTreeMap<String, f64>> {
    let url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp\
         /v0002/?gameid={app}"
    );
    let answer: Value = serde_json::from_str(&web::answer(cache, &url, FRESH)?)
        .map_err(|e| Error::format(format!("Steam statistics for {app}: {e}")))?;
    let list = answer["achievementpercentages"]["achievements"].as_array();
    let read = |one: &Value| {
        let share = &one["percent"];
        // A number, or a number written as text.
        let share = share.as_f64().or_else(|| share.as_str()?.parse().ok())?;
        Some((one["name"].as_str()?.to_string(), share.clamp(0., 100.)))
    };
    Ok(list.into_iter().flatten().filter_map(read).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(key: &str, holds: &[Vec<u8>]) -> Vec<u8> {
        [&[0], key.as_bytes(), &[0], &holds.concat(), &[8]].concat()
    }

    fn text(key: &str, value: &str) -> Vec<u8> {
        [&[1], key.as_bytes(), &[0], value.as_bytes(), &[0]].concat()
    }

    fn number(key: &str, value: i32) -> Vec<u8> {
        [&[2], key.as_bytes(), &[0], &value.to_le_bytes()[..]].concat()
    }

    #[test]
    fn what_is_earned_comes_first_with_its_date() {
        let one = |nth: &str, id: &str, icon: &str| {
            let shown = [
                block("name", &[text("english", id)]),
                text("desc", "how"),
                text("hidden", "1"),
                text("icon", icon),
                text("icon_gray", "grey.jpg"),
            ];
            block(nth, &[text("name", id), block("display", &shown)])
        };
        let bits = [
            one("0", "A", "a.jpg"),
            one("31", "B", "../b.jpg"),
            one("2", "C", "c.jpg"),
        ];
        let stats = block("stats", &[block("1", &[block("bits", &bits)])]);
        let schema = vdf::parse_binary(&[block("9", &[stats]), vec![8]].concat(), None).unwrap();
        let times = block("AchievementTimes", &[number("0", 100), number("31", 200)]);
        let mine = block("1", &[number("data", i32::MIN | 1), times]);
        let mine = vdf::parse_binary(&[block("cache", &[mine]), vec![8]].concat(), None).unwrap();
        let read = read(&schema, &mine, "9");
        let names: Vec<_> = read
            .iter()
            .map(|a| (a.name.as_str(), a.is_earned))
            .collect();
        assert_eq!(names, [("B", true), ("A", true), ("C", false)]);
        assert_eq!(read[0].earned.unwrap().as_second(), 200);
        assert_eq!(read[0].picture, None);
        assert!(read[1].picture.as_ref().unwrap().ends_with("/apps/9/a.jpg"));
        assert!(read[2].picture.as_ref().unwrap().ends_with("/grey.jpg"));
        assert!(read[2].is_secret && read[2].about == "how");
    }
}
