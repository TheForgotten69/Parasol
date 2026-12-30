//! What the interface shows and asks for. Everything here may read the disk or the network, so it
//! is called off the window's thread.

use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::process;
use crate::games::{Game, Kind, Launcher, Sandbox, Vulkan, scan, steam};
use crate::install::folder::Folder;
use crate::install::launch::{self, Native, Wanted};
use crate::install::{Component, native, windows};
use crate::rhi::{Data, of_game};
use crate::settings::{Added, Choice, Settings};
use crate::sources::renodx::{Catalogue, Mod};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Known {
    settings: Settings,
    data: Option<Data>,
    mods: Catalogue,
    /// The newest version of each component, once asked for.
    latest: BTreeMap<Component, String>,
}

pub struct Parasol {
    pub dirs: Dirs,
    known: Mutex<Known>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub component: Component,
    pub version: Option<String>,
    /// A newer version than the one installed.
    pub update: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launch {
    /// Steam starts it, with these options.
    Steam {
        now: String,
        /// What they should be; the same when nothing is left to do.
        wanted: String,
    },
    /// Another launcher does: the variables to set there, empty when there are none.
    Variables(String),
    /// Parasol starts it.
    Own,
    /// The options cannot be worked out, and why.
    Unclear(String),
}

#[derive(Clone, Debug)]
pub struct Status {
    pub components: Vec<Installed>,
    pub renodx: Option<Mod>,
    pub warnings: Vec<String>,
    pub notes: Option<String>,
    pub launch: Launch,
    /// Of the launcher this game is in; none for a Windows game.
    pub native: Option<native::Status>,
    pub native_on: bool,
    /// Steam's launch options with the native ReShade switched the other way, to paste into Steam
    /// while it runs.
    pub switched: Option<String>,
    pub has_loaded: bool,
}

impl Parasol {
    pub fn new(dirs: Dirs) -> Result<Self> {
        let known = Known {
            settings: Settings::load(&dirs.config)?,
            data: Some(Data::load(&dirs.cache)),
            mods: Catalogue::load(&dirs.cache),
            latest: BTreeMap::new(),
        };
        Ok(Self {
            dirs,
            known: Mutex::new(known),
        })
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn data(&self) -> Data {
        let kept = self.known().data.clone();
        kept.unwrap_or_else(|| Data::load(&self.dirs.cache))
    }

    pub fn choice(&self, id: &str) -> Choice {
        self.known().settings.of(id)
    }

    fn change(&self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut known = self.known();
        let mut settings = known.settings.clone();
        change(&mut settings);
        settings.save(&self.dirs.config)?;
        known.settings = settings;
        Ok(())
    }

    pub fn games(&self) -> Vec<Game> {
        let settings = self.known().settings.clone();
        scan::scan(&self.dirs, &settings, &self.data().manifest)
    }

    /// The lists and the newest versions, from the network. What fails is told, and what was
    /// known stays.
    pub fn refresh(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut data = self.data();
        let mut mods = self.known().mods.clone();
        let cache = &self.dirs.cache;
        let mut note = |done: Result<()>| {
            if let Err(e) = done {
                problems.push(e.to_string());
            }
        };
        note(data.refresh(cache));
        note(mods.refresh(cache));
        let mut latest = BTreeMap::new();
        let mut asked = |component, version: Result<String>| {
            note(version.map(|version| {
                latest.insert(component, version);
            }));
        };
        asked(Component::ReShade, windows::latest_reshade());
        asked(
            Component::OptiScaler,
            windows::latest_optiscaler().map(|(v, _)| v),
        );
        if cfg!(target_os = "linux") {
            asked(Component::NativeReShade, native::latest().map(|(v, _)| v));
        }
        let mut known = self.known();
        known.data = Some(data);
        known.mods = mods;
        known.latest.append(&mut latest);
        problems.dedup();
        problems
    }

    pub fn native_latest(&self) -> Option<String> {
        self.known().latest.get(&Component::NativeReShade).cloned()
    }

    fn folder(game: &Game) -> Result<Folder> {
        let folder = game
            .folder()
            .ok_or_else(|| Error::refused("Choose the program this game starts first"))?;
        Ok(Folder::of_game(folder))
    }

    pub fn status(&self, game: &Game) -> Result<Status> {
        let manifest = self.data().manifest;
        let (latest, mods) = {
            let known = self.known();
            (known.latest.clone(), known.mods.clone())
        };
        let is_windows = game.kind == Kind::Windows;
        let installed = match game.folder().filter(|_| is_windows) {
            Some(folder) => Folder::of_game(folder).installed()?,
            None => BTreeMap::new(),
        };
        let components = Component::WINDOWS
            .iter()
            .filter(|_| is_windows)
            .map(|component| {
                let version = installed.get(component).cloned();
                let newest = latest.get(component).filter(|_| version.is_some());
                Installed {
                    component: *component,
                    update: newest.filter(|n| Some(*n) != version.as_ref()).cloned(),
                    version,
                }
            });
        let runtime = native::Runtime::of(&game.sandbox, &self.dirs);
        let native = match is_windows || cfg!(not(target_os = "linux")) {
            true => None,
            false => Some(runtime.status()?),
        };
        let mut warnings = self.warnings(game);
        if let Some(of_game) =
            of_game(&manifest.install_warnings, &game.name).filter(|_| is_windows)
        {
            let shown = ["reshade", "renodx", "optiscaler"];
            warnings.extend(shown.iter().filter_map(|key| of_game.get(*key).cloned()));
            warnings.dedup();
        }
        let notes = of_game(&manifest.game_notes, &game.name)
            .filter(|_| is_windows)
            .and_then(|note| note.notes.clone());
        let launch = self
            .launch(game)
            .unwrap_or_else(|e| Launch::Unclear(e.to_string()));
        let switched = match (&launch, &game.launcher) {
            (Launch::Steam { now, .. }, Launcher::Steam { .. }) if !is_windows => self
                .wanted(game, !launch::has_native(now))
                .and_then(|wanted| launch::apply(now, &[], &wanted))
                .ok()
                .map(|(line, _)| line),
            _ => None,
        };
        Ok(Status {
            switched,
            components: components.collect(),
            renodx: mods
                .of(&game.name, game.arch, &manifest)
                .filter(|_| is_windows),
            warnings,
            notes,
            native_on: match &launch {
                Launch::Steam { now, .. } => launch::has_native(now),
                _ => self.choice(&game.id).native_reshade,
            },
            launch,
            has_loaded: !is_windows
                && game
                    .executable
                    .as_deref()
                    .is_some_and(|exe| runtime.has_loaded_in(exe)),
            native,
        })
    }

    fn warnings(&self, game: &Game) -> Vec<String> {
        let mut out: Vec<String> = game
            .anticheat
            .iter()
            .map(|name| {
                format!(
                    "This game ships {name}. Changing its files or what it draws can get your \
                     account banned: only do it if you play offline, or accept that risk."
                )
            })
            .collect();
        if game.kind == Kind::Native && game.vulkan == Vulkan::Absent {
            out.push(
                "Nothing in this game's files names Vulkan. The native ReShade does not load in \
                 OpenGL games."
                    .into(),
            );
        }
        out
    }

    /// What the game's launcher should set for what is installed.
    fn wanted(&self, game: &Game, native_on: bool) -> Result<Wanted> {
        if game.kind != Kind::Windows {
            let choice = self.choice(&game.id);
            let profile = choice.profile.or_else(|| {
                // Without one, every game started from an emulator's own list shares a setup.
                (game.kind == Kind::Emulator).then(|| game.name.clone())
            });
            let native = match native_on {
                true => Native::On(profile),
                false => Native::Off,
            };
            return Ok(Wanted {
                dlls: Vec::new(),
                native,
            });
        }
        let folder = Self::folder(game)?;
        let has_reshade = folder.installed()?.contains_key(&Component::ReShade);
        Ok(Wanted {
            dlls: windows::dlls(&folder)?,
            native: match has_reshade {
                true => Native::Never,
                false => Native::Leave,
            },
        })
    }

    fn launch(&self, game: &Game) -> Result<Launch> {
        if cfg!(windows) && game.kind == Kind::Windows {
            return Ok(Launch::Own);
        }
        match &game.launcher {
            Launcher::Steam { root, app } => {
                let now = steam::launch_options(root, app)?;
                let wanted = self.wanted(game, launch::has_native(&now))?;
                let added = self.choice(&game.id).added_dlls;
                let (wanted, _) = launch::apply(&now, &added, &wanted)?;
                Ok(Launch::Steam { now, wanted })
            }
            Launcher::Own(_) if game.kind != Kind::Windows => Ok(Launch::Own),
            _ => {
                let on = game.kind != Kind::Windows;
                let variables = launch::variables(&self.wanted(game, on)?)?;
                let lines = variables
                    .iter()
                    .map(|(name, value)| format!("{name}={value}"));
                Ok(Launch::Variables(lines.collect::<Vec<_>>().join("\n")))
            }
        }
    }

    fn write_options(&self, game: &Game, native_on: Option<bool>) -> Result<()> {
        let Launcher::Steam { root, app } = &game.launcher else {
            return Err(Error::refused("This game is not started by Steam"));
        };
        let now = steam::launch_options(root, app)?;
        let on = native_on.unwrap_or_else(|| launch::has_native(&now));
        let wanted = self.wanted(game, on)?;
        let added = self.choice(&game.id).added_dlls;
        let (line, added) = launch::apply(&now, &added, &wanted)?;
        steam::set_launch_options(root, app, &line)?;
        self.change(|s| s.change(&game.id, |c| c.added_dlls = added))
    }

    /// Brings Steam's launch options in line with what is installed.
    pub fn apply_launch(&self, game: &Game) -> Result<()> {
        self.write_options(game, None)
    }

    fn check_closed(game: &Game) -> Result<()> {
        match game.executable.as_deref().is_some_and(process::running) {
            true => Err(Error::refused(format!("Close {} first", game.name))),
            false => Ok(()),
        }
    }

    pub fn install(&self, game: &Game, component: Component, replace: bool) -> Result<()> {
        if game.kind != Kind::Windows {
            return Err(Error::refused(format!(
                "{} is for Windows games only",
                component.name()
            )));
        }
        let folder = Self::folder(game)?;
        let arch = game
            .arch
            .ok_or_else(|| Error::refused("The chosen program is not a Windows program"))?;
        let cache = &self.dirs.cache;
        Self::check_closed(game)?;
        match component {
            Component::ReShade => {
                let proxy = self.proxy(game)?;
                let package = windows::fetch_reshade(cache, arch)?;
                Self::check_closed(game)?;
                windows::place_reshade(&folder, package, &proxy, replace)
            }
            Component::RenoDx => {
                let manifest = self.data().manifest;
                let found = self.known().mods.of(&game.name, game.arch, &manifest);
                let url = found
                    .and_then(|found| found.download)
                    .ok_or_else(|| Error::refused("RenoDX has no download for this game"))?;
                let package = windows::fetch_renodx(&url, arch)?;
                if !folder.installed()?.contains_key(&Component::ReShade) {
                    self.install(game, Component::ReShade, replace)?;
                }
                Self::check_closed(game)?;
                folder.install(Component::RenoDx, &package, replace, None)
            }
            Component::OptiScaler => {
                if arch != crate::base::pe::Arch::X64 {
                    return Err(Error::refused("OptiScaler supports 64-bit games only"));
                }
                let package =
                    windows::fetch_optiscaler(cache, windows::optiscaler_proxy(game.api)?)?;
                Self::check_closed(game)?;
                windows::place_optiscaler(&folder, &package, replace)
            }
            Component::NativeReShade => Err(Error::refused(
                "The native ReShade is for native games and emulators",
            )),
        }
    }

    /// The name RHI's manifest gives for a game that does not load the usual one, else the usual.
    fn proxy(&self, game: &Game) -> Result<String> {
        let manifest = self.data().manifest;
        let set = of_game(&manifest.dll_name_overrides, &game.name)
            .and_then(|names| names.get("reshade"))
            .filter(|name| name.ends_with(".dll") && !name.contains(['/', '\\']));
        match set {
            Some(set) => Ok(set.clone()),
            None => windows::proxy(game.api).map(String::from),
        }
    }

    pub fn remove(&self, game: &Game, component: Component) -> Result<()> {
        Self::check_closed(game)?;
        windows::remove(&Self::folder(game)?, component)
    }

    pub fn install_native(&self, sandbox: &Sandbox) -> Result<()> {
        let runtime = native::Runtime::of(sandbox, &self.dirs);
        if let native::Status::Theirs(_) = runtime.status()? {
            return Ok(());
        }
        runtime.install(&native::fetch(&self.dirs.cache)?)
    }

    pub fn remove_native(&self, sandbox: &Sandbox) -> Result<()> {
        native::Runtime::of(sandbox, &self.dirs).remove()
    }

    /// Switches the native ReShade on or off for one game, installing it first if needed.
    pub fn set_native(&self, game: &Game, on: bool) -> Result<()> {
        if game.kind == Kind::Windows {
            return Err(Error::refused("Windows games use the Windows ReShade"));
        }
        if on {
            let runtime = native::Runtime::of(&game.sandbox, &self.dirs);
            if !runtime.status()?.is_usable() {
                self.install_native(&game.sandbox)?;
            }
        }
        match &game.launcher {
            Launcher::Steam { .. } => self.write_options(game, Some(on)),
            _ => self.change(|s| s.change(&game.id, |c| c.native_reshade = on)),
        }
    }

    /// Starts an emulator, or a game added by hand.
    pub fn start(&self, game: &Game) -> Result<()> {
        let Launcher::Own(command) = &game.launcher else {
            return Err(Error::refused("Start this game from its launcher"));
        };
        let on = self.choice(&game.id).native_reshade;
        let variables = match game.kind {
            Kind::Windows => Vec::new(),
            _ => launch::variables(&self.wanted(game, on)?)?,
        };
        let mut command = own_command(command, &game.sandbox, &variables)?;
        if let Some(folder) = game.folder() {
            command.current_dir(folder);
        }
        let started = command.spawn();
        let mut child = started.map_err(|e| Error::file(Path::new(command.get_program()), e))?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// What was installed stays where it is, so what decides that place must not move under it.
    pub fn choose(&self, game: &Game, change: impl FnOnce(&mut Choice)) -> Result<()> {
        let before = self.choice(&game.id);
        let mut after = before.clone();
        change(&mut after);
        let moves = (&before.kind, &before.executable, &before.api)
            != (&after.kind, &after.executable, &after.api);
        if moves
            && game.kind == Kind::Windows
            && let Some(folder) = game.folder()
            && !Folder::of_game(folder).installed()?.is_empty()
        {
            return Err(Error::refused(
                "Remove what is installed in this game before changing this",
            ));
        }
        self.change(|s| s.change(&game.id, |c| *c = after))
    }

    pub fn add(&self, executable: &Path) -> Result<()> {
        let name = executable
            .file_stem()
            .ok_or_else(|| Error::refused("Choose the program the game starts"))?;
        let added = Added {
            name: name.to_string_lossy().into_owned(),
            executable: executable.to_path_buf(),
        };
        self.change(|s| {
            s.added.retain(|a| a.executable != added.executable);
            s.added.push(added);
        })
    }

    /// Takes a game added by hand off the list; its files stay.
    pub fn forget(&self, game: &Game) -> Result<()> {
        self.change(|s| {
            s.added.retain(|a| scan::added_id(&a.executable) != game.id);
            s.games.remove(&game.id);
        })
    }

    pub fn is_added(&self, game: &Game) -> bool {
        let known = self.known();
        let mut added = known.settings.added.iter();
        added.any(|a| scan::added_id(&a.executable) == game.id)
    }
}

fn own_command(
    command: &[String],
    sandbox: &Sandbox,
    variables: &[(String, String)],
) -> Result<std::process::Command> {
    let (program, arguments) = command
        .split_first()
        .ok_or_else(|| Error::refused("There is nothing to start"))?;
    let mut out = std::process::Command::new(program);
    // Parasol's own AppImage sets these, and another would take them for its own.
    for name in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
        out.env_remove(name);
    }
    match (sandbox, arguments) {
        // Flatpak hands down no variables unless told to.
        (Sandbox::Flatpak(_), [run, rest @ ..]) => {
            out.arg(run);
            for (name, value) in variables {
                out.arg(format!("--env={name}={value}"));
            }
            out.args(rest);
        }
        _ => {
            out.args(arguments);
            out.envs(variables.iter().map(|(n, v)| (n, v)));
        }
    }
    Ok(out)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::base::pe::{Api, Arch};
    use crate::install::{Package, Payload, Rule};
    use std::path::PathBuf;

    fn game(root: &Path, kind: Kind, launcher: Launcher) -> Game {
        let executable = root.join("game.exe");
        std::fs::write(&executable, "").unwrap();
        Game {
            id: "test".into(),
            name: "Test".into(),
            launcher,
            sandbox: Sandbox::None,
            root: root.to_path_buf(),
            kind,
            executable: Some(executable.clone()),
            executables: vec![executable],
            arch: Some(Arch::X64),
            api: Some(Api::Dx11),
            vulkan: Vulkan::Linked,
            anticheat: vec!["BattlEye"],
        }
    }

    fn setup() -> (tempfile::TempDir, Parasol, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let parasol = Parasol::new(Dirs::under(home.path())).unwrap();
        let root = home.path().join("game");
        std::fs::create_dir(&root).unwrap();
        (home, parasol, root)
    }

    fn put_reshade(root: &Path) {
        let package = Package {
            version: "1".into(),
            files: vec![Payload::new("x", "x", Rule::Owned)],
        };
        windows::place_reshade(&Folder::of_game(root), package, "dxgi.dll", false).unwrap();
    }

    #[test]
    fn what_is_installed_decides_the_variables() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        let status = parasol.status(&game).unwrap();
        assert_eq!(status.launch, Launch::Variables(String::new()));
        assert!(status.warnings[0].contains("BattlEye"));
        assert_eq!(status.native, None);

        put_reshade(&root);
        let status = parasol.status(&game).unwrap();
        assert_eq!(
            status.launch,
            Launch::Variables("WINEDLLOVERRIDES=dxgi=n,b;d3dcompiler_47=n,b".into())
        );
        assert_eq!(status.components[0].version.as_deref(), Some("1"));
        let moved = parasol.choose(&game, |c| c.kind = Some(Kind::Native));
        assert!(moved.is_err());
        parasol.remove(&game, Component::ReShade).unwrap();
        parasol
            .choose(&game, |c| c.kind = Some(Kind::Native))
            .unwrap();
        assert_eq!(parasol.choice("test").kind, Some(Kind::Native));
    }

