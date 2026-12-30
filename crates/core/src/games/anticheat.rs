//! Easy Anti-Cheat and BattlEye, by the files they ship. A game may ship one without using it, so
//! this is a reason to warn and not to refuse. After RHI's `AntiCheatDetector`.

use std::path::Path;

const MOST_FOLDERS: usize = 100;

fn is_library(name: &str) -> bool {
    [".exe", ".dll", ".so"]
        .iter()
        .any(|end| name.ends_with(end))
}

fn named(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    let easy = name == "start_protected_game.exe"
        || (is_library(&name)
            && (name.starts_with("easyanticheat") || name.starts_with("libeasyanticheat")));
    let battleye = is_library(&name)
        && (name.starts_with("beservice")
            || name.starts_with("beclient")
            || name.ends_with("_be.exe"));
    match (easy, battleye) {
        (true, _) => Some("Easy Anti-Cheat"),
        (_, true) => Some("BattlEye"),
        _ => None,
    }
}

/// Looks in the game's folder, those directly in it, and those above its executable: a search of
/// the whole game would take seconds.
pub fn find(root: &Path, executable: Option<&Path>) -> Vec<&'static str> {
    let above = executable
        .into_iter()
        .flat_map(|e| e.ancestors().skip(1))
        .take_while(|folder| folder.starts_with(root));
    let inside = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|kind| kind.is_dir()))
        .take(MOST_FOLDERS)
        .map(|e| e.path());
    let folders: Vec<_> = above.map(Path::to_path_buf).chain(inside).collect();
    let mut found: Vec<&str> = folders
        .iter()
        .chain([&root.to_path_buf()])
        .flat_map(|folder| {
            [
                folder.clone(),
                folder.join("EasyAntiCheat"),
                folder.join("BattlEye"),
            ]
        })
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(|entries| entries.flatten())
        .filter_map(|entry| named(&entry.file_name().to_string_lossy()))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_are_found_where_games_keep_them() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Game/Binaries/Win64/Game.exe");
        std::fs::create_dir_all(exe.parent().unwrap().join("BattlEye")).unwrap();
        assert!(find(dir.path(), Some(&exe)).is_empty());
        std::fs::write(exe.parent().unwrap().join("BattlEye/BEClient_x64.dll"), "").unwrap();
        std::fs::create_dir(dir.path().join("EasyAntiCheat")).unwrap();
        std::fs::write(dir.path().join("EasyAntiCheat/EasyAntiCheat_Setup.exe"), "").unwrap();
        assert_eq!(
            find(dir.path(), Some(&exe)),
            ["BattlEye", "Easy Anti-Cheat"]
        );
    }

    #[test]
    fn a_text_about_it_is_not_it() {
        assert_eq!(named("easyanticheat_eula.txt"), None);
        assert_eq!(named("Maybe.exe"), None);
    }
}
