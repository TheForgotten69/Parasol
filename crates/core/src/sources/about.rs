//! What a game's store says of it.

use crate::base::error::{Error, Result};
use crate::base::web;
use serde_json::Value;
use std::path::Path;
use std::time::{Duration, SystemTime};

const FRESH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

const NEWS_FRESH: Duration = Duration::from_secs(60 * 60);
const MOST_NEWS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    pub title: String,
    pub text: String,
    pub at: SystemTime,
    pub url: String,
    /// Where its first picture is.
    pub picture: Option<String>,
    /// Its makers call it notes on a patch.
    pub is_patch: bool,
}

/// What the game's own makers wrote on Steam, the newest first.
pub fn news(cache: &Path, app: &str) -> Result<Vec<News>> {
    let url = format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={app}\
         &count={MOST_NEWS}&feeds=steam_community_announcements"
    );
    let answer: Value = serde_json::from_str(&web::answer(cache, &url, NEWS_FRESH)?)
        .map_err(|e| Error::format(format!("Steam's news about {app}: {e}")))?;
    Ok(read_news(&answer))
}

fn read_news(answer: &Value) -> Vec<News> {
    let items = answer["appnews"]["newsitems"].as_array();
    let read = |item: &Value| {
        let url = item["url"]
            .as_str()
            .filter(|url| url.starts_with("https://"))?;
        Some(News {
            title: plain(item["title"].as_str()?),
            text: unmarked(item["contents"].as_str().unwrap_or_default()),
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(item["date"].as_u64()?),
            url: url.to_string(),
            picture: first_picture(item["contents"].as_str().unwrap_or_default()),
            is_patch: item["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|tag| tag == "patchnotes")),
        })
    };
    items.into_iter().flatten().filter_map(read).collect()
}

/// Where Steam keeps the pictures of its posts, which these name by this mark.
const PICTURES: &str = "{STEAM_CLAN_IMAGE}/";

fn first_picture(text: &str) -> Option<String> {
    let at = text.split_once(PICTURES)?.1;
    let is_plain = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '/' | '.');
    let path: String = at.chars().take_while(is_plain).collect();
    let is_picture = ["jpg", "jpeg", "png"].contains(&path.rsplit('.').next()?);
    (is_picture && !path.contains(".."))
        .then(|| format!("https://clan.akamai.steamstatic.com/images/{path}"))
}

