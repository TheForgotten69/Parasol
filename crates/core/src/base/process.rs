//! What runs now, read from `/proc`; nothing is known elsewhere, and nothing is said to run.

use std::path::{Path, PathBuf};

fn processes() -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        })
        .map(|e| e.path())
}

pub fn named(name: &str) -> bool {
    processes()
        .any(|p| std::fs::read_to_string(p.join("comm")).is_ok_and(|comm| comm.trim_end() == name))
}

/// Wine gives a program's path with backslashes and a drive (`Z:\games\a\game.exe`).
fn is_program(argument: &str, executable: &Path) -> bool {
    let argument = argument.replace('\\', "/");
    let unix = match argument.as_bytes() {
        [_, b':', ..] => &argument[2..],
        _ => &argument,
    };
    let executable = executable.to_string_lossy();
    unix.eq_ignore_ascii_case(&executable)
        // A drive other than Z: maps some folder, so only the end of the path is comparable.
        || (argument.as_bytes().get(1) == Some(&b':')
            && !argument.to_ascii_lowercase().starts_with("z:")
            && executable.to_lowercase().ends_with(&unix.to_lowercase()))
}

pub fn running(executable: &Path) -> bool {
    processes().any(|p| {
        std::fs::read_link(p.join("exe")).is_ok_and(|exe| exe == executable)
            || std::fs::read(p.join("cmdline")).is_ok_and(|line| {
                let first = line.split(|b| *b == 0).next().unwrap_or_default();
                !first.is_empty() && is_program(&String::from_utf8_lossy(first), executable)
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wine_path_names_the_same_program() {
        let exe = Path::new("/games/Some Game/bin/Game.exe");
        assert!(is_program(r"Z:\games\Some Game\bin\Game.exe", exe));
        assert!(is_program(r"S:\Some Game\bin\game.exe", exe));
        assert!(is_program("/games/Some Game/bin/Game.exe", exe));
        assert!(!is_program(r"Z:\games\Other\bin\Game.exe", exe));
        assert!(!is_program("Game.exe", exe));
    }
}
