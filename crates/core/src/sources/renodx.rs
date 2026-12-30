//! Which RenoDX mod a game has, from the lists RHI's author keeps.

use crate::Result;
use crate::base::feed::Feed;
use crate::base::files::plain_name;
use crate::base::pe::Arch;
use crate::parasol::Listed;
use crate::rhi::{Manifest, of_game};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::path::Path;

macro_rules! list {
    ($name:literal) => {
        Feed {
            name: $name,
            url: concat!(
                "https://raw.githubusercontent.com/RankFTW/rhi-repo/main/database/",
                $name
            ),
            bundled: None,
            is_ours: false,
        }
    };
}

const NAMED: Feed = list!("RenoDXdb.json");
const UNREAL: Feed = list!("RenoDXdb-unreal.json");
const UNITY: Feed = list!("RenoDXdb-unity.json");

const FOR_UNREAL: &str =
    "https://github.com/clshortfuse/renodx/releases/download/snapshot/renodx-unrealengine.addon64";
const FOR_UNITY_64: &str = "https://notvoosh.github.io/renodx/renodx-unityengine.addon64";
const FOR_UNITY_32: &str = "https://notvoosh.github.io/renodx/renodx-unityengine.addon32";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Named {
    name: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    snapshot_url: Option<String>,
    #[serde(default)]
    snapshot_url32: Option<String>,
    #[serde(default)]
    nexus_url: Option<String>,
    #[serde(default)]
    discord_url: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

/// A game one of the mods for a whole engine was tried with.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Tried {
    name: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    comments: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    named: Vec<Named>,
    unreal: Vec<Tried>,
    unity: Vec<Tried>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mod {
    pub name: String,
    pub author: Option<String>,
    pub in_progress: bool,
    /// None when its author gives it out elsewhere.
    pub download: Option<String>,
    pub page: Option<String>,
    pub notes: Option<String>,
}

impl Catalogue {
    pub fn load(cache: &Path) -> Self {
        fn kept<T: DeserializeOwned>(feed: &Feed, cache: &Path) -> Vec<T> {
            feed.load(cache).map(|(list, _)| list).unwrap_or_default()
        }
        Self {
            named: kept(&NAMED, cache),
            unreal: kept(&UNREAL, cache),
            unity: kept(&UNITY, cache),
        }
    }

    pub fn refresh(&mut self, cache: &Path) -> Result<()> {
        let (named, unreal, unity) = (
            NAMED.refresh(cache),
            UNREAL.refresh(cache),
            UNITY.refresh(cache),
        );
        let mut problem = None;
        fn take<T>(into: &mut T, read: Result<T>, problem: &mut Option<crate::Error>) {
            match read {
                Ok(read) => *into = read,
                Err(e) => {
                    problem.get_or_insert(e);
                }
            }
        }
        take(&mut self.named, named, &mut problem);
        take(&mut self.unreal, unreal, &mut problem);
        take(&mut self.unity, unity, &mut problem);
        problem.map_or(Ok(()), Err)
    }

    pub fn listed(&self) -> Vec<Listed> {
        let named = self.named.iter().map(|one| Listed {
            game: one.name.clone(),
            by: "RenoDX",
            author: one.author.clone(),
            in_progress: is_in_progress(one.status.as_deref()),
            page: one.nexus_url.clone().or_else(|| one.discord_url.clone()),
        });
        let tried = |list: &'_ [Tried], by| {
            let of = move |one: &Tried| Listed {
                game: one.name.clone(),
                by,
                author: None,
                in_progress: is_in_progress(one.status.as_deref()),
                page: None,
            };
            list.iter().map(of).collect::<Vec<_>>()
        };
        named
            .chain(tried(&self.unreal, "RenoDX for Unreal Engine"))
            .chain(tried(&self.unity, "RenoDX for Unity"))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.named.is_empty() && self.unreal.is_empty() && self.unity.is_empty()
    }

    /// `engine` is what the game was made with, as its files tell: RHI gives a mod for all of an
    /// engine's games to those no list names.
    pub fn of(
        &self,
        game: &str,
        arch: Option<Arch>,
        engine: Option<&str>,
        manifest: &Manifest,
    ) -> Option<Mod> {
        let plain = plain_name(game);
        let is_unlinked = manifest.wiki_unlinks.iter().any(|n| plain_name(n) == plain);
        let general = || engine.and_then(|engine| general(engine, arch, manifest));
        let mut found = self
            .named(game, arch, manifest)
            .or_else(|| self.for_engine(&plain, arch, manifest))
            .or_else(|| general().filter(|_| !is_unlinked));
        // One that is listed and leads nowhere has its engine's.
        if let Some(found) = &mut found
            && found.download.is_none()
            && found.page.is_none()
            && let Some(general) = general()
        {
            (found.download, found.author) = (general.download, general.author);
        }
        if let Some(url) = of_game(&manifest.snapshot_overrides, game) {
            found
                .get_or_insert_with(|| Mod {
                    name: game.to_string(),
                    author: None,
                    in_progress: false,
                    download: None,
                    page: None,
                    notes: None,
                })
                .download = Some(url.clone());
        }
        if let (Some(found), Some(elsewhere)) =
            (&mut found, of_game(&manifest.force_external_only, game))
        {
            found.download = None;
            found.page = Some(elsewhere.url.clone());
        }
        found
    }

    fn named(&self, game: &str, arch: Option<Arch>, manifest: &Manifest) -> Option<Mod> {
        let plain = plain_name(game);
        let unlinked = manifest.wiki_unlinks.iter().any(|n| plain_name(n) == plain);
        if unlinked {
            return None;
        }
        let listed = of_game(&manifest.wiki_name_overrides, game).map_or(plain, |n| plain_name(n));
        let found = self.named.iter().find(|m| plain_name(&m.name) == listed)?;
        // One link may be either: some games have a 32-bit build alone.
        let fits = |url: &&String| match arch {
            Some(Arch::X86) => url.ends_with(".addon32"),
            _ => url.ends_with(".addon64"),
        };
        Some(Mod {
            name: found.name.clone(),
            author: found.author.clone(),
            in_progress: is_in_progress(found.status.as_deref()),
            download: [&found.snapshot_url, &found.snapshot_url32]
                .into_iter()
                .flatten()
                .find(fits)
                .cloned(),
            page: found
                .nexus_url
                .clone()
                .or_else(|| found.discord_url.clone()),
            notes: found.notes.clone(),
        })
    }

    fn for_engine(&self, plain: &str, arch: Option<Arch>, manifest: &Manifest) -> Option<Mod> {
        let tried = |list: &[Tried]| list.iter().find(|t| plain_name(&t.name) == plain).cloned();
        let (game, engine) = match tried(&self.unreal) {
            Some(game) => (game, UNREAL_ENGINE),
            None => (tried(&self.unity)?, UNITY_ENGINE),
        };
        let found = general(engine, arch, manifest).unwrap_or_else(|| Mod {
            name: format!("RenoDX for {engine}"),
            author: None,
            in_progress: false,
            download: None,
            page: None,
            notes: None,
        });
        Some(Mod {
            in_progress: is_in_progress(game.status.as_deref()),
            notes: game.comments,
            ..found
        })
    }
}

