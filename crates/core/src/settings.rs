use crate::Result;
use crate::base::files;
use crate::base::pe::Api;
use crate::games::Kind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What the user decided about a game over what was detected, by the game's id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api: Option<Api>,
    /// The name of the native ReShade's configuration for this game (`RESHADE_PROFILE`); empty
    /// for the one it gives the game itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Whether the native ReShade is switched on for a program Parasol itself starts.
    pub native_reshade: bool,
    /// The DLLs Parasol put in the launch options, which it may take out again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added_dlls: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Added {
    pub name: String,
    pub executable: PathBuf,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub games: BTreeMap<String, Choice>,
    pub added: Vec<Added>,
    /// The shader packs a game starts with; none for RHI's choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packs: Option<Vec<String>>,
}

impl Settings {
    fn at(config: &Path) -> PathBuf {
        config.join("settings.json")
    }

    /// A damaged file is an error rather than empty settings, which the next save would keep.
    pub fn load(config: &Path) -> Result<Self> {
        Ok(files::read_json(&Self::at(config))?.unwrap_or_default())
    }

    pub fn save(&self, config: &Path) -> Result<()> {
        files::write_json(&Self::at(config), self)
    }

    pub fn of(&self, id: &str) -> Choice {
        self.games.get(id).cloned().unwrap_or_default()
    }

    pub fn change(&mut self, id: &str, change: impl FnOnce(&mut Choice)) {
        let mut choice = self.of(id);
        change(&mut choice);
        match choice == Choice::default() {
            true => self.games.remove(id),
            false => self.games.insert(id.to_string(), choice),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_kept_and_a_cleared_one_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(dir.path()).unwrap();
        settings.change("steam:1", |c| c.api = Some(Api::Dx11));
        settings.save(dir.path()).unwrap();
        let mut again = Settings::load(dir.path()).unwrap();
        assert_eq!(again.of("steam:1").api, Some(Api::Dx11));
        again.change("steam:1", |c| c.api = None);
        assert!(again.games.is_empty());
    }

    #[test]
    fn a_damaged_file_is_not_taken_for_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(Settings::at(dir.path()), "{").unwrap();
        assert!(Settings::load(dir.path()).is_err());
    }
}
