//! What a game was made with, told by the files such games have.

use super::Game;
use crate::base::pe;
use std::path::{Path, PathBuf};

fn entries(folder: &Path) -> Vec<(String, PathBuf)> {
    let read = std::fs::read_dir(folder).into_iter().flatten().flatten();
    read.map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path()))
        .collect()
}

/// Its name, and its version where the files tell.
pub fn of(game: &Game) -> Option<String> {
    if game.rom.is_some() {
        return None;
    }
    let folder = game.folder().unwrap_or(&game.root);
    let mut near = entries(folder);
    if folder != game.root {
        near.extend(entries(&game.root));
    }
    let has = |name: &str| near.iter().any(|(one, _)| one == name);
    let ends = |ending: &str| near.iter().any(|(one, _)| one.ends_with(ending));
    if let Some((_, data)) = near
        .iter()
        .find(|(name, path)| name.ends_with("_data") && path.is_dir())
        && let Some(version) = unity(data)
    {
        return Some(format!("Unity {version}"));
    }
    if has("unityplayer.dll") || has("unityplayer.so") {
        return Some("Unity".into());
    }
    let is_unreal = has("engine") && game.root.join("Engine/Binaries").is_dir()
        || folder.ends_with("Binaries/Win64")
        || folder.ends_with("Binaries/WinGDK");
    if is_unreal {
        // The game's own number is there as often as the engine's.
        let version = game.executable.as_deref().and_then(pe::version);
        let version = version.filter(|v| v.starts_with("4.") || v.starts_with("5."));
        return Some(match version {
            Some(version) => {
                let short: Vec<&str> = version.split('.').take(3).collect();
                format!("Unreal Engine {}", short.join("."))
            }
            None => "Unreal Engine".into(),
        });
    }
    let known = [
        (ends("re_chunk_000.pak"), "RE Engine"),
        (has("data.win") || has("game.unx"), "GameMaker"),
        (has("renpy"), "Ren'Py"),
        (
            has("clausewitz_branch.txt") || has("clausewitz_rev.txt"),
            "Clausewitz",
        ),
        (has("jomini") || has("jomini_branch.txt"), "Jomini"),
        (has("hl2.exe") || has("gameinfo.txt"), "Source"),
        (has("fna.dll"), "FNA"),
        (has("ogremain_x64.dll") || has("ogremain.dll"), "OGRE"),
        (ends(".pck"), "Godot"),
    ];
    known
        .into_iter()
        .find_map(|(is, name)| is.then(|| name.to_string()))
}

/// Unity writes its version near the start of its first files: `2022.3.35f1`.
fn unity(data: &Path) -> Option<String> {
    use std::io::Read;
    let file = ["globalgamemanagers", "data.unity3d", "mainData"]
        .iter()
        .find_map(|name| std::fs::File::open(data.join(name)).ok())?;
    let mut head = Vec::new();
    file.take(256).read_to_end(&mut head).ok()?;
    let mut texts = head.split(|byte| *byte == 0);
    let version = texts.find_map(|text| {
        let text = std::str::from_utf8(text).ok()?;
        let year = text.split('.').next()?;
        let fits = text.len() < 20
            && text.split('.').count() == 3
            && year.parse::<u32>().is_ok_and(|year| year > 2)
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
        fits.then(|| text.to_string())
    })?;
    // `f1` says which build it was, which nobody asks for.
    Some(version.split(['f', 'p', 'b', 'x']).next()?.to_string())
}

/// What the game takes on disk, in bytes, as Steam counts it.
pub fn size(game: &Game) -> Option<u64> {
    if let Some(rom) = &game.rom {
        // The program of one in a folder of files tells nothing of its size.
        let is_whole = rom.file.file_name()? != "EBOOT.BIN";
        return is_whole.then(|| Some(rom.file.metadata().ok()?.len()))?;
    }
    let app = game.steam_app()?;
    let apps = game.root.parent()?.parent()?;
    let text = std::fs::read_to_string(apps.join(format!("appmanifest_{app}.acf"))).ok()?;
    let manifest = crate::base::vdf::parse(&text).ok()?;
    let size = manifest.child("AppState")?.text("SizeOnDisk")?;
    size.parse().ok().filter(|size| *size > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unitys_version_is_read_from_its_files() {
        let data = tempfile::tempdir().unwrap();
        assert_eq!(unity(data.path()), None);
        let mut head = vec![0; 48];
        head.extend(b"2022.3.35f1\0\x13\0\0");
        std::fs::write(data.path().join("globalgamemanagers"), head).unwrap();
        assert_eq!(unity(data.path()).as_deref(), Some("2022.3.35"));
    }
}
