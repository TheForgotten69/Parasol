//! When a game was played. Steam writes each start and end in a log it empties now and then, so
//! what was read there is kept.

use super::Played;
use crate::base::error::Result;
use crate::base::files;
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Shorter ones are starts that failed.
const SHORTEST: i64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Session {
    pub start: Timestamp,
    pub end: Timestamp,
}

impl Session {
    pub fn seconds(&self) -> i64 {
        self.end.as_second() - self.start.as_second()
    }
}

/// Steam says nothing of a game's end when it is itself stopped. A game that starts a program
/// after this long was started again.
const LONGEST_SILENCE: i64 = 12 * 60 * 60;

/// By the game's id.
type Kept = BTreeMap<String, BTreeSet<Session>>;

/// The file is read, added to and written: one at a time.
static WRITING: Mutex<()> = Mutex::new(());

fn kept_at(data: &Path) -> PathBuf {
    data.join("sessions.json")
}

/// Adds `new` to what is kept of a game, and gives it all, the oldest first.
pub fn keep(data: &Path, id: &str, new: Vec<Session>) -> Result<Vec<Session>> {
    let _one = WRITING.lock();
    let mut kept: Kept = files::read_json(&kept_at(data))?.unwrap_or_default();
    let mut of_game = kept.remove(id).unwrap_or_default();
    let before = of_game.len();
    let new = new.into_iter().filter(|one| one.seconds() >= SHORTEST);
    of_game.extend(new);
    let all = of_game.iter().copied().collect();
    if of_game.len() > before {
        kept.insert(id.to_string(), of_game);
        files::write_json(&kept_at(data), &kept)?;
    }
    Ok(all)
}

/// What the sessions kept of each game come to, by its id.
pub fn played(data: &Path) -> BTreeMap<String, Played> {
    const TWO_WEEKS: i64 = 14 * 24 * 60 * 60;
    let kept: Kept = files::read_json(&kept_at(data))
        .ok()
        .flatten()
        .unwrap_or_default();
    let now = Timestamp::now().as_second();
    let minutes = |of: &BTreeSet<Session>, since: i64| {
        let of = of.iter().filter(|one| one.end.as_second() >= since);
        of.map(Session::seconds).sum::<i64>().unsigned_abs() / 60
    };
    let of_game = |(id, all): (String, BTreeSet<Session>)| {
        let played = Played {
            last: all
                .iter()
                .map(|one| one.end)
                .max()
                .and_then(|at| at.try_into().ok()),
            minutes: minutes(&all, i64::MIN),
            lately: minutes(&all, now - TWO_WEEKS),
        };
        (id, played)
    };
    kept.into_iter().map(of_game).collect()
}

/// The ended ones of an app in Steam's log, whose times are this computer's.
pub fn in_steams_log(root: &Path, app: &str) -> Vec<Session> {
    let log = std::fs::read(root.join("logs/gameprocess_log.txt")).unwrap_or_default();
    read(&String::from_utf8_lossy(&log), app, &TimeZone::system())
}

fn read(log: &str, app: &str, zone: &TimeZone) -> Vec<Session> {
    let (starts, ends) = (
        format!("AppID {app} adding PID "),
        format!("Remove {app} from running list"),
    );
    let mut out = Vec::new();
    let mut open: Option<Session> = None;
    for line in log.lines() {
        let Some((at, told)) = line.strip_prefix('[').and_then(|l| l.split_once("] ")) else {
            continue;
        };
        let is_start = told.starts_with(&starts);
        if !is_start && told.trim_end() != ends {
            continue;
        }
        let at = DateTime::strptime("%Y-%m-%d %H:%M:%S", at).ok();
        let Some(at) = at.and_then(|at| zone.to_timestamp(at).ok()) else {
            continue;
        };
        let silence = |one: &Session| at.as_second() - one.end.as_second();
        out.extend(open.take_if(|one| silence(one) > LONGEST_SILENCE));
        let start = open.map_or(at, |one| one.start);
        match is_start {
            true => open = Some(Session { start, end: at }),
            false => out.extend(open.take().map(|_| Session { start, end: at })),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_from_the_first_process_to_the_last() {
        let log = "[2026-01-01 10:00:00] Remove 5 from running list\n\
                   [2026-01-02 10:00:00] AppID 5 adding PID 1 as a tracked process\n\
                   [2026-01-02 10:00:09] AppID 55 adding PID 7 as a tracked process\n\
                   [2026-01-02 10:00:10] AppID 5 adding PID 2 as a tracked process\n\
                   [2026-01-02 11:30:00] Remove 5 from running list\n\
                   nonsense\n\
                   [2026-01-02 12:00:00] AppID 5 adding PID 4 as a tracked process\n\
                   [2026-01-02 12:05:00] AppID 5 adding PID 5 as a tracked process\n\
                   [2026-01-03 10:00:00] AppID 5 adding PID 3 as a tracked process\n";
        let read = read(log, "5", &TimeZone::UTC);
        assert_eq!(read.len(), 2);
        assert_eq!(read[1].seconds(), 5 * 60);
        assert_eq!(read[0].seconds(), 90 * 60);
        assert_eq!(read[0].start.to_string(), "2026-01-02T10:00:00Z");
    }

    #[test]
    fn what_was_read_is_kept_once_and_failed_starts_are_not() {
        let home = tempfile::tempdir().unwrap();
        let at = |s: i64| Timestamp::from_second(s).unwrap();
        let one = |start, end| Session {
            start: at(start),
            end: at(end),
        };
        let first = keep(home.path(), "a", vec![one(500, 900), one(0, 5)]).unwrap();
        assert_eq!(first, [one(500, 900)]);
        let all = keep(home.path(), "a", vec![one(100, 200), one(500, 900)]).unwrap();
        assert_eq!(all, [one(100, 200), one(500, 900)]);
        let played = played(home.path())["a"];
        assert_eq!((played.minutes, played.lately), (8, 0));
        assert_eq!(played.last, at(900).try_into().ok());
        assert!(keep(home.path(), "b", Vec::new()).unwrap().is_empty());
        assert_eq!(keep(home.path(), "a", Vec::new()).unwrap().len(), 2);
    }
}
