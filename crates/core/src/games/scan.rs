use super::art::{Art, Pictures};
use super::{
    Found, Game, Kind, Launcher, Played, Sandbox, Vulkan, anticheat, appinfo, emulators, gog,
    heroic, lutris, others, programs, roms, sessions, steam,
};
use crate::base::dirs::Dirs;
use crate::base::{files, pe, registry};
use crate::rhi::{Manifest, of_game};
use crate::settings::{Added, Choice, Settings};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Every game found, by name. Walks through all files of each, so it takes seconds until the
/// system has them in memory.
pub fn scan(dirs: &Dirs, settings: &Settings, manifest: &Manifest) -> Vec<Game> {
    let mut guarded = BTreeSet::new();
    let mut found: Vec<(Found, bool)> = settings
        .added
        .iter()
        .filter_map(added)
        .map(|game| (game, false))
        .collect();
    for (root, sandbox) in steam::roots(dirs) {
        let library = steam::games(&root, &sandbox);
        let apps = library
            .games
            .iter()
            .filter_map(|game| match &game.launcher {
                Launcher::Steam { app, .. } => app.parse().ok(),
                _ => None,
            });
        guarded.extend(appinfo::with_vac(&root, &apps.collect()));
        found.extend(library.games.into_iter().map(|game| {
            let proton = matches!(&game.launcher, Launcher::Steam { app, .. }
                if library.to_proton.contains(app));
            (game, proton)
        }));
    }
    let others = [
        heroic::games(dirs),
        lutris::games(dirs),
        others::games(dirs)
            .into_iter()
            .map(|(game, _)| game)
            .collect(),
        with_games(emulators::games(dirs), dirs),
    ];
    found.extend(others.into_iter().flatten().map(|game| (game, false)));
    let known: Vec<PathBuf> = found.iter().map(|(game, _)| game.root.clone()).collect();
    let mut own = gog::games(dirs);
    own.extend(settings.folders.iter().flat_map(|at| of_folder(at)));
    // One a launcher has too is the launcher's.
    own.retain(|game| !known.contains(&game.root));
    found.extend(own.into_iter().map(|game| (game, false)));
    let mut seen = BTreeSet::new();
    found.retain(|(game, _)| {
        !manifest.hides(&game.name)
            && !settings.removed.contains_key(&game.id)
            && seen.insert(game.id.clone())
    });
    for (game, _) in &mut found {
        if let Some(name) = settings.of(&game.id).name {
            game.name = name;
        }
    }
    let started = sessions::played(&dirs.data);

    let art = Pictures::read(dirs);
    let (art, started, guarded) = (&art, &started, &guarded);
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let share = found.len().div_ceil(workers).max(1);
    let mut games: Vec<Game> = std::thread::scope(|scope| {
        let parts: Vec<_> = found
            .chunks(share)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .filter_map(|(game, proton)| {
                            inspect(game, *proton, &settings.of(&game.id), manifest).map(|game| {
                                let app = game.steam_app().and_then(|app| app.parse().ok());
                                let has_vac = app.is_some_and(|app: u32| guarded.contains(&app));
                                let mut anticheat = game.anticheat.clone();
                                anticheat.extend(has_vac.then(|| "Valve Anti-Cheat".into()));
                                Game {
                                    anticheat,
                                    art: chosen_art(art.of(&game), settings.of(&game.id)),
                                    played: match started.get(&game.id) {
                                        Some(ours) if game.played == Played::default() => *ours,
                                        _ => game.played,
                                    },
                                    ..game
                                }
                            })
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    games.sort_by_cached_key(|g| (g.name.to_lowercase(), g.id.clone()));
    games
}

/// Emulators, and what each of them runs.
fn with_games(emulators: Vec<Found>, dirs: &Dirs) -> Vec<Found> {
    let games: Vec<Found> = emulators
        .iter()
        .flat_map(|emulator| roms::games(emulator, dirs))
        .collect();
    emulators.into_iter().chain(games).collect()
}

/// The user's own pictures over a store's, while their files are there.
fn chosen_art(art: Art, choice: Choice) -> Art {
    let own = |own: Option<PathBuf>, other| own.filter(|at| at.is_file()).or(other);
    Art {
        cover: own(choice.cover, art.cover),
        hero: own(choice.banner, art.hero),
        icon: art.icon,
    }
}

/// The games in a folder of the user's own: one in each folder inside, or one there itself.
fn of_folder(folder: &Path) -> Vec<Found> {
    let has_program = |at: &Path| {
        let inside = std::fs::read_dir(at).into_iter().flatten().flatten();
        inside.map(|e| e.path()).any(|path| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                || path.is_file() && crate::base::elf::is_program(&path)
        })
    };
    let mut roots: Vec<PathBuf> = match has_program(folder) {
        true => vec![folder.to_path_buf()],
        false => {
            let inside = std::fs::read_dir(folder).into_iter().flatten().flatten();
            inside.map(|e| e.path()).filter(|at| at.is_dir()).collect()
        }
    };
    roots.sort_unstable();
    let game = |root: PathBuf| {
        gog::read(&root).or_else(|| {
            Some(Found {
                id: format!("folder:{}", root.display()),
                name: root.file_name()?.to_string_lossy().into_owned(),
                // What it starts is known once its programs are read.
                launcher: Launcher::Own(Vec::new()),
                sandbox: Sandbox::None,
                root,
                executable: None,
                kind: None,
                prefix: None,
                played: Played::default(),
                rom: None,
            })
        })
    };
    roots.into_iter().filter_map(game).collect()
}

pub fn added_id(executable: &Path) -> String {
    format!("added:{}", executable.display())
}

fn added(added: &Added) -> Option<Found> {
    let executable = added.executable.clone();
    Some(Found {
        id: added_id(&executable),
        name: added.name.clone(),
        launcher: Launcher::Own(vec![executable.to_string_lossy().into_owned()]),
        sandbox: Sandbox::None,
        root: executable.parent()?.to_path_buf(),
        executable: Some(executable),
        kind: None,
        prefix: None,
        played: Played::default(),
        rom: None,
    })
}

/// The folder a launcher names holds the prefix, or is it: Proton keeps one inside its own.
fn prefix(found: &Found) -> Option<PathBuf> {
    let within = found.root.ancestors().find(|at| at.ends_with("drive_c"));
    let places = [found.prefix.as_deref(), within.and_then(Path::parent)];
    let places = places.into_iter().flatten();
    places
        .flat_map(|at| [at.join("pfx"), at.to_path_buf()])
        .find(|at| registry::is_there(at))
}

/// None for a folder that holds no program, unless the user said what it is.
fn inspect(found: &Found, proton: bool, choice: &Choice, manifest: &Manifest) -> Option<Game> {
    // An emulator stands among other programs, and is known by its own path.
    let mut inside = match found.kind {
        Some(Kind::Emulator) => programs::Programs::default(),
        _ if matches!(&found.launcher, Launcher::Own(to) if !to.is_empty())
            && found.executable.is_some() =>
        {
            beside(found)
        }
        _ => programs::find(&found.root),
    };
    let kind = choice
        .kind
        .or(found.kind)
        .or_else(|| programs::kind(&inside, proton))?;
    let mut executables = match kind {
        Kind::Windows => std::mem::take(&mut inside.windows),
        Kind::Native => std::mem::take(&mut inside.native),
        Kind::Emulator => Vec::new(),
    };
    let folder = found.root.file_name().unwrap_or_default().to_string_lossy();
    programs::rank(&mut executables, &found.root, &[&found.name, &folder]);
    let listed = (kind == Kind::Windows)
        .then(|| of_manifest(&executables, &found.root, &found.name, manifest))
        .flatten();
    let executable = choice
        .executable
        .clone()
        .filter(|path| path.is_file())
        .or(listed)
        .or_else(|| found.executable.clone())
        .or_else(|| executables.first().cloned());
    if let Some(executable) = &executable
        && !executables.contains(executable)
    {
        executables.insert(0, executable.clone());
    }
    let program = executable
        .as_deref()
        .filter(|_| kind == Kind::Windows)
        .and_then(pe::read);
    let vulkan = match (kind, &executable) {
        (Kind::Native, Some(executable)) => programs::vulkan(executable),
        // Only those that can are looked for (`emulators::KNOWN`).
        (Kind::Emulator, _) => Vulkan::Loaded,
        _ => Vulkan::Absent,
    };
    Some(Game {
        id: found.id.clone(),
        name: found.name.clone(),
        launcher: match (&found.launcher, &executable) {
            (Launcher::Own(to), Some(executable)) if to.is_empty() => {
                Launcher::Own(vec![executable.to_string_lossy().into_owned()])
            }
            (launcher, _) => launcher.clone(),
        },
        sandbox: found.sandbox.clone(),
        root: found.root.clone(),
        kind,
        api: choice
            .api
            .or_else(|| manifest.api(&found.name))
            .or_else(|| program.as_ref()?.api())
            .or_else(|| {
                let executable = executable.as_deref().filter(|_| kind == Kind::Windows)?;
                programs::engine_api(executable)
            }),
        arch: program.map(|p| p.arch),
        anticheat: match kind {
            Kind::Emulator => Vec::new(),
            _ => {
                let there = anticheat::find(&found.root, executable.as_deref());
                there.into_iter().map(String::from).collect()
            }
        },
        vulkan,
        executable,
        executables,
        art: Art::default(),
        played: found.played,
        prefix: prefix(found).filter(|_| kind == Kind::Windows),
        rom: found.rom.clone(),
    })
}

/// A program added by hand, whose folder may hold anything.
fn beside(found: &Found) -> programs::Programs {
    let mut out = programs::Programs::default();
    if let Some(path) = &found.executable {
        match path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            true => out.windows.push(path.clone()),
            false => out.native.push(path.clone()),
        }
    }
    out
}

/// RHI's manifest names the program, or the folder it is in, of games whose files mislead.
fn of_manifest(
    executables: &[std::path::PathBuf],
    root: &Path,
    name: &str,
    manifest: &Manifest,
) -> Option<std::path::PathBuf> {
    if let Some(program) = of_game(&manifest.launch_exe_overrides, name) {
        let program = program.replace('\\', "/");
        let file = program.rsplit('/').next()?;
        return executables
            .iter()
            .find(|e| {
                e.file_name()
                    .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(file))
            })
            .cloned();
    }
    let folder = of_game(&manifest.install_path_overrides, name)?;
    let folder = files::resolve(root, folder).ok()?;
    executables
        .iter()
        .find(|e| e.parent() == Some(&folder))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;
    use crate::base::pe::{Api, Arch, tests::made_up};

    fn steam_game(home: &Path, app: u32, name: &str) -> std::path::PathBuf {
        let apps = home.join(".local/share/Steam/steamapps");
        put(
            apps.join(format!("appmanifest_{app}.acf")),
            &format!(
                "\"AppState\" {{ \"appid\" \"{app}\" \"name\" \"{name}\" \"installdir\" \"{name}\" }}"
            ),
        );
        let folder = apps.join("common").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_windows_game_is_read_and_a_choice_wins() {
        let home = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(home.path());
        let folder = steam_game(home.path(), 7, "Some Game");
        std::fs::write(
            folder.join("SomeGame.exe"),
            made_up(Arch::X64, &["d3d11.dll"], &[]),
        )
        .unwrap();
        std::fs::write(
            folder.join("Other.exe"),
            made_up(Arch::X86, &["d3d9.dll"], &[]),
        )
        .unwrap();
        steam_game(home.path(), 8, "Empty");

        let mut settings = Settings::default();
        let steam = |settings: &Settings| -> Vec<Game> {
            scan(&dirs, settings, &Manifest::default())
                .into_iter()
                .filter(|g| g.id.starts_with("steam:"))
                .collect()
        };
        let games = steam(&settings);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].kind, Kind::Windows);
        assert_eq!(
            (games[0].arch, games[0].api),
            (Some(Arch::X64), Some(Api::Dx11))
        );
        assert_eq!(games[0].executables.len(), 2);

        settings.change("steam:7", |c| c.executable = Some(folder.join("Other.exe")));
        assert_eq!(steam(&settings)[0].api, Some(Api::Dx9));
        settings.change("steam:7", |c| c.api = Some(Api::Dx12));
        assert_eq!(steam(&settings)[0].api, Some(Api::Dx12));
    }

    #[test]
    fn a_game_added_by_hand_is_read_alone() {
        let home = tempfile::tempdir().unwrap();
        let exe = home.path().join("mine/a.exe");
        put(exe.clone(), "");
        put(home.path().join("mine/b.exe"), "");
        let settings = Settings {
            added: vec![Added {
                name: "Mine".into(),
                executable: exe.clone(),
            }],
            ..Settings::default()
        };
        let games = scan(&Dirs::under(home.path()), &settings, &Manifest::default());
        let mine = games.iter().find(|g| g.name == "Mine").unwrap();
        assert_eq!((mine.kind, &mine.executables), (Kind::Windows, &vec![exe]));
    }
}
