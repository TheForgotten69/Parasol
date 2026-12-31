//! Newer versions of the DLSS and Streamline DLLs a game ships, put where it keeps its own.

use super::folder::Folder;
use super::{Component, Package, Payload, Rule};
use crate::base::archive;
use crate::base::error::{Error, Result};
use crate::base::pe::{self, Arch};
use crate::base::version::numbers;
use crate::rhi::{Dlss, Download};
use crate::sources::sums::Downloads;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Upscaling,
    RayReconstruction,
    FrameGeneration,
    NeuralRendering,
    Streamline,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Upscaling,
        Kind::RayReconstruction,
        Kind::FrameGeneration,
        Kind::NeuralRendering,
        Kind::Streamline,
    ];

    /// As in RHI's list.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Upscaling => "dlss",
            Kind::RayReconstruction => "dlssd",
            Kind::FrameGeneration => "dlssg",
            Kind::NeuralRendering => "dlssnr",
            Kind::Streamline => "streamline",
        }
    }

    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Upscaling => "DLSS upscaling",
            Kind::RayReconstruction => "DLSS ray reconstruction",
            Kind::FrameGeneration => "DLSS frame generation",
            Kind::NeuralRendering => "DLSS neural rendering",
            Kind::Streamline => "Streamline",
        }
    }

    fn of_file(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "nvngx_dlss.dll" => Kind::Upscaling,
            "nvngx_dlssd.dll" => Kind::RayReconstruction,
            "nvngx_dlssg.dll" => Kind::FrameGeneration,
            "nvngx_dlssnr.dll" => Kind::NeuralRendering,
            _ if name.starts_with("sl.") && name.ends_with(".dll") => Kind::Streamline,
            _ => return None,
        })
    }

    pub fn versions(self, list: &Dlss) -> &[Download] {
        match self {
            Kind::Upscaling => &list.dlss,
            Kind::RayReconstruction => &list.dlssd,
            Kind::FrameGeneration => &list.dlssg,
            Kind::NeuralRendering => &list.dlssnr,
            Kind::Streamline => &list.streamline,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    /// From the game's root, with forward slashes. A game may have a file in several places.
    pub files: Vec<String>,
    /// The newest among them.
    pub version: Option<String>,
}

/// The DLLs a game has, its own or swapped. Those that came with what is installed are not among
/// them: they go when it does.
pub fn find(root: &Path) -> Vec<Found> {
    const DEEPEST: usize = 8;
    let mut by_kind: BTreeMap<Kind, Vec<PathBuf>> = BTreeMap::new();
    let mut brought = BTreeSet::new();
    let mut left = vec![(root.to_path_buf(), 0)];
    while let Some((at, depth)) = left.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if kind.is_dir() && name.eq_ignore_ascii_case(".parasol") {
                brought.extend(Folder::of_game(&at).paths().unwrap_or_default());
            } else if kind.is_dir() && depth < DEEPEST {
                left.push((entry.path(), depth + 1));
            } else if kind.is_file()
                && let Some(kind) = Kind::of_file(&name.to_string_lossy())
            {
                by_kind.entry(kind).or_default().push(entry.path());
            }
        }
    }
    for swapped in folder(root).paths().unwrap_or_default() {
        brought.remove(&swapped);
    }
    by_kind
        .into_iter()
        .filter_map(|(kind, mut paths)| {
            paths.retain(|path| !brought.contains(path));
            (!paths.is_empty()).then_some((kind, paths))
        })
        .map(|(kind, mut paths)| {
            paths.sort();
            let versions = paths.iter().filter_map(|path| pe::version(path));
            Found {
                kind,
                version: versions.max_by_key(|version| numbers(version)),
                files: paths
                    .iter()
                    .filter_map(|path| path.strip_prefix(root).ok())
                    .map(|path| path.to_string_lossy().replace('\\', "/"))
                    .collect(),
            }
        })
        .collect()
}

/// Streamline 1 and 2 are called in different ways, so a game takes its own only.
pub fn fits(kind: Kind, version: &str, now: Option<&str>) -> bool {
    let major = |version: &str| numbers(version).first().copied();
    kind != Kind::Streamline || now.is_some_and(|now| major(now) == major(version))
}

/// Beside `.parasol`: these files are below the game's root, and the others beside its program.
pub fn folder(root: &Path) -> Folder {
    Folder::with_records(root, &root.join(".parasol-dlss"))
}

