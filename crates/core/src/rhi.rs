//! RHI's data files (GPL-3.0, github.com/RankFTW/RHI). Fields Parasol does not know are ignored,
//! so a new RHI version does not break an older Parasol.

use crate::Result;
use crate::base::feed::{Feed, Origin};
use crate::base::files::plain_name;
use crate::base::pe::Api;
use crate::sources::{addons, packs};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Where RHI keeps what it downloads, each thing under a tag of its own.
pub const REPOSITORY: &str = "RankFTW/rhi-repo";

const MANIFEST: Feed = Feed {
    name: "manifest-v2.json",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/manifest-v2.json",
    bundled: Some(include_str!("../assets/rhi/manifest-v2.json")),
    is_ours: false,
};
const DLSS: Feed = Feed {
    name: "dlss_manifest.json",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/dlss_manifest.json",
    bundled: Some(include_str!("../assets/rhi/dlss_manifest.json")),
    is_ours: false,
};

const PRESETS: Feed = Feed {
    name: "optiscaler_presets.json",
    url: "https://raw.githubusercontent.com/RankFTW/RHI/main/optiscaler_presets.json",
    bundled: Some(include_str!("../assets/rhi/optiscaler_presets.json")),
    is_ours: false,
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
    pub shader_packs: Named<packs::Change>,
    pub addon_packs: Named<addons::Rhi>,
    pub luma_name_overrides: Named<String>,
    pub dof_fix_force_games: Vec<String>,
    pub dof_fix_skip_games: Vec<String>,
    pub luma_requires_dg_voodoo: Vec<String>,
    /// The addresses of the versions RHI has tried.
    pub dg_voodoo_versions: Named<String>,
    /// The older versions of ReShade RHI offers, and the games that need one.
    #[serde(rename = "legacyReShadeAvailable")]
    pub reshades: Vec<String>,
    #[serde(rename = "legacyReShadeVersions")]
    pub reshade_of: Named<String>,
    /// Games that ban for another DXVK.
    pub dxvk_blacklist: Vec<String>,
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
pub struct Dlss {
    pub dlss: Vec<Download>,
    pub dlssd: Vec<Download>,
    pub dlssg: Vec<Download>,
    pub dlssnr: Vec<Download>,
    pub streamline: Vec<Download>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Download {
    pub version: String,
    pub url: String,
}

/// RHI's ready settings for OptiScaler. The second list is of those that need a newer RHI.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Presets {
    pub presets: Vec<Preset>,
    #[serde(rename = "presetsV2")]
    pub newer: Vec<Preset>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub deploy_streamline: bool,
    pub deploy_dlss_enabler: bool,
    /// Its settings, and whatever else RHI does for it.
    #[serde(flatten)]
    pub rest: Named<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct Data {
    pub manifest: Manifest,
    pub dlss: Dlss,
    pub presets: Presets,
    /// The oldest of them.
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
        let (dlss, b) = read(&DLSS, cache);
        let (presets, c) = read(&PRESETS, cache);
        Self {
            manifest,
            dlss,
            presets,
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
        match DLSS.refresh(cache) {
            Ok(read) => self.dlss = read,
            Err(e) => failed(e),
        }
        match PRESETS.refresh(cache) {
            Ok(read) => self.presets = read,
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
        assert!(data.dlss.dlss.iter().all(|d| d.url.starts_with("https://")));
        assert!(!data.manifest.game_notes.is_empty());
        assert!(!data.manifest.install_warnings.is_empty());
        assert_eq!(data.manifest.reshade_of["Max Payne 3"], "6.4.1");
        assert!(data.manifest.reshades.len() > 9 && !data.manifest.dxvk_blacklist.is_empty());
        assert!(
            data.presets
                .presets
                .iter()
                .any(|one| one.id == "RealDlssFg")
        );
    }

    #[test]
    fn names_are_matched_whatever_their_marks() {
        let entries = Named::from([("ACE COMBAT™7: SKIES UNKNOWN".to_string(), 7)]);
        assert_eq!(of_game(&entries, "Ace Combat 7: Skies Unknown"), Some(&7));
        assert_eq!(of_game(&entries, "Ace Combat 8"), None);
    }
}
