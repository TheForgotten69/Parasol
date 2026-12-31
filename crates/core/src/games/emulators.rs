use super::{Found, Game, Kind, Launcher, Played, Sandbox};
use crate::base::dirs::Dirs;
use std::path::{Path, PathBuf};

/// Its name, with which its AppImages start too; its programs; its Flatpaks.
struct Known(
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

/// Those that draw with Vulkan, by default or by a setting: the native ReShade loads in no other.
const KNOWN: [Known; 14] = [
    Known("RPCS3", &["rpcs3"], &["net.rpcs3.RPCS3"]),
    Known("PCSX2", &["pcsx2-qt", "pcsx2"], &["net.pcsx2.PCSX2"]),
    Known("Dolphin", &["dolphin-emu"], &["org.DolphinEmu.dolphin-emu"]),
    // Ryubing carries on Ryujinx under its name.
    Known(
        "Ryujinx",
        &["ryujinx", "Ryujinx"],
        &["app.ryujinx.Ryujinx", "io.github.ryubing.Ryujinx"],
    ),
    Known("Eden", &["eden"], &["dev.eden_emu.eden"]),
    Known("Cemu", &["cemu", "Cemu"], &["info.cemu.Cemu"]),
    Known("Azahar", &["azahar"], &["org.azahar_emu.Azahar"]),
    Known("shadPS4", &["shadps4"], &["net.shadps4.shadPS4"]),
    Known("Vita3K", &["vita3k", "Vita3K"], &[]),
    Known(
        "DuckStation",
        &["duckstation-qt", "duckstation"],
        &["org.duckstation.DuckStation"],
    ),
    Known(
        "PPSSPP",
        &["PPSSPPQt", "PPSSPPSDL", "ppsspp"],
        &["org.ppsspp.PPSSPP"],
    ),
    Known("Flycast", &["flycast"], &["org.flycast.Flycast"]),
    Known("xemu", &["xemu"], &["app.xemu.xemu"]),
    Known("RetroArch", &["retroarch"], &["org.libretro.RetroArch"]),
];

/// Where people keep AppImages. EmuDeck unpacks some emulators in folders of the first.
const IMAGES: [&str; 6] = [
    "Applications",
    "Applications/publish",
    "Applications/Vita3K",
    "AppImages",
    ".local/bin",
    "Downloads",
];

pub fn games(dirs: &Dirs) -> Vec<Found> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let programs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    let flatpaks = [
        dirs.user_data.join("flatpak"),
        PathBuf::from("/var/lib/flatpak"),
    ];
    let images: Vec<PathBuf> = IMAGES.iter().map(|at| dirs.home.join(at)).collect();
    find(&programs, &flatpaks, &images)
}

fn find(programs: &[PathBuf], flatpaks: &[PathBuf], images: &[PathBuf]) -> Vec<Found> {
    let mut out = Vec::new();
    for known in &KNOWN {
        let Known(name, known_programs, known_flatpaks) = known;
        let installed = known_programs
            .iter()
            .flat_map(|name| programs.iter().map(move |folder| folder.join(name)))
            .find(|path| path.is_file());
        out.extend(installed.map(|path| own(name, &path)));
        out.extend(images.iter().flat_map(|at| kept_in(at, known)));
        for id in *known_flatpaks {
            let mut places = flatpaks.iter().map(|at| at.join("app").join(id));
            let Some(at) = places.find(|at| at.is_dir()) else {
                continue;
            };
            let run = ["flatpak", "run", id].map(String::from);
            out.push(Found {
                id: format!("emulator:{id}"),
                name: (*name).into(),
                launcher: Launcher::Own(run.into()),
                sandbox: Sandbox::Flatpak((*id).into()),
                root: at,
                executable: None,
                kind: Some(Kind::Emulator),
                prefix: None,
                played: Played::default(),
                rom: None,
            });
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|one| seen.insert(one.id.clone()));
    out
}

fn own(name: &str, path: &Path) -> Found {
    Found {
        id: format!("emulator:{}", path.display()),
        name: name.into(),
        launcher: Launcher::Own(vec![path.to_string_lossy().into_owned()]),
        sandbox: Sandbox::None,
        root: path.parent().unwrap_or(path).to_path_buf(),
        executable: Some(path.to_path_buf()),
        kind: Some(Kind::Emulator),
        prefix: None,
        played: Played::default(),
        rom: None,
    }
}

/// Whether a file is one of its AppImages or programs.
fn is_of(Known(name, programs, _): &Known, file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    // `Eden` starts other names too: a letter must not follow.
    let rest = lower.strip_prefix(&name.to_ascii_lowercase());
    let is_named = rest.is_some_and(|rest| !rest.starts_with(char::is_alphabetic));
    is_named && lower.ends_with(".appimage") || programs.contains(&file)
}

/// Where a launcher of this name is, whose AppImages start with it too. The newest of those.
pub fn launcher(dirs: &Dirs, name: &'static str, program: &'static str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installed = std::env::split_paths(&path).map(|at| at.join(program));
    let known = Known(name, &[], &[]);
    let kept = || {
        let images = IMAGES.iter().map(|at| dirs.home.join(at));
        let images = images.flat_map(|at| kept_in(&at, &known));
        images
            .filter_map(|image| image.executable)
            .max_by_key(|at| std::fs::metadata(at).and_then(|m| m.modified()).ok())
    };
    installed.into_iter().find(|at| at.is_file()).or_else(kept)
}

/// What Flathub calls an emulator, however it is installed here.
pub fn flatpaks_of(game: &Game) -> &'static [&'static str] {
    let file = game.executable.as_deref().and_then(Path::file_name);
    let file = file.unwrap_or_default().to_string_lossy();
    let id = game.id.strip_prefix("emulator:").unwrap_or_default();
    let known = KNOWN
        .iter()
        .find(|known| known.2.contains(&id) || is_of(known, &file));
    known.map_or(&[], |known| known.2)
}

/// AppImages, and programs unpacked under their own name.
fn kept_in(folder: &Path, known: &Known) -> Vec<Found> {
    let mut images: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| is_of(known, &entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    images.sort();
    images.iter().map(|path| own(known.0, path)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

    #[test]
    fn installed_flatpak_and_appimage_are_found() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        put(at("bin/rpcs3"), "");
        put(at("images/pcsx2-v2.8.0-linux-appimage-x64-Qt.appimage"), "");
        put(at("images/Other.AppImage"), "");
        put(at("images/Edenlike.AppImage"), "");
        put(at("images/Ryujinx/readme"), "");
        put(at("unpacked/Vita3K"), "");
        put(at("flatpak/app/org.DolphinEmu.dolphin-emu/current"), "");
        let images = [at("images"), at("unpacked")];
        let found = find(&[at("bin"), at("unpacked")], &[at("flatpak")], &images);
        let names: Vec<_> = found.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["RPCS3", "PCSX2", "Dolphin", "Vita3K"]);
        assert_eq!(
            found[2].sandbox,
            Sandbox::Flatpak("org.DolphinEmu.dolphin-emu".into())
        );
    }
}
