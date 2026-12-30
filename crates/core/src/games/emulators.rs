use super::{Found, Kind, Launcher, Sandbox};
use crate::base::dirs::Dirs;
use std::path::{Path, PathBuf};

struct Known {
    name: &'static str,
    programs: &'static [&'static str],
    flatpak: &'static str,
}

const KNOWN: [Known; 4] = [
    Known {
        name: "RPCS3",
        programs: &["rpcs3"],
        flatpak: "net.rpcs3.RPCS3",
    },
    Known {
        name: "PCSX2",
        programs: &["pcsx2-qt", "pcsx2"],
        flatpak: "net.pcsx2.PCSX2",
    },
    Known {
        name: "Dolphin",
        programs: &["dolphin-emu"],
        flatpak: "org.DolphinEmu.dolphin-emu",
    },
    Known {
        // Ryubing carries on Ryujinx under its name.
        name: "Ryujinx",
        programs: &["ryujinx", "Ryujinx"],
        flatpak: "io.github.ryubing.Ryujinx",
    },
];

/// Where people keep AppImages.
const IMAGES: [&str; 4] = ["Applications", "AppImages", ".local/bin", "Downloads"];

pub fn games(dirs: &Dirs) -> Vec<Found> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut programs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    let mut flatpaks = vec![
        dirs.user_data.join("flatpak"),
        PathBuf::from("/var/lib/flatpak"),
    ];
    if cfg!(not(target_os = "linux")) {
        programs.clear();
        flatpaks.clear();
    }
    let images: Vec<PathBuf> = IMAGES.iter().map(|at| dirs.home.join(at)).collect();
    find(&programs, &flatpaks, &images)
}

fn find(programs: &[PathBuf], flatpaks: &[PathBuf], images: &[PathBuf]) -> Vec<Found> {
    let mut out = Vec::new();
    for known in &KNOWN {
        let installed = known
            .programs
            .iter()
            .flat_map(|name| programs.iter().map(move |folder| folder.join(name)))
            .find(|path| path.is_file());
        out.extend(installed.map(|path| own(known, &path)));
        out.extend(images.iter().flat_map(|at| kept_in(at, known)));
        if let Some(at) = flatpaks
            .iter()
            .map(|at| at.join("app").join(known.flatpak))
            .find(|at| at.is_dir())
        {
            let run = ["flatpak", "run", known.flatpak].map(String::from);
            out.push(Found {
                id: format!("emulator:{}", known.flatpak),
                name: known.name.into(),
                launcher: Launcher::Own(run.into()),
                sandbox: Sandbox::Flatpak(known.flatpak.into()),
                root: at,
                executable: None,
                kind: Some(Kind::Emulator),
            });
        }
    }
    out
}

fn own(known: &Known, path: &Path) -> Found {
    Found {
        id: format!("emulator:{}", path.display()),
        name: known.name.into(),
        launcher: Launcher::Own(vec![path.to_string_lossy().into_owned()]),
        sandbox: Sandbox::None,
        root: path.parent().unwrap_or(path).to_path_buf(),
        executable: Some(path.to_path_buf()),
        kind: Some(Kind::Emulator),
    }
}

fn kept_in(folder: &Path, known: &Known) -> Vec<Found> {
    let mut images: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            name.ends_with(".appimage") && name.starts_with(&known.name.to_ascii_lowercase())
        })
        .map(|entry| entry.path())
        .collect();
    images.sort();
    images.iter().map(|path| own(known, path)).collect()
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
        put(at("flatpak/app/org.DolphinEmu.dolphin-emu/current"), "");
        let found = find(&[at("bin")], &[at("flatpak")], &[at("images")]);
        let names: Vec<_> = found.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["RPCS3", "PCSX2", "Dolphin"]);
        assert_eq!(
            found[2].sandbox,
            Sandbox::Flatpak("org.DolphinEmu.dolphin-emu".into())
        );
    }
}
