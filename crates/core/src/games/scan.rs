use super::art::{Art, Pictures};
use super::{
    Found, Game, Kind, Launcher, Sandbox, Vulkan, anticheat, emulators, heroic, lutris, programs,
    steam,
};
use crate::base::dirs::Dirs;
use crate::base::{files, pe};
use crate::rhi::{Manifest, of_game};
use crate::settings::{Added, Choice, Settings};
use std::collections::BTreeSet;
use std::path::Path;

/// Every game found, by name. Reads the programs of each, so it takes a second or two.
pub fn scan(dirs: &Dirs, settings: &Settings, manifest: &Manifest) -> Vec<Game> {
    let mut found: Vec<(Found, bool)> = settings
        .added
        .iter()
        .filter_map(added)
        .map(|game| (game, false))
        .collect();
    for (root, sandbox) in steam::roots(dirs) {
        let library = steam::games(&root, &sandbox);
        found.extend(library.games.into_iter().map(|game| {
            let proton = matches!(&game.launcher, Launcher::Steam { app, .. }
                if library.to_proton.contains(app));
            (game, proton)
        }));
    }
    let others = [
        heroic::games(dirs),
        lutris::games(dirs),
        emulators::games(dirs),
    ];
    found.extend(others.into_iter().flatten().map(|game| (game, false)));
    let mut seen = BTreeSet::new();
    found.retain(|(game, _)| !manifest.hides(&game.name) && seen.insert(game.id.clone()));

    let art = Pictures::read(dirs);
    let art = &art;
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
                                Game {
                                    art: art.of(&game),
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
    })
}

/// None for a folder that holds no program, unless the user said what it is.
fn inspect(found: &Found, proton: bool, choice: &Choice, manifest: &Manifest) -> Option<Game> {
    // An emulator stands among other programs, and is known by its own path.
    let mut inside = match found.kind {
        Some(Kind::Emulator) => programs::Programs::default(),
        _ if matches!(found.launcher, Launcher::Own(_)) => beside(found),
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
        // Each of the four draws with Vulkan, by default or by a setting.
        (Kind::Emulator, _) => Vulkan::Loaded,
        _ => Vulkan::Absent,
    };
    Some(Game {
        id: found.id.clone(),
        name: found.name.clone(),
        launcher: found.launcher.clone(),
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
            _ => anticheat::find(&found.root, executable.as_deref()),
        },
        vulkan,
        executable,
        executables,
        art: Art::default(),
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

#[cfg(all(test, target_os = "linux"))]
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