const UNREAL_ENGINE: &str = "Unreal Engine";
const UNITY_ENGINE: &str = "Unity";

/// The mod for every game of an engine; none where it has none for this kind of game.
fn general(engine: &str, arch: Option<Arch>, manifest: &Manifest) -> Option<Mod> {
    let is_32 = arch == Some(Arch::X86);
    let set = |key: &str, usual: &str| {
        let set = manifest.component_urls.get(key).cloned();
        set.unwrap_or_else(|| usual.to_string())
    };
    let (engine, author, download) = if engine.starts_with(UNREAL_ENGINE) && !is_32 {
        (UNREAL_ENGINE, "ShortFuse", FOR_UNREAL.to_string())
    } else if engine.starts_with(UNITY_ENGINE) {
        let download = match is_32 {
            true => set("unity32", FOR_UNITY_32),
            false => set("unity64", FOR_UNITY_64),
        };
        (UNITY_ENGINE, "Voosh", download)
    } else {
        return None;
    };
    Some(Mod {
        name: format!("RenoDX for {engine}"),
        author: Some(author.into()),
        in_progress: false,
        download: Some(download),
        page: None,
        notes: None,
    })
}

fn is_in_progress(status: Option<&str>) -> bool {
    status.is_some_and(|s| !s.eq_ignore_ascii_case("done"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalogue() -> Catalogue {
        Catalogue {
            named: serde_json::from_str(
                r#"[{"name": "Some Game", "status": "WIP", "author": "A",
                    "snapshotUrl": "https://x.y/renodx-a.addon64",
                    "snapshotUrl32": "https://x.y/renodx-a.addon32", "new": 1},
                   {"name": "On Nexus", "status": "Done", "nexusUrl": "https://nexus"}]"#,
            )
            .unwrap(),
            unreal: serde_json::from_str(r#"[{"Name": "Unreal Game", "Status": "Done"}]"#).unwrap(),
            unity: serde_json::from_str(r#"[{"Name": "Unity Game", "Comments": "c"}]"#).unwrap(),
        }
    }

    fn download(game: &str, arch: Arch, manifest: &Manifest) -> Option<String> {
        catalogue().of(game, Some(arch), None, manifest)?.download
    }

    #[test]
    fn a_game_gets_its_own_mod_or_its_engines() {
        let none = Manifest::default();
        let own = catalogue().of("SOME GAME™", None, None, &none).unwrap();
        assert!(own.in_progress);
        assert_eq!(own.author.as_deref(), Some("A"));
        assert_eq!(
            download("Some Game", Arch::X86, &none).as_deref(),
            Some("https://x.y/renodx-a.addon32")
        );
        assert_eq!(
            download("Unreal Game", Arch::X64, &none).as_deref(),
            Some(FOR_UNREAL)
        );
        assert_eq!(download("Unreal Game", Arch::X86, &none), None);
        assert_eq!(
            download("Unity Game", Arch::X86, &none).as_deref(),
            Some(FOR_UNITY_32)
        );
        let elsewhere = catalogue().of("On Nexus", None, None, &none).unwrap();
        assert_eq!(
            (elsewhere.download, elsewhere.page),
            (None, Some("https://nexus".into()))
        );
        assert_eq!(catalogue().of("Another", None, None, &none), None);
        let of = |engine, arch| catalogue().of("Another", Some(arch), Some(engine), &none);
        let general = of("Unreal Engine 5.3.2", Arch::X64).unwrap();
        assert_eq!(general.download.as_deref(), Some(FOR_UNREAL));
        assert_eq!(general.author.as_deref(), Some("ShortFuse"));
        assert_eq!(of("Unreal Engine", Arch::X86), None);
        assert!(of("Unity 2022.3", Arch::X86).is_some());
        assert_eq!(of("Godot", Arch::X64), None);
    }

    #[test]
    fn the_manifest_has_the_last_word() {
        let manifest: Manifest = serde_json::from_str(
            r#"{"wikiNameOverrides": {"Short": "Some Game"}, "wikiUnlinks": ["Some Game"],
                "snapshotOverrides": {"Other": "https://x.y/renodx-o.addon64"},
                "forceExternalOnly": {"Short": {"url": "https://e", "label": "l"}}}"#,
        )
        .unwrap();
        assert_eq!(
            catalogue().of("Some Game", None, Some("Unity 6"), &manifest),
            None
        );
        let short = catalogue().of("Short", None, None, &manifest).unwrap();
        assert_eq!(
            (short.download, short.page),
            (None, Some("https://e".into()))
        );
        assert_eq!(
            download("Other", Arch::X64, &manifest).as_deref(),
            Some("https://x.y/renodx-o.addon64")
        );
    }
}
