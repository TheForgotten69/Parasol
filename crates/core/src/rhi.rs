//! RHI's data files (GPL-3.0, github.com/RankFTW/RHI). Fields Parasol does not know are ignored,
//! so a new RHI version does not break an older Parasol.

use crate::Result;
use crate::base::feed::{Feed, Origin};
use crate::base::files::plain_name;
use crate::base::pe::Api;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

const MANIFEST: Feed = Feed {
    name: "manifest-v2.json",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/manifest-v2.json",
    bundled: Some(include_str!("../assets/rhi/manifest-v2.json")),
};
const PRESETS: Feed = Feed {
    name: "optiscaler_presets.json",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/optiscaler_presets.json",
    bundled: Some(include_str!("../assets/rhi/optiscaler_presets.json")),
};
const DLSS: Feed = Feed {
    name: "dlss_manifest.json",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/dlss_manifest.json",
    bundled: Some(include_str!("../assets/rhi/dlss_manifest.json")),
};

type Named<T> = BTreeMap<String, T>;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Manifest {
    pub blacklist: Vec<String>,
    pub blacklist_prefixes: Vec<String>,
    pub wiki_unlinks: Vec<String>,
    pub wiki_name_overrides: Named<String>,
    pub install_path_overrides: Named<String>,
    pub launch_exe_overrides: Named<String>,
    pub graphics_api_overrides: Named<String>,
    pub snapshot_overrides: Named<String>,
    pub dll_name_overrides: Named<Named<String>>,
    pub install_warnings: Named<Named<String>>,
    pub force_external_only: Named<External>,
    pub game_notes: Named<Note>,
    pub component_urls: Named<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct External {
    pub url: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Note {
    pub notes: Option<String>,
    pub notes_url: Option<String>,
}

/// The entry of a game, whose name a store may write otherwise than RHI does.
pub fn of_game<'a, T>(entries: &'a Named<T>, game: &str) -> Option<&'a T> {
    entries.get(game).or_else(|| {
        let game = plain_name(game);
        entries
            .iter()
            .find(|(name, _)| plain_name(name) == game)
            .map(|(_, entry)| entry)
    })
}

impl Manifest {
    pub fn hides(&self, game: &str) -> bool {
        let plain = plain_name(game);
        self.blacklist.iter().any(|name| plain_name(name) == plain)
            || self.blacklist_prefixes.iter().any(|p| game.starts_with(p))
    }

    pub fn api(&self, game: &str) -> Option<Api> {
        Api::from_manifest(of_game(&self.graphics_api_overrides, game)?)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Presets {
    pub presets: Vec<Preset>,
}

/// OptiScaler settings RHI's author found to work together.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub fg_input: Option<String>,
    pub fg_output: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Dlss {
    pub dlss: Vec<Download>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Download {
    pub version: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct Data {
    pub manifest: Manifest,
    pub presets: Presets,
    pub dlss: Dlss,
    /// The oldest of the three.
    pub origin: Origin,
}

impl Data {
    /// Without the network.
    pub fn load(cache: &Path) -> Self {
        fn read<T: Default + serde::de::DeserializeOwned>(
            feed: &Feed,
            cache: &Path,
        ) -> (T, Origin) {
            feed.load(cache).unwrap_or((T::default(), Origin::Bundled))
        }
        let (manifest, a) = read(&MANIFEST, cache);
        let (presets, b) = read(&PRESETS, cache);
        let (dlss, c) = read(&DLSS, cache);
        Self {
            manifest,
            presets,
            dlss,
            origin: a.min(b).min(c),
        }
    }

    /// Each file is taken on its own: one that fails keeps what was loaded, and is reported.
    pub fn refresh(&mut self, cache: &Path) -> Result<()> {
        let mut problem = None;
        let mut failed = |e| {
            problem.get_or_insert(e);
        };
        match MANIFEST.refresh(cache) {
            Ok(read) => self.manifest = read,
            Err(e) => failed(e),
        }
        match PRESETS.refresh(cache) {
            Ok(read) => self.presets = read,
            Err(e) => failed(e),
        }
        match DLSS.refresh(cache) {
            Ok(read) => self.dlss = read,
            Err(e) => failed(e),
        }
        match problem {
            Some(problem) => Err(problem),
            None => {
                self.origin = Origin::Fetched;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_files_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let data = Data::load(dir.path());
        assert_eq!(data.origin, Origin::Bundled);
        assert_eq!(
            data.manifest.api("Red Dead Redemption 2"),
            Some(Api::Vulkan)
        );
        assert!(data.manifest.hides("3DMark"));
        assert!(!data.manifest.hides("Kenshi"));
        assert!(!data.presets.presets.is_empty());
        assert!(data.dlss.dlss.iter().all(|d| d.url.starts_with("https://")));
        assert!(!data.manifest.game_notes.is_empty());
        assert!(!data.manifest.install_warnings.is_empty());
    }

    #[test]
    fn names_are_matched_whatever_their_marks() {
        let entries = Named::from([("ACE COMBAT™7: SKIES UNKNOWN".to_string(), 7)]);
        assert_eq!(of_game(&entries, "Ace Combat 7: Skies Unknown"), Some(&7));
        assert_eq!(of_game(&entries, "Ace Combat 8"), None);
    }
}
