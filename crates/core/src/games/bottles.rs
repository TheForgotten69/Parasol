//! Bottles: Windows programs, each in a folder of Wine's that several may share.

use super::art::Art;
use super::others::Other;
use super::proton::Runner;
use super::{Found, Game, Kind, Launcher, Played, Sandbox};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::files;
use crate::base::yaml::{self, key, list, pairs, written};
use crate::install::launch::{self, COMMAND};
use std::path::{Path, PathBuf};
use yaml_rust2::Yaml;
use yaml_rust2::yaml::Hash;

const FLATPAK: &str = "com.usebottles.bottles";
const PROGRAMS: &str = "External_Programs";
/// A program's own variables; Bottles reads them since 65.0.
const VARIABLES: &str = "environment";
const ARGUMENTS: &str = "arguments";
const HAS_ARGUMENTS: &str = "arguments_enabled";

pub fn games(dirs: &Dirs) -> Vec<(Found, Art)> {
    [Sandbox::None, Sandbox::Flatpak(FLATPAK.into())]
        .iter()
        .flat_map(|sandbox| {
            let base = sandbox.user_data(dirs).join("bottles");
            bottles(&base)
                .into_iter()
                .flat_map(|bottle| read(&bottle, sandbox))
        })
        .collect()
}

fn text(of: &Hash, name: &str) -> Option<String> {
    let text = written(of.get(&key(name))?)?;
    Some(text).filter(|text| !text.is_empty())
}

/// The user may keep them in another folder than its own.
fn bottles(base: &Path) -> Vec<PathBuf> {
    let set = yaml::read(&base.join("data.yml")).ok();
    let set = set.and_then(|all| text(&all, "custom_bottles_path"));
    let places = [Some(base.join("bottles")), set.map(PathBuf::from)];
    let inside = places.into_iter().flatten().flat_map(std::fs::read_dir);
    let mut out: Vec<PathBuf> = inside
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|at| at.join("bottle.yml").is_file())
        .collect();
    out.sort();
    out
}

fn read(bottle: &Path, sandbox: &Sandbox) -> Vec<(Found, Art)> {
    let Ok(all) = yaml::read(&bottle.join("bottle.yml")) else {
        return Vec::new();
    };
    let programs = all.get(&key(PROGRAMS)).and_then(Yaml::as_hash);
    let programs = programs.into_iter().flatten();
    programs
        .filter_map(|(id, program)| {
            let (id, program) = (written(id)?, program.as_hash()?);
            if program.get(&key("removed")) == Some(&Yaml::Boolean(true)) {
                return None;
            }
            let executable = unix(bottle, &text(program, "path")?)?;
            // A file handed over from outside of its sandbox stands alone in a folder of its own.
            let is_lent = executable.starts_with("/run/user");
            if is_lent || executable.starts_with(bottle.join("drive_c/windows")) {
                return None;
            }
            let name = text(program, "name")?;
            let run: &[&str] = match sandbox {
                Sandbox::Flatpak(id) => &["flatpak", "run", "--command=bottles-cli", id],
                _ => &["bottles-cli"],
            };
            let called = [&text(&all, "Name")?, "-p", &name].map(String::from);
            let start = run.iter().chain(&["run", "-b"]).map(ToString::to_string);
            let found = Found {
                id: format!("bottles:{}:{id}", bottle.display()),
                launcher: Launcher::Other {
                    by: Other::Bottles,
                    start: start.chain(called).collect(),
                },
                name,
                sandbox: sandbox.clone(),
                root: executable.parent()?.to_path_buf(),
                executable: Some(executable),
                kind: Some(Kind::Windows),
                prefix: Some(bottle.to_path_buf()),
                played: Played::default(),
                rom: None,
            };
            Some((found, Art::default()))
        })
        .collect()
}

