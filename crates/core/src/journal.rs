//! What was installed, updated and removed in each game, the newest first.

use crate::base::error::Result;
use crate::base::files;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MOST: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Installed,
    Updated,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub at: Timestamp,
    pub what: What,
    pub name: String,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

impl Change {
    /// What happened between two versions; nothing when they are the same.
    pub fn between(name: &str, from: Option<&String>, to: Option<&String>) -> Option<Self> {
        let what = match (from, to) {
            (None, Some(_)) => What::Installed,
            (Some(from), Some(to)) if from != to => What::Updated,
            (Some(_), None) => What::Removed,
            _ => return None,
        };
        Some(Self {
            at: Timestamp::now(),
            what,
            name: name.to_string(),
            from: from.cloned(),
            to: to.cloned(),
        })
    }
}

static WRITING: Mutex<()> = Mutex::new(());

fn at(data: &Path) -> PathBuf {
    data.join("changes.json")
}

fn all(data: &Path) -> Result<BTreeMap<String, Vec<Change>>> {
    Ok(files::read_json(&at(data))?.unwrap_or_default())
}

pub fn of(data: &Path, id: &str) -> Result<Vec<Change>> {
    Ok(all(data)?.remove(id).unwrap_or_default())
}

pub fn add(data: &Path, id: &str, change: Change) -> Result<()> {
    let _one = WRITING.lock();
    let mut all = all(data)?;
    let of_game = all.entry(id.to_string()).or_default();
    of_game.insert(0, change);
    of_game.truncate(MOST);
    files::write_json(&at(data), &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_told_apart_and_kept_the_newest_first() {
        let data = tempfile::tempdir().unwrap();
        let (one, two) = ("1".to_string(), "2".to_string());
        let steps = [
            (None, Some(&one)),
            (Some(&one), Some(&two)),
            (Some(&two), Some(&two)),
            (Some(&two), None),
        ];
        for (from, to) in steps {
            if let Some(change) = Change::between("ReShade", from, to) {
                add(data.path(), "a", change).unwrap();
            }
        }
        let read = of(data.path(), "a").unwrap();
        let what: Vec<_> = read.iter().map(|change| change.what).collect();
        assert_eq!(what, [What::Removed, What::Updated, What::Installed]);
        assert!(of(data.path(), "b").unwrap().is_empty());
    }
}
