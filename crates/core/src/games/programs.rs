//! Which of a game's files is the game.

use super::{Kind, Vulkan};
use crate::base::elf;
use crate::base::files::plain_name;
use crate::base::pe::{self, Api};
use std::path::{Path, PathBuf};

const DEEPEST: usize = 6;
const MOST_FILES: usize = 200_000;

#[derive(Debug, Default)]
pub struct Programs {
    pub windows: Vec<PathBuf>,
    pub native: Vec<PathBuf>,
}

/// Parts of a name that tell a program is not the game: installers, crash reporters, helpers.
const NOT_GAMES: [&str; 19] = [
    "crash",
    "unins",
    "redist",
    "dxsetup",
    "setup",
    "reporter",
    "bootstrapper",
    "helper",
    "dotnet",
    "directx",
    "vcredist",
    "easyanticheat",
    "battleye",
    "beservice",
    "cefprocess",
    "subprocess",
    "installer",
    "touchup",
    "createdump",
];

/// The endings native programs have, besides none at all.
const NATIVE_ENDINGS: [&str; 8] = [
    "x86_64", "x64", "bin", "linux", "amd64", "64", "bin64", "exe64",
];

fn is_excluded(path: &Path) -> bool {
    let name = plain_name(&path.file_name().unwrap_or_default().to_string_lossy());
    NOT_GAMES.iter().any(|part| name.contains(part))
}

pub fn find(root: &Path) -> Programs {
    let mut found = Programs::default();
    let mut left = MOST_FILES;
    walk(root, 0, &mut left, &mut found);
    found
}

fn walk(folder: &Path, depth: usize, left: &mut usize, found: &mut Programs) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let path = entry.path();
        // Links are not followed: one may lead back up.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if depth < DEEPEST && !is_excluded(&path) {
                walk(&path, depth + 1, left, found);
            }
        } else if kind.is_file() && !is_excluded(&path) {
            let ending = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase());
            match ending.as_deref() {
                Some("exe") => found.windows.push(path),
                None => found.native.extend(native(&entry, path)),
                Some(e) if NATIVE_ENDINGS.contains(&e) => {
                    found.native.extend(native(&entry, path));
                }
                Some(_) => {}
            }
        }
    }
}

#[cfg(unix)]
fn native(entry: &std::fs::DirEntry, path: PathBuf) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let can_run = entry.metadata().ok()?.permissions().mode() & 0o111 != 0;
    (can_run && elf::is_program(&path)).then_some(path)
}

#[cfg(not(unix))]
fn native(_: &std::fs::DirEntry, _: PathBuf) -> Option<PathBuf> {
    None
}

/// The likeliest first. `names` are what the game is called: its title and its folder.
pub fn rank(programs: &mut [PathBuf], root: &Path, names: &[&str]) {
    let names: Vec<String> = names
        .iter()
        .map(|name| plain_name(name))
        .filter(|name| !name.is_empty())
        .collect();
    let initials = initials(root);
    programs.sort_by_cached_key(|path| {
        let stem = plain_name(&path.file_stem().unwrap_or_default().to_string_lossy());
        // Unreal's own place for the game; the program above it only starts this one.
        let shipping = stem.contains("shipping")
            || path.parent().is_some_and(|folder| {
                ["Binaries/Win64", "Binaries/Win32", "Binaries/Linux"]
                    .iter()
                    .any(|end| folder.ends_with(end))
            });
        let launcher = stem.contains("launcher") || stem.contains("editor");
        let server = stem.contains("server");
        let named = names
            .iter()
            .any(|name| stem.contains(name) || (stem.len() > 2 && name.contains(&stem)))
            || initials.as_ref() == Some(&stem);
        let depth = path
            .strip_prefix(root)
            .map_or(0, |p| p.components().count());
        let size = std::fs::metadata(path).map_or(0, |m| m.len());
        (
            server,
            launcher,
            !shipping,
            !named,
            // A program of a few hundred kilobytes that is not named after the game is a tool.
            !named && size < 512 << 10,
            depth,
            std::cmp::Reverse(size),
            path.clone(),
        )
    });
}

/// `Crusader Kings II` is `ck2`, `Europa Universalis IV` is `eu4`.
fn initials(root: &Path) -> Option<String> {
    let folder = root.file_name().unwrap_or_default().to_string_lossy();
    let initials: String = folder
        .split_whitespace()
        .map(|word| match word {
            "II" => "2".into(),
            "III" => "3".into(),
            "IV" => "4".into(),
            "V" => "5".into(),
            "VI" => "6".into(),
            "VII" => "7".into(),
            word => word.chars().take(1).collect::<String>().to_lowercase(),
        })
        .collect();
    (initials.len() > 1).then_some(initials)
}

/// A folder with programs of both kinds is Windows' only when something else says so.
pub fn kind(programs: &Programs, set_to_proton: bool) -> Option<Kind> {
    match (programs.windows.is_empty(), programs.native.is_empty()) {
        (true, true) => None,
        (false, true) => Some(Kind::Windows),
        (true, false) => Some(Kind::Native),
        (false, false) if set_to_proton => Some(Kind::Windows),
        (false, false) => Some(Kind::Native),
    }
}

const LIBRARY: &str = "libvulkan.so";

