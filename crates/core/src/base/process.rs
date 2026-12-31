//! What runs now, read from `/proc`.

use super::error::{Error, Result};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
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

/// Whether a script of this name runs, under its own name or as Python's.
pub fn script(name: &str) -> bool {
    named(name)
        || processes().any(|p| {
            std::fs::read(p.join("cmdline")).is_ok_and(|command| is_script(&command, name))
        })
}

fn is_script(command: &[u8], name: &str) -> bool {
    let file = |path: &[u8]| path.rsplit(|b| *b == b'/').next().map(<[u8]>::to_vec);
    let mut parts = command.split(|b| *b == 0);
    let program = parts.next().and_then(file);
    let script = parts.find(|part| !part.starts_with(b"-")).and_then(file);
    program.is_some_and(|program| program.starts_with(b"python"))
        && script.is_some_and(|script| script == name.as_bytes())
}

/// Whether a program of this name was started with this in its arguments.
pub fn named_with(name: &str, part: &str) -> bool {
    let is_one = |p: &PathBuf| {
        std::fs::read_to_string(p.join("comm")).is_ok_and(|comm| comm.trim_end() == name)
            && std::fs::read(p.join("cmdline"))
                .is_ok_and(|line| String::from_utf8_lossy(&line).contains(part))
    };
    processes().any(|p| is_one(&p))
}

/// Whether a Python module of this name runs.
pub fn has_module(name: &str) -> bool {
    let wanted = format!("\0-m\0{name}\0");
    processes().any(|p| {
        std::fs::read(p.join("cmdline"))
            .is_ok_and(|line| String::from_utf8_lossy(&line).contains(&wanted))
    })
}

/// Whether what a program was started with has this in it.
pub fn command_has(id: u32, part: &str) -> bool {
    std::fs::read(format!("/proc/{id}/cmdline"))
        .is_ok_and(|line| String::from_utf8_lossy(&line).contains(part))
}

/// Wine gives a program's path with backslashes and a drive (`Z:\games\a\game.exe`).
fn is_program(argument: &str, executable: &Path) -> bool {
    let argument = argument.replace('\\', "/");
    let unix = match argument.as_bytes() {
        [_, b':', ..] => &argument[2..],
        _ => &argument,
    };
    // Either may be told through a link.
    let is_same = || {
        let name = executable.file_name().unwrap_or_default().to_string_lossy();
        let last = unix.rsplit('/').next().unwrap_or_default();
        last.eq_ignore_ascii_case(&name) && unix.starts_with('/') && {
            let real = std::fs::canonicalize(unix).ok();
            real.is_some() && real == std::fs::canonicalize(executable).ok()
        }
    };
    if is_same() {
        return true;
    }
    let executable = executable.to_string_lossy();
    unix.eq_ignore_ascii_case(&executable)
        // A drive other than Z: maps some folder, so only the end of the path is comparable.
        || (argument.as_bytes().get(1) == Some(&b':')
            && !argument.to_ascii_lowercase().starts_with("z:")
            && executable.to_lowercase().ends_with(&unix.to_lowercase()))
}

/// The programs that run it now.
pub fn of(executable: &Path) -> Vec<u32> {
    let real = std::fs::canonicalize(executable).unwrap_or_else(|_| executable.to_path_buf());
    let runs = |p: &PathBuf| {
        std::fs::read_link(p.join("exe")).is_ok_and(|exe| exe == real)
            || std::fs::read(p.join("cmdline")).is_ok_and(|line| {
                let first = line.split(|b| *b == 0).next().unwrap_or_default();
                !first.is_empty() && is_program(&String::from_utf8_lossy(first), executable)
            })
    };
    let number = |p: PathBuf| p.file_name()?.to_str()?.parse().ok();
    processes().filter(runs).filter_map(number).collect()
}

pub fn running(executable: &Path) -> bool {
    !of(executable).is_empty()
}

/// Whether a program is stopped where it was.
pub fn is_stopped(id: u32) -> bool {
    let told = std::fs::read_to_string(format!("/proc/{id}/stat")).unwrap_or_default();
    // Its name is in brackets, and may hold any.
    told.rsplit_once(") ")
        .is_some_and(|(_, rest)| rest.starts_with(['T', 't']))
}

/// Stops programs where they are, or lets them go on.
pub fn stop(ids: &[u32], stop: bool) -> Result<()> {
    let how = if stop { "-STOP" } else { "-CONT" };
    let ids = ids.iter().map(ToString::to_string);
    let done = std::process::Command::new("kill")
        .arg(how)
        .args(ids)
        .status();
    match done {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(Error::refused("Could not stop or resume the game")),
        Err(e) => Err(Error::file(Path::new("kill"), e)),
    }
}

/// Whether Wine, or a program in it, still has this prefix open.
pub fn uses_prefix(prefix: &Path) -> bool {
    let real = std::fs::canonicalize(prefix).ok();
    let is_it = |variable: &[u8]| {
        let Some(at) = variable.strip_prefix(b"WINEPREFIX=") else {
            return false;
        };
        let at = Path::new(OsStr::from_bytes(at));
        at == prefix || real.is_some() && std::fs::canonicalize(at).ok() == real
    };
    processes().any(|p| {
        std::fs::read(p.join("environ")).is_ok_and(|all| all.split(|b| *b == 0).any(is_it))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_found_stopped_and_let_go_on() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("game");
        std::fs::copy("/bin/sleep", &program).unwrap();
        let mut child = std::process::Command::new(&program)
            .arg("30")
            .spawn()
            .unwrap();
        let wait = |is: &dyn Fn() -> bool| {
            (0..100).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                is()
            })
        };
        let id = child.id();
        assert!(wait(&|| of(&program) == [id]));
        stop(&[id], true).unwrap();
        assert!(wait(&|| is_stopped(id)));
        stop(&[id], false).unwrap();
        assert!(wait(&|| !is_stopped(id)));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!running(&program));
    }

    #[test]
    fn a_script_is_told_from_its_python() {
        for (command, expected) in [
            ("/usr/bin/python3\0/usr/bin/lutris\0", true),
            ("python3.14\0-u\0/app/bin/lutris\0lutris:rungame/a\0", true),
            ("/usr/bin/python3\0/usr/bin/lutris-wrapper\0", false),
            ("/usr/bin/python3\0-m\0http\0lutris\0", false),
            ("/usr/bin/vim\0lutris\0", false),
            ("", false),
        ] {
            assert_eq!(
                is_script(command.as_bytes(), "lutris"),
                expected,
                "{command}"
            );
        }
    }

    #[test]
    fn a_program_behind_a_link_is_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("Game.exe"), "").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let wine = format!("Z:{}", real.join("Game.exe").display()).replace('/', "\\");
        assert!(is_program(&wine, &link.join("Game.exe")));
    }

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