/// The first words of a post, without its marks: `[b]`, `<br>`, pictures and addresses.
fn unmarked(text: &str) -> String {
    const MOST: usize = 320;
    let mut out = String::new();
    let mut inside = None;
    for c in text.chars() {
        match (inside, c) {
            (None, '[') => inside = Some(']'),
            (None, '<') => inside = Some('>'),
            (Some(end), c) if c == end => {
                inside = None;
                out.push(' ');
            }
            (Some(_), _) => {}
            (None, c) => out.push(c),
        }
    }
    let is_word = |word: &&str| !word.contains("{STEAM_") && !word.starts_with("http");
    let mut short = String::new();
    for word in plain(&out).split_whitespace().filter(is_word) {
        if short.len() + word.len() > MOST {
            break;
        }
        if !short.is_empty() && !word.starts_with(['.', ',', '!', '?', ':']) {
            short.push(' ');
        }
        short.push_str(word);
    }
    short
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub text: String,
    /// A label and what it holds, in the order to show them.
    pub facts: Vec<(&'static str, String)>,
    pub website: Option<String>,
    /// What its store's page is called, and where it is.
    pub store: Option<(&'static str, String)>,
}

impl About {
    pub fn of_steam(cache: &Path, app: &str) -> Result<Option<Self>> {
        let url = format!("https://store.steampowered.com/api/appdetails?appids={app}&l=english");
        let answer: Value = serde_json::from_str(&web::answer(cache, &url, FRESH)?)
            .map_err(|e| Error::format(format!("Steam's answer about {app}: {e}")))?;
        Ok(Self::read(&answer[app]).map(|about| Self {
            store: Some((
                "Steam page",
                format!("https://store.steampowered.com/app/{app}"),
            )),
            ..about
        }))
    }

    /// From what Heroic keeps of a game in one of its stores.
    pub fn of_heroic(told: &Value) -> Option<Self> {
        let text = |value: &Value| value.as_str().map(plain).filter(|text| !text.is_empty());
        let extra = &told["extra"];
        let genres = extra["genres"].as_array().map(|all| {
            let all: Vec<String> = all.iter().filter_map(text).collect();
            all.join(", ")
        });
        let facts = [
            ("Developer", text(&told["developer"])),
            ("Genres", genres.filter(|all| !all.is_empty())),
        ];
        let facts: Vec<_> = facts
            .into_iter()
            .filter_map(|(label, holds)| Some((label, holds?)))
            .collect();
        let about = &extra["about"];
        let words = text(&about["shortDescription"]).or_else(|| text(&about["description"]));
        let store = text(&extra["storeUrl"]).or_else(|| text(&told["store_url"]));
        let store = store.filter(|url| url.starts_with("https://"));
        (words.is_some() || !facts.is_empty()).then(|| Self {
            text: words.unwrap_or_default(),
            facts,
            website: None,
            store: store.map(|url| ("Store page", url)),
        })
    }

    /// None for an app that is no longer in the store.
    fn read(answer: &Value) -> Option<Self> {
        let data = answer["success"]
            .as_bool()
            .filter(|told| *told)
            .map(|_| &answer["data"])?;
        let text = |value: &Value| value.as_str().map(plain).filter(|text| !text.is_empty());
        let names = |list: &Value, key: Option<&str>| {
            let list = list.as_array()?.iter();
            let names: Vec<String> = list
                .filter_map(|one| text(key.map_or(one, |key| &one[key])))
                .collect();
            (!names.is_empty()).then(|| names.join(", "))
        };
        let score = data["metacritic"]["score"].as_u64();
        let facts = [
            ("Released", text(&data["release_date"]["date"])),
            ("Developer", names(&data["developers"], None)),
            ("Publisher", names(&data["publishers"], None)),
            ("Genres", names(&data["genres"], Some("description"))),
            ("Metacritic", score.map(|score| format!("{score} of 100"))),
        ];
        Some(Self {
            text: text(&data["short_description"]).unwrap_or_default(),
            facts: facts
                .into_iter()
                .filter_map(|(label, holds)| Some((label, holds?)))
                .collect(),
            website: text(&data["website"]).filter(|url| url.starts_with("http")),
            store: None,
        })
    }
}

/// The store writes HTML's marks for a few signs, and no tags in what is read here.
fn plain(text: &str) -> String {
    let marks = [
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ];
    let plain = marks.iter().fold(text.to_string(), |text, (mark, sign)| {
        text.replace(mark, sign)
    });
    plain.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_steam_tells_is_read_and_what_it_lacks_left_out() {
        let answer = json!({"success": true, "data": {
            "short_description": "Swords &amp; &quot;sand&quot;",
            "developers": ["One", "Two"],
            "genres": [{"id": "1", "description": "RPG"}],
            "release_date": {"date": "6 Dec, 2018"},
            "website": "javascript:x",
        }});
        let about = About::read(&answer).unwrap();
        assert_eq!(about.text, "Swords & \"sand\"");
        let facts = [
            ("Released", "6 Dec, 2018".to_string()),
            ("Developer", "One, Two".to_string()),
            ("Genres", "RPG".to_string()),
        ];
        assert_eq!(about.facts, facts);
        assert_eq!(about.website, None);
        assert_eq!(About::read(&json!({"success": false})), None);
    }

    #[test]
    fn what_heroic_keeps_of_a_game_is_read() {
        let told = json!({"developer": "One", "extra": {"genres": ["RPG", "Puzzle"],
            "storeUrl": "javascript:x",
            "about": {"description": "Long", "shortDescription": ""}}});
        let about = About::of_heroic(&told).unwrap();
        assert_eq!((about.text.as_str(), about.store), ("Long", None));
        assert_eq!(about.facts[1], ("Genres", "RPG, Puzzle".to_string()));
        assert_eq!(About::of_heroic(&Value::Null), None);
    }

    #[test]
    fn news_that_leads_nowhere_safe_is_left_out() {
        let item =
            |url: &str| json!({"title": "A &amp; B", "contents": "c", "date": 5, "url": url});
        let news =
            read_news(&json!({"appnews": {"newsitems": [item("https://a"), item("file:///etc")]}}));
        assert_eq!(news.len(), 1);
        assert_eq!(news[0].title, "A & B");
        assert!(read_news(&json!({})).is_empty());
    }

    #[test]
    fn a_post_is_told_in_plain_words_with_its_first_picture() {
        let text = "[img]{STEAM_CLAN_IMAGE}/12/ab.png[/img] [b]Hi[/b], see [url=https://x]this\n\
                    page[/url] &amp; <br>more";
        assert_eq!(unmarked(text), "Hi, see this page & more");
        let picture = first_picture(text).unwrap();
        assert_eq!(
            picture,
            "https://clan.akamai.steamstatic.com/images/12/ab.png"
        );
        assert_eq!(first_picture("{STEAM_CLAN_IMAGE}/../x.png"), None);
        assert_eq!(first_picture("none"), None);
    }
}