pub fn swap(from: Downloads, root: &Path, found: &Found, to: &Download) -> Result<()> {
    if !fits(found.kind, &to.version, found.version.as_deref()) {
        return Err(Error::refused(format!(
            "Streamline {} for this game cannot be replaced with {}",
            found.version.as_deref().unwrap_or_default(),
            to.version
        )));
    }
    let bytes = from.file(&to.url)?;
    let dlls = archive::zip(&bytes, |name| name.to_ascii_lowercase().ends_with(".dll"))?;
    put(root, found, &to.version, &dlls)
}

fn put(root: &Path, found: &Found, version: &str, dlls: &[archive::Entry]) -> Result<()> {
    let file = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let mut files = Vec::new();
    for path in &found.files {
        let name = file(path);
        let new = dlls
            .iter()
            .find(|(n, _)| file(n).eq_ignore_ascii_case(&name));
        // A Streamline of today may have dropped a plugin that the game's has.
        let Some((_, contents)) = new else {
            continue;
        };
        if pe::arch(contents) != Some(Arch::X64) {
            return Err(Error::format(format!("{name} is not a Windows library")));
        }
        files.push(Payload::new(path, contents.clone(), Rule::Swapped));
    }
    if files.is_empty() {
        return Err(Error::format(format!(
            "The download contains none of the {} files for this game",
            found.kind.name()
        )));
    }
    let package = Package {
        version: version.into(),
        files,
    };
    folder(root).install(&Component::Dlss(found.kind), &package, true, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::files;
    use crate::base::pe::tests::versioned;

    #[test]
    fn what_a_mod_brought_is_not_the_games() {
        let game = tempfile::tempdir().unwrap();
        let program = game.path().join("bin");
        files::write(&program.join("nvngx_dlss.dll"), &versioned([2, 3, 1, 0])).unwrap();
        let brought = Payload::new("sl.common.dll", versioned([2, 7, 0, 0]), Rule::Owned);
        let package = Package {
            version: "1".into(),
            files: vec![brought],
        };
        Folder::of_game(&program)
            .install(&Component::OptiScaler, &package, false, None)
            .unwrap();
        let found = find(game.path());
        let kinds: Vec<_> = found.iter().map(|one| one.kind).collect();
        assert_eq!(kinds, [Kind::Upscaling]);
    }

    #[test]
    fn a_games_dlls_are_swapped_and_put_back() {
        let game = tempfile::tempdir().unwrap();
        let at = game.path().join("Engine/Plugins/nvngx_dlss.dll");
        let old = versioned([2, 3, 1, 0]);
        files::write(&at, &old).unwrap();
        files::write(&game.path().join("sl.common.dll"), &versioned([1, 5, 0, 0])).unwrap();
        let found = find(game.path());
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].files, ["Engine/Plugins/nvngx_dlss.dll"]);
        assert_eq!(found[0].version.as_deref(), Some("2.3.1"));
        assert!(!fits(
            Kind::Streamline,
            "2.14.16.0",
            found[1].version.as_deref()
        ));

        let new = |parts| vec![("x/nvngx_dlss.dll".to_string(), versioned(parts))];
        put(game.path(), &found[0], "310.9", &new([310, 9, 0, 0])).unwrap();
        put(game.path(), &found[0], "310.9.16", &new([310, 9, 16, 0])).unwrap();
        assert_eq!(find(game.path())[0].version.as_deref(), Some("310.9.16"));
        let dlss = Component::Dlss(Kind::Upscaling);
        folder(game.path()).remove(&dlss).unwrap();
        assert_eq!(files::read(&at).unwrap(), old);
        assert!(!game.path().join(".parasol-dlss").exists());

        // The game's own update wins over what was swapped in, and is what comes back.
        put(game.path(), &found[0], "310.9", &new([310, 9, 0, 0])).unwrap();
        let updated = versioned([310, 20, 0, 0]);
        files::write(&at, &updated).unwrap();
        put(game.path(), &found[0], "310.30", &new([310, 30, 0, 0])).unwrap();
        folder(game.path()).remove(&dlss).unwrap();
        assert_eq!(files::read(&at).unwrap(), updated);
        put(game.path(), &found[0], "310.30", &new([310, 30, 0, 0])).unwrap();
        files::write(&at, &old).unwrap();
        folder(game.path()).remove(&dlss).unwrap();
        assert_eq!(files::read(&at).unwrap(), old);
    }
}