    #[test]
    fn steam_options_follow_and_go_back() {
        let (home, parasol, root) = setup();
        let steam = home.path().join("steam");
        let config = steam.join("userdata/1/config/localconfig.vdf");
        steam::tests::put(
            config,
            "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"5\" { \"LaunchOptions\" \"mangohud %command%\" } } } } } }",
        );
        let launcher = Launcher::Steam {
            root: steam.clone(),
            app: "5".into(),
        };
        let game = game(&root, Kind::Windows, launcher);
        put_reshade(&root);
        let Launch::Steam { now, wanted } = parasol.status(&game).unwrap().launch else {
            panic!("a Steam game");
        };
        assert_eq!(now, "mangohud %command%");
        assert_eq!(
            wanted,
            "WINEDLLOVERRIDES='dxgi=n,b;d3dcompiler_47=n,b' mangohud %command%"
        );
        // Refused while the real Steam runs, which a test must not depend on.
        if steam::running() {
            assert!(parasol.apply_launch(&game).is_err());
            return;
        }
        parasol.apply_launch(&game).unwrap();
        assert_eq!(steam::launch_options(&steam, "5").unwrap(), wanted);
        parasol.remove(&game, Component::ReShade).unwrap();
        parasol.apply_launch(&game).unwrap();
        assert_eq!(
            steam::launch_options(&steam, "5").unwrap(),
            "mangohud %command%"
        );
    }