pub fn vulkan(executable: &Path) -> Vulkan {
    if elf::needed(executable)
        .iter()
        .any(|l| l.starts_with(LIBRARY))
    {
        return Vulkan::Linked;
    }
    if elf::mentions(executable, LIBRARY) || engine_beside(executable) {
        return Vulkan::Loaded;
    }
    Vulkan::Absent
}

/// An engine kept in a library of its own beside the program, as Unity's is, or a Vulkan loader
/// of the game's own. SDL names Vulkan in every game that ships it, so it says nothing.
fn engine_beside(executable: &Path) -> bool {
    const TOOLKITS: [&str; 6] = [
        "libsdl",
        "libcef",
        "libvk_",
        "libglesv2",
        "libqt",
        "libsteam",
    ];
    libraries_beside(executable).any(|(name, path)| {
        let library = name.ends_with(".so") || name.contains(".so.");
        let toolkit = TOOLKITS.iter().any(|known| name.starts_with(known));
        library && !toolkit && (name.starts_with(LIBRARY) || elf::mentions(&path, LIBRARY))
    })
}

/// Lower-case names, and where they are.
fn libraries_beside(executable: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let folder = executable.parent().and_then(|f| std::fs::read_dir(f).ok());
    folder.into_iter().flatten().flatten().map(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        (name, entry.path())
    })
}

/// The API of a program that leaves it to its engine, by what the DLLs beside it load.
pub fn engine_api(executable: &Path) -> Option<Api> {
    // Upscalers, overlays and injectors load an API whatever the game draws with.
    const OTHERS: [&str; 15] = [
        "nvngx",
        "sl.",
        "amd_",
        "ffx_",
        "libxe",
        "gfsdk",
        "d3d",
        "dxgi",
        "reshade",
        "optiscaler",
        "steam",
        "winmm",
        "version",
        "eossdk",
        "galaxy",
    ];
    let mut found = None;
    for (name, path) in libraries_beside(executable) {
        // Unity's loads several, and draws with Direct3D 11 unless told otherwise.
        if name == "unityplayer.dll" {
            return Some(Api::Dx11);
        }
        if name.ends_with(".dll") && !OTHERS.iter().any(|other| name.starts_with(other)) {
            found = found.max(pe::read(&path).and_then(|library| library.api()));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(files: &[(&str, usize)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, size) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0; *size]).unwrap();
        }
        dir
    }

    fn first(files: &[(&str, usize)], name: &str) -> String {
        let dir = game(files);
        let mut found = find(dir.path()).windows;
        rank(&mut found, dir.path(), &[name]);
        let best = found[0].strip_prefix(dir.path()).unwrap();
        best.to_string_lossy().replace('\\', "/")
    }

    #[test]
    fn the_game_comes_before_its_tools() {
        assert_eq!(
            first(
                &[
                    ("Game.exe", 200 << 10),
                    ("Game/Binaries/Win64/Game-Win64-Shipping.exe", 90 << 20),
                    ("Engine/Binaries/Win64/CrashReportClient.exe", 20 << 20),
                ],
                "Game"
            ),
            "Game/Binaries/Win64/Game-Win64-Shipping.exe"
        );
        assert_eq!(
            first(&[("G.exe", 1), ("g/Binaries/Win64/G.exe", 9)], "G"),
            "g/Binaries/Win64/G.exe"
        );
        assert_eq!(
            first(
                &[("Tool.exe", 9 << 20), ("bin/Wartales.exe", 1 << 20)],
                "Wartales"
            ),
            "bin/Wartales.exe"
        );
        assert_eq!(
            first(
                &[("Launcher.exe", 9 << 20), ("x64.exe", 1 << 20)],
                "Some Game"
            ),
            "x64.exe"
        );
    }

    #[test]
    fn an_engine_beside_the_program_tells_the_api() {
        use crate::base::pe::{Arch, tests::made_up};
        let dir = game(&[("game.exe", 1)]);
        let program = dir.path().join("game.exe");
        let put = |name: &str, dlls: &[&str]| {
            std::fs::write(dir.path().join(name), made_up(Arch::X64, dlls, &[])).unwrap();
        };
        put("nvngx_dlss.dll", &["d3d12.dll"]);
        assert_eq!(engine_api(&program), None);
        put("RenderSystem_Direct3D11.dll", &["d3d11.dll"]);
        assert_eq!(engine_api(&program), Some(Api::Dx11));
    }

    #[test]
    fn installers_are_never_offered() {
        let dir = game(&[
            ("UnityCrashHandler64.exe", 1),
            ("_CommonRedist/vc/a.exe", 1),
            ("unins000.exe", 1),
        ]);
        assert!(find(dir.path()).windows.is_empty());
    }

    #[test]
    fn a_folder_with_both_kinds_follows_the_launcher() {
        let both = Programs {
            windows: vec!["a.exe".into()],
            native: vec!["a".into()],
        };
        assert_eq!(kind(&both, true), Some(Kind::Windows));
        assert_eq!(kind(&both, false), Some(Kind::Native));
        assert_eq!(kind(&Programs::default(), true), None);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn a_native_program_is_found_and_told_from_its_script() {
        use std::os::unix::fs::PermissionsExt;
        let dir = game(&[("start.sh", 10), ("data.bin", 10)]);
        let copy = dir.path().join("game.x86_64");
        std::fs::copy("/proc/self/exe", &copy).unwrap();
        std::fs::set_permissions(&copy, PermissionsExt::from_mode(0o755)).unwrap();
        assert_eq!(find(dir.path()).native, [copy]);
    }
}