/// A program's path is Wine's or the system's own.
fn unix(bottle: &Path, path: &str) -> Option<PathBuf> {
    let at = match path.as_bytes() {
        [drive, b':', ..] => {
            let root = match drive.to_ascii_lowercase() {
                b'c' => bottle.join("drive_c"),
                drive => {
                    let link = bottle
                        .join("dosdevices")
                        .join(format!("{}:", drive as char));
                    std::fs::canonicalize(link).ok()?
                }
            };
            files::resolve(&root, &path[2..]).ok()?
        }
        _ => path.into(),
    };
    at.is_file().then_some(at)
}

/// The bottle's settings, and the program's name in them.
fn place(game: &Game) -> Result<(PathBuf, Yaml)> {
    let id = game.id.strip_prefix("bottles:").unwrap_or_default();
    let (bottle, program) = id.rsplit_once(':').ok_or_else(gone)?;
    Ok((Path::new(bottle).join("bottle.yml"), key(program)))
}

fn gone() -> Error {
    Error::refused("Bottles no longer has this game")
}

fn arguments(program: &Hash) -> String {
    match program.get(&key(HAS_ARGUMENTS)) {
        Some(Yaml::Boolean(false)) => String::new(),
        _ => text(program, ARGUMENTS).unwrap_or_default(),
    }
}

/// It starts the Wine that is in a Proton by itself, without Proton's script.
pub fn runner(game: &Game) -> Option<Runner> {
    let all = yaml::read(&place(game).ok()?.0).ok()?;
    Some(Runner::Wine(text(&all, "Runner")?))
}

pub fn launch_options(game: &Game) -> Result<String> {
    let (file, id) = place(game)?;
    let all = yaml::read(&file)?;
    let programs = all.get(&key(PROGRAMS)).and_then(Yaml::as_hash);
    let program = programs.and_then(|all| all.get(&id)?.as_hash());
    let program = program.ok_or_else(gone)?;
    let variables = pairs(program.get(&key(VARIABLES))).unwrap_or_default();
    let arguments = arguments(program);
    // Bottles puts its own command there, behind the programs the game is started through.
    if arguments.contains(COMMAND) {
        let set = launch::line_of(&variables, "");
        let set = set.strip_suffix(COMMAND).unwrap_or_default();
        return Ok(format!("{set}{}", arguments.trim()));
    }
    Ok(launch::line_of(&variables, &arguments))
}

pub fn set_launch_options(game: &Game, line: &str) -> Result<()> {
    let (file, id) = place(game)?;
    let through = launch::before(line)?.1;
    let mut all = yaml::read(&file)?;
    let programs = match all.get_mut(&key(PROGRAMS)) {
        Some(Yaml::Hash(programs)) => programs,
        _ => return Err(gone()),
    };
    let Some(Yaml::Hash(program)) = programs.get_mut(&id) else {
        return Err(gone());
    };
    let variables = launch::variables_in(line)?;
    match variables.is_empty() {
        true => program.remove(&key(VARIABLES)),
        false => program.insert(key(VARIABLES), list(variables)),
    };
    let mut wanted = launch::arguments(line).unwrap_or_default();
    if !through.is_empty() {
        let line = format!("{} {COMMAND} {wanted}", through.join(" "));
        wanted = line.trim_end().into();
    }
    // Those the user switched off are left as they are until there are others.
    if wanted != arguments(program) {
        program.insert(key(ARGUMENTS), Yaml::String(wanted));
        program.insert(key(HAS_ARGUMENTS), Yaml::Boolean(true));
    }
    yaml::write(&file, all)
}

#[cfg(test)]
mod tests {
    use super::super::others::tests::game;
    use super::super::steam::tests::put;
    use super::*;