    #[test]
    fn an_emulator_gets_its_variables_inside_its_sandbox() {
        let variables = [("RESHADE_ENABLE".to_string(), "1".to_string())];
        let run = ["flatpak", "run", "net.x"].map(String::from);
        let command = own_command(&run, &Sandbox::Flatpak("net.x".into()), &variables).unwrap();
        let arguments: Vec<_> = command.get_args().collect();
        assert_eq!(arguments, ["run", "--env=RESHADE_ENABLE=1", "net.x"]);
    }

    #[test]
    fn an_emulator_has_a_profile_of_its_own() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Emulator, Launcher::Own(vec!["x".into()]));
        game.name = "RPCS3".into();
        let native = |on| parasol.wanted(&game, on).unwrap().native;
        assert_eq!(native(true), Native::On(Some("RPCS3".into())));
        assert_eq!(native(false), Native::Off);
        parasol
            .choose(&game, |c| c.profile = Some("inFamous".into()))
            .unwrap();
        let native = parasol.wanted(&game, true).unwrap().native;
        assert_eq!(native, Native::On(Some("inFamous".into())));
    }

    #[test]
    fn a_game_added_by_hand_can_be_forgotten() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        let executable = root.join("game.exe");
        parasol.add(&executable).unwrap();
        game.id = scan::added_id(&executable);
        assert!(parasol.is_added(&game));
        parasol.forget(&game).unwrap();
        assert!(!parasol.is_added(&game));
    }

    /// Every download for real, in a scratch home: `cargo test -- --ignored real_downloads`.
    #[test]
    #[ignore = "downloads about 180 MB from the projects' own servers"]
    fn real_downloads_install_and_leave_nothing() {
        use crate::base::pe::{self, tests::made_up};
        let (home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        game.name = "007 First Light".into();
        game.api = Some(Api::Dx12);
        std::fs::write(
            root.join("game.exe"),
            made_up(Arch::X64, &["d3d12.dll"], &[]),
        )
        .unwrap();
        assert_eq!(parasol.refresh(), Vec::<String>::new());

        parasol.install(&game, Component::RenoDx, false).unwrap();
        parasol
            .install(&game, Component::OptiScaler, false)
            .unwrap();
        let status = parasol.status(&game).unwrap();
        for one in &status.components {
            println!("{:?}", one);
            assert!(one.version.is_some());
        }
        assert_eq!(
            status.launch,
            Launch::Variables("WINEDLLOVERRIDES=dxgi=n,b;d3dcompiler_47=n,b".into())
        );
        for name in ["dxgi.dll", "ReShade64.dll", "d3dcompiler_47.dll"] {
            let bytes = std::fs::read(root.join(name)).unwrap();
            assert_eq!(pe::arch(&bytes), Some(Arch::X64), "{name}");
        }
        assert!(root.join("reshade-shaders/Shaders/ReShade.fxh").is_file());
        let ini = std::fs::read_to_string(root.join("OptiScaler.ini")).unwrap();
        assert!(ini.contains("LoadReshade=true"));
        for component in [Component::OptiScaler, Component::RenoDx, Component::ReShade] {
            parasol.remove(&game, component).unwrap();
        }
        let left: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "{left:?}");

        parasol
            .install(
                &{
                    let mut old = game.clone();
                    old.name = "Unlisted".into();
                    old.arch = Some(Arch::X86);
                    old.api = Some(Api::Dx9);
                    old
                },
                Component::ReShade,
                false,
            )
            .unwrap();
        assert!(root.join("d3d9.dll").is_file());

        {
            let runtime = native::Runtime::of(&Sandbox::Snap, &parasol.dirs);
            parasol.install_native(&Sandbox::Snap).unwrap();
            println!("{:?}", runtime.status().unwrap());
            assert!(runtime.status().unwrap().is_usable());
            let library = home
                .path()
                .join("snap/steam/common/.local/lib/reshade/ReShade64.so");
            assert!(library.is_file());
            parasol.remove_native(&Sandbox::Snap).unwrap();
            assert!(!library.exists());
        }
    }
}