    const BOTTLE: &str = "Name: My Games\nCreation_Date: '2026-12-30 10:00:00.123456'\n\
        DXVK: '2.7'\nParameters:\n  dxvk: true\nDLL_Overrides: {}\nExternal_Programs:\n  \
        id-1:\n    executable: One.exe\n    name: One\n    id: id-1\n    \
        path: 'C:\\Games\\one\\One.exe'\n    arguments: -w\n    arguments_enabled: false\n  \
        id-2:\n    name: Two\n    path: AT/Two/two.exe\n    environment:\n      A: '1'\n    \
        arguments: '-w -x'\n    script: null\n  \
        id-3:\n    name: Notepad\n    path: 'C:\\windows\\notepad.exe'\n  \
        id-4:\n    name: Gone\n    path: 'C:\\gone.exe'\n  \
        id-5:\n    name: Removed\n    path: AT/Two/two.exe\n    removed: true\n";

    fn made(home: &Path) -> PathBuf {
        let bottle = home.join(".var/app/com.usebottles.bottles/data/bottles/bottles/My-Games");
        put(bottle.join("drive_c/Games/One/One.exe"), "");
        put(bottle.join("drive_c/windows/notepad.exe"), "");
        put(home.join("Two/two.exe"), "");
        let text = BOTTLE.replace("AT", &home.display().to_string());
        put(bottle.join("bottle.yml"), &text);
        bottle
    }

    #[test]
    fn programs_are_read() {
        let home = tempfile::tempdir().unwrap();
        let bottle = made(home.path());
        let found = games(&Dirs::under(home.path()));
        let names: Vec<_> = found.iter().map(|(game, _)| game.name.as_str()).collect();
        assert_eq!(names, ["One", "Two"]);
        let (one, _) = &found[0];
        assert_eq!(one.id, format!("bottles:{}:id-1", bottle.display()));
        assert_eq!(one.root, bottle.join("drive_c/Games/One"));
        assert_eq!(one.prefix.as_ref(), Some(&bottle));
        let Launcher::Other { start, .. } = &one.launcher else {
            panic!("{:?}", one.launcher);
        };
        assert_eq!(
            start.join(" "),
            "flatpak run --command=bottles-cli com.usebottles.bottles run -b My Games -p One"
        );
    }

    #[test]
    fn options_are_changed_and_the_rest_kept() {
        let home = tempfile::tempdir().unwrap();
        let bottle = made(home.path());
        let of = |id: &str| game(&format!("bottles:{}:{id}", bottle.display()));
        let file = bottle.join("bottle.yml");
        let was = yaml::read(&file).unwrap();
        // Arguments that are switched off are not the game's.
        assert_eq!(launch_options(&of("id-1")).unwrap(), "");
        let line = "WINEDLLOVERRIDES='dxgi=n,b;d3d9=n' %command%";
        set_launch_options(&of("id-1"), line).unwrap();
        assert_eq!(launch_options(&of("id-1")).unwrap(), line);
        set_launch_options(&of("id-1"), "").unwrap();
        assert_eq!(yaml::read(&file).unwrap(), was);

        assert_eq!(launch_options(&of("id-2")).unwrap(), "A=1 %command% -w -x");
        set_launch_options(&of("id-2"), "A=1 B=2 %command% -y").unwrap();
        assert_eq!(launch_options(&of("id-2")).unwrap(), "A=1 B=2 %command% -y");
        for line in [
            "gamemoderun %command%",
            "A=1 gamescope -W=9 -- %command% -y",
        ] {
            set_launch_options(&of("id-2"), line).unwrap();
            assert_eq!(launch_options(&of("id-2")).unwrap(), line);
        }
        let read = yaml::read(&file).unwrap();
        let of_two = read[&key(PROGRAMS)]["id-2"][ARGUMENTS].as_str();
        assert_eq!(of_two, Some("gamescope -W=9 -- %command% -y"));
        set_launch_options(&of("id-2"), "A=1 B=2 %command% -y").unwrap();
        assert!(launch_options(&of("id-9")).is_err());
        // Python reads these as numbers and dates without their quotes.
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("DXVK: \"2.7\"") && text.contains("A: \"1\""),
            "{text}"
        );
        assert!(text.contains("Creation_Date: \"2026"), "{text}");
    }
}
