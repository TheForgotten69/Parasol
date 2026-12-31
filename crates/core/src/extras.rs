//! What a user picks beyond what most games are given: another version of a component, ready
//! settings, their own DLLs, what the driver is told of DLSS, and pictures.

use crate::base::error::{Error, Result};
use crate::base::{files, web};
use crate::games::proton::{self, From, Proton, Runner, Told};
use crate::games::proton_docs::is_name;
use crate::games::{Game, Kind, Launcher, Sandbox, heroic, lutris};
use crate::install::folder::Folder;
use crate::install::nvapi::Render;
use crate::install::{Component, NEWEST, dlss, launch, native, optiscaler, wrappers};
use crate::parasol::{Parasol, own_command};
use crate::rhi::{Data, Preset, of_game};
use crate::sources::grids::{self, Grid, Shape};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

impl Parasol {
    /// The version wanted of a component over the newest: the user's, or the one RHI's list has
    /// for a game that needs an older one.
    pub(crate) fn build_of(
        &self,
        game: &Game,
        component: &Component,
        data: &Data,
    ) -> Option<String> {
        let chosen = self.choice(&game.id).builds.remove(component);
        let listed = || match component {
            Component::ReShade => of_game(&data.manifest.reshade_of, &game.name).cloned(),
            _ => None,
        };
        chosen.or_else(listed).filter(|build| build != NEWEST)
    }

    /// Chooses the version of a component, and installs it where another one is.
    pub fn choose_build(&self, game: &Game, component: &Component, build: &str) -> Result<()> {
        let before = self.choice(&game.id).builds;
        self.change(|s| {
            s.change(&game.id, |c| {
                c.builds.insert(component.clone(), build.into());
            });
        })?;
        let folder = Self::folder(game)?;
        if !folder.installed()?.contains_key(component) {
            return Ok(());
        }
        self.install(game, component, false).inspect_err(|_| {
            // The one that is there still is the one chosen.
            let _ = self.change(|s| s.change(&game.id, |c| c.builds = before));
        })?;
        match *component == Component::OptiScaler && !optiscaler::is_new(&folder)? {
            true => self.forget_preset(game),
            false => Ok(()),
        }
    }

    fn forget_preset(&self, game: &Game) -> Result<()> {
        if let Some(preset) = self.preset_of(game) {
            optiscaler::write_preset(Self::folder(game)?.root(), Some(&preset), None)?;
        }
        self.change(|s| s.change(&game.id, |c| c.optiscaler_preset = None))
    }

    pub(crate) fn preset_of(&self, game: &Game) -> Option<Preset> {
        let id = self.choice(&game.id).optiscaler_preset?;
        let presets = optiscaler::presets(&self.data().presets);
        presets.into_iter().find(|one| one.id == id)
    }

    /// Has OptiScaler follow one of RHI's ready settings, with the files it needs; or none.
    pub fn choose_ready(&self, game: &Game, id: Option<&str>) -> Result<()> {
        Self::check_closed(game)?;
        let folder = Self::folder(game)?;
        if id.is_some() && !optiscaler::is_new(&folder)? {
            return Err(Error::refused(
                "These presets need OptiScaler Nightly. Choose that version first",
            ));
        }
        let before = self.preset_of(game);
        let set =
            |id: Option<String>| self.change(|s| s.change(&game.id, |c| c.optiscaler_preset = id));
        set(id.map(String::from))?;
        let done = self
            .install(game, &Component::OptiScaler, false)
            .and_then(|()| {
                let now = self.preset_of(game);
                optiscaler::write_preset(folder.root(), before.as_ref(), now.as_ref())
            });
        done.inspect_err(|_| {
            let _ = set(before.map(|one| one.id));
        })
    }

    /// How much Lilium's DXVK turns to HDR; its settings are written anew.
    pub fn set_hdr_level(&self, game: &Game, level: usize) -> Result<()> {
        Self::check_closed(game)?;
        let folder = Self::folder(game)?;
        if folder.installed()?.contains_key(&Component::Dxvk) {
            let (_, api) = (wrappers::chain(game.api)?, game.api);
            let api = api.ok_or_else(|| Error::refused("Choose the graphics API first"))?;
            let arch = Self::arch(game)?;
            let package = self.download(|from| wrappers::fetch_dxvk(from, api, arch, level))?;
            wrappers::place_dxvk(&folder, package, game.api, true, false)?;
        }
        self.change(|s| s.change(&game.id, |c| c.hdr_level = Some(level)))
    }

    /// Puts a DLL or `.asi` mod of the user's in a game, with what loads the latter. A file of the
    /// game's own that has its name is kept aside.
    pub fn add_dll(&self, game: &Game, path: &Path, name: Option<&str>) -> Result<()> {
        if game.kind != Kind::Windows {
            return Err(Error::refused("Only Windows games load these"));
        }
        Self::check_closed(game)?;
        let folder = Self::folder(game)?;
        let (component, package) = wrappers::own(path, name, Self::arch(game)?)?;
        let swapped = dlss::folder(&game.root).paths()?;
        for file in &package.files {
            if swapped.contains(&files::resolve(folder.root(), &file.path)?) {
                return Err(Error::refused(format!(
                    "Parasol already replaced {} with another DLSS version. Restore the original \
                     in DLSS / Streamline first.",
                    file.path
                )));
            }
        }
        let has_loader = folder.installed()?.contains_key(&Component::AsiLoader);
        if wrappers::is_asi(path) && !has_loader {
            self.install(game, &Component::AsiLoader, false)?;
        }
        self.noted(game, &component, || {
            folder.install(&component, &package, true, None)
        })
    }

    /// What NVIDIA's driver is told of DLSS in a game, through its launch options.
    pub fn set_render(&self, game: &Game, render: Render) -> Result<()> {
        self.change(|s| s.change(&game.id, |c| c.render = render))?;
        self.follow(game)
    }

    /// Installs a version of the native ReShade for a launcher's games, and keeps to it; none
    /// follows the newest. With `replace`, over one that something else put there.
    pub fn choose_native(
        &self,
        sandbox: &Sandbox,
        version: Option<&str>,
        replace: bool,
    ) -> Result<()> {
        let version = version.map(String::from);
        let package = self.download(|from| native::fetch(from, version.as_deref()))?;
        native::Runtime::of(sandbox, &self.dirs).install(&package, replace)?;
        self.change(|s| s.options.native_reshade = version)
    }

    pub(crate) fn proton_of(&self, game: &Game) -> Option<Proton> {
        if game.kind != Kind::Windows {
            return None;
        }
        let app = || game.id.rsplit(':').next().unwrap_or_default();
        let mut places = Vec::new();
        let runner = match &game.launcher {
            Launcher::Steam { root, app } => {
                return proton::of(root, app, game.prefix.as_deref());
            }
            Launcher::Heroic => heroic::runner(&heroic::config(&self.dirs, &game.sandbox), app()),
            Launcher::Lutris => {
                let place = lutris::Place::of(&self.dirs, &game.sandbox);
                places.push(place.runners());
                lutris::runner(&place, app())
            }
            Launcher::Other { by, .. } => by.runner(&self.dirs, game),
            Launcher::Own(_) => Some(Runner::Wine("Wine".into())),
        }?;
        places.extend(proton::places(&self.dirs));
        Some(Proton::run_by(runner, &places))
    }

    /// The Proton or Wine that runs a Windows game, all it can be told, and what it is told now.
    /// Reads what its makers write of that release, once for each.
    pub fn proton(&self, game: &Game) -> Result<Option<Told>> {
        let Some(proton) = self.proton_of(game) else {
            return Ok(None);
        };
        let (documented, is_read) = match proton.describe(&self.dirs.cache) {
            Ok(documented) => (documented, true),
            Err(_) => (Vec::new(), false),
        };
        let choice = self.choice(&game.id);
        let line = self.options_of(game).transpose()?.unwrap_or_default();
        let mut set: Vec<(String, String, From)> = Vec::new();
        let mut add = |name: String, value: String, from| {
            if !set.iter().any(|(one, ..)| *one == name) {
                set.push((name, value, from));
            }
        };
        for (name, value) in &choice.variables {
            if let Some(value) = value {
                add(name.clone(), value.clone(), From::Launch);
            }
        }
        for (name, value) in launch::variables_in(&line)? {
            // Parasol's own that is wanted no more is there until the options are written.
            let is_going = choice.variables.get(&name) == Some(&None)
                || choice.added_dlls.contains(&name)
                    && !launch::is_kept(&name)
                    && !(launch::is_of_hdr(&name) && choice.hdr == Some(true));
            if !is_going {
                add(name, value, From::Launch);
            }
        }
        let config = game.sandbox.user_config(&self.dirs);
        for (name, value, from) in proton.kept_settings(&config, game.steam_app()) {
            add(name, value, from);
        }
        Ok(Some(Told {
            settings: proton.settings(documented, set),
            is_read,
            proton,
        }))
    }

    /// Sets a variable in a game's launch options, or with no value leaves it as it is without.
    pub fn set_variable(&self, game: &Game, name: &str, value: Option<&str>) -> Result<()> {
        if !is_name(name) || launch::is_kept(name) {
            return Err(Error::refused(format!("{name} is not set here")));
        }
        if launch::is_of_hdr(name) && self.choice(&game.id).hdr == Some(true) {
            return Err(Error::refused(
                "HDR on launch requires this. Turn off HDR on launch first",
            ));
        }
        let value = value.map(str::trim).filter(|value| !value.is_empty());
        if value.is_some_and(|value| value.contains(['\n', '\r', '\0'])) {
            return Err(Error::refused("A variable must fit on one line"));
        }
        self.change(|s| {
            s.change(&game.id, |c| {
                c.variables.insert(name.into(), value.map(String::from));
            });
        })?;
        self.follow(game)
    }

    pub fn has_tool(&self, tool: proton::Tool) -> bool {
        tool.command(&self.dirs).is_some()
    }

    /// Opens ProtonPlus, or Protontricks on the game.
    pub fn open_tool(&self, tool: proton::Tool, game: &Game) -> Result<()> {
        let mut command = tool
            .command(&self.dirs)
            .ok_or_else(|| Error::refused(format!("{} is not installed", tool.name())))?;
        let mut variables = Vec::new();
        if tool == proton::Tool::Tricks {
            let Launcher::Steam { root, app } = &game.launcher else {
                return Err(Error::refused("Protontricks is for Steam games"));
            };
            if game.prefix.is_none() {
                return Err(Error::refused(
                    "Start the game once so Proton can create its folder",
                ));
            }
            command.extend(["--no-term", app, "--gui"].map(String::from));
            // Else it asks which, where there are several.
            variables.push(("STEAM_DIR".into(), root.to_string_lossy().into_owned()));
        }
        let sandbox = match command[0].as_str() {
            "flatpak" => Sandbox::Flatpak(command[2].clone()),
            _ => Sandbox::None,
        };
        let mut command = own_command(&command, &sandbox, &variables)?;
        // It goes on when Parasol is stopped from a terminal.
        let started = command.process_group(0).spawn();
        let mut child = started.map_err(|e| Error::file(Path::new(command.get_program()), e))?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// The names of what is installed in a game, to find it by.
    pub fn mods_in(&self, game: &Game) -> Vec<String> {
        if !self.is_modded(game) {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        if game.kind != Kind::Windows {
            out.push(Component::ReShade.name().into());
        }
        let installed = self.addons_in(game).unwrap_or_default();
        out.extend(installed.keys().map(|one| one.name().to_string()));
        if let Some(folder) = game.folder().filter(|_| game.kind == Kind::Windows) {
            let there = Folder::of_game(folder).installed().unwrap_or_default();
            out.extend(there.keys().map(|one| one.name().to_string()));
        }
        out.sort();
        out.dedup();
        out
    }

    /// Writes what only the user may read, or forgets it.
    pub(crate) fn keep_secret(at: &Path, secret: Option<&str>) -> Result<()> {
        let Some(secret) = secret else {
            return files::remove(at);
        };
        files::write(at, b"")?;
        let own = Permissions::from_mode(0o600);
        std::fs::set_permissions(at, own).map_err(|e| Error::file(at, e))?;
        std::fs::write(at, secret).map_err(|e| Error::file(at, e))
    }

    fn grid_key_at(&self) -> PathBuf {
        self.dirs.config.join("steamgriddb-key")
    }

    fn grid_key(&self) -> Option<String> {
        let key = std::fs::read_to_string(self.grid_key_at()).ok()?;
        Some(key.trim().to_string()).filter(|key| !key.is_empty())
    }

    pub fn has_grid_key(&self) -> bool {
        self.grid_key().is_some()
    }

    /// Kept once SteamGridDB takes it; none forgets it.
    pub fn keep_grid_key(&self, key: Option<&str>) -> Result<()> {
        let key = key.map(str::trim).filter(|key| !key.is_empty());
        if let Some(key) = key {
            if !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(Error::refused("This is not a SteamGridDB key"));
            }
            grids::check(key)?;
        }
        Self::keep_secret(&self.grid_key_at(), key)
    }

    /// Pictures of a game others made.
    pub fn grids(&self, game: &Game, shape: Shape) -> Result<Vec<Grid>> {
        let key = self.grid_key().ok_or_else(|| {
            Error::refused("First add your SteamGridDB key in Settings › Accounts & Data")
        })?;
        let app = self.app_of(game);
        grids::find(&self.dirs.cache, &key, app.as_deref(), &game.name, shape)
    }

    /// Makes one of them the game's cover or banner. It is kept with the user's data, as what is
    /// only cached may go at any time.
    pub fn choose_grid(&self, game: &Game, shape: Shape, url: &str) -> Result<()> {
        let bytes = web::bytes(url)?;
        let end = match () {
            () if bytes.starts_with(b"\x89PNG") => "png",
            () if bytes.starts_with(b"\xff\xd8\xff") => "jpg",
            () => {
                return Err(Error::format("SteamGridDB did not return an image"));
            }
        };
        let name = format!("{}.{end}", &files::sha256(&bytes)[..32]);
        let to = self.dirs.data.join("artwork").join(name);
        files::write(&to, &bytes)?;
        self.choose(game, |choice| match shape {
            Shape::Cover => choice.cover = Some(to),
            Shape::Banner => choice.banner = Some(to),
        })
    }

    /// The best liked of each a game lacks; none without a key.
    pub(crate) fn missing_grids(&self, game: &Game) -> (Option<PathBuf>, Option<PathBuf>) {
        let get = |now: &Option<PathBuf>, shape| {
            if now.is_some() || !self.has_grid_key() {
                return None;
            }
            let found = self.grids(game, shape).ok()?.into_iter().next()?;
            web::first_picture(&self.dirs.cache, &[found.url])
        };
        (
            get(&game.art.cover, Shape::Cover),
            get(&game.art.hero, Shape::Banner),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::pe::{Api, Arch, tests::made_up};
    use crate::games::steam::tests::put;
    use crate::install::nvapi::Scale;
    use crate::install::{NIGHTLY, Package, Payload, Rule};
    use crate::parasol::Launch;
    use crate::parasol::tests::{game, put_reshade, setup};

    fn put_optiscaler(root: &Path, is_new: bool) {
        let more = if is_new {
            "OptiScaler/libxess.dll"
        } else {
            "libxess.dll"
        };
        let ini = "[FrameGen]\r\nEnabled=auto\r\nFGInput=auto\r\n";
        let package = Package {
            version: "1".into(),
            files: vec![
                Payload::new("dxgi.dll", "o", Rule::Owned),
                Payload::new(more, "x", Rule::Owned),
                Payload::new(optiscaler::INI, ini, Rule::Seed),
            ],
        };
        let folder = Folder::of_game(root);
        let optiscaler = Component::OptiScaler;
        folder.install(&optiscaler, &package, false, None).unwrap();
    }

    #[test]
    fn a_version_is_the_users_or_the_lists_or_the_newest() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        let build = |game: &Game| parasol.build_of(game, &Component::ReShade, &parasol.data());
        assert_eq!(build(&game), None);
        game.name = "Max Payne 3".into();
        assert_eq!(build(&game).as_deref(), Some("6.4.1"));
        for (chosen, is) in [(NIGHTLY, Some(NIGHTLY)), (NEWEST, None)] {
            parasol
                .choose_build(&game, &Component::ReShade, chosen)
                .unwrap();
            assert_eq!(build(&game).as_deref(), is);
        }
    }

    #[test]
    fn an_older_version_kept_to_is_not_told_to_be_old() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        put_reshade(&root);
        parasol.know_latest(Component::ReShade, "6.9.1");
        let old = || {
            let status = parasol.status(&game).unwrap();
            let part = status
                .parts
                .into_iter()
                .find(|p| p.component == Component::ReShade);
            part.unwrap().update
        };
        assert_eq!(old().as_deref(), Some("6.9.1"));
        for (build, update) in [("1", None), ("6.4.1", Some("6.4.1")), (NIGHTLY, None)] {
            let builds = [(Component::ReShade, build.to_string())].into();
            parasol.choose(&game, |c| c.builds = builds).unwrap();
            assert_eq!(old().as_deref(), update, "{build}");
        }
    }

    #[test]
    fn ready_settings_need_the_nightly() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        put_optiscaler(&root, false);
        let ready = parasol.status(&game).unwrap().ready;
        assert_eq!(ready.len(), 2, "{ready:?}");
        assert!(ready.iter().all(|one| !one.can_choose));
        let refused = parasol.choose_ready(&game, Some("RealDlssFg")).unwrap_err();
        assert!(refused.to_string().contains("Nightly"));
        assert_eq!(parasol.choice(&game.id).optiscaler_preset, None);
        put_optiscaler(&root, true);
        assert!(parasol.status(&game).unwrap().ready[0].can_choose);
    }

    #[test]
    fn the_drivers_settings_are_in_the_line_for_the_game() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Own(vec!["true".into()]));
        let render = Render {
            scale: Some(Scale::Quality),
            ..Render::default()
        };
        parasol.set_render(&game, render).unwrap();
        let started = parasol.starter(&game);
        // The program is not a real one, so only the variables wanted are looked at.
        assert!(started.is_err() || started.unwrap().iter().any(|w| w.contains("MODE=quality")));
        assert!(!parasol.choice(&game.id).render.is_empty());
        parasol.reset(&game).unwrap();
        assert!(parasol.choice(&game.id).render.is_empty());
    }

    #[test]
    fn every_windows_game_is_told_things_whatever_starts_it() {
        let (home, parasol, root) = setup();
        let ge = home.path().join("GE");
        put(ge.join("proton"), "'PROTON_LOG'");
        put(
            home.path().join(".config/heroic/GamesConfig/7.json"),
            &format!(
                r#"{{"7": {{"wineVersion": {{"bin": "{}", "name": "x", "type": "proton"}},
                    "enviromentOptions": [{{"key": "PROTON_LOG", "value": "1"}}]}}}}"#,
                ge.join("proton").display()
            ),
        );
        let heroics = Game {
            id: "heroic:gog:7".into(),
            ..game(&root, Kind::Windows, Launcher::Heroic)
        };
        let of = |game: &Game, name: &str| {
            let told = parasol.proton(game).unwrap().unwrap();
            let one = told.settings.into_iter().find(|one| one.said.name == name);
            (told.proton.name, one.and_then(|one| one.value))
        };
        let is = |value: &str| Some((value.to_string(), From::Launch));
        assert_eq!(of(&heroics, "PROTON_LOG"), ("GE".into(), is("1")));

        let own = game(&root, Kind::Windows, Launcher::Own(vec!["x.exe".into()]));
        parasol.set_variable(&own, "DXVK_HUD", Some("fps")).unwrap();
        assert_eq!(of(&own, "DXVK_HUD"), ("Wine".into(), is("fps")));

        let native = game(&root, Kind::Native, Launcher::Heroic);
        assert_eq!(parasol.proton(&native).unwrap(), None);

        // Only Steam has a folder around the prefix.
        let made = root.join("compatdata/7");
        let steam = Launcher::Steam {
            root: root.clone(),
            app: "7".into(),
        };
        let mut steams = game(&root, Kind::Windows, steam);
        assert_eq!(steams.compat_folder(), None);
        steams.prefix = Some(made.join("pfx"));
        assert_eq!(steams.compat_folder(), Some(made.as_path()));
        steams.launcher = Launcher::Heroic;
        assert_eq!(steams.compat_folder(), None);
    }

    #[test]
    fn what_proton_is_told_is_found_where_it_is_set() {
        const DLSS: &str = "PROTON_DLSS_UPGRADE";
        let (home, parasol, root) = setup();
        let steam = home.path().join(".local/share/Steam");
        let ge = steam.join("compatibilitytools.d/GE");
        put(
            ge.join("compatibilitytool.vdf"),
            r#""compatibilitytools" { "compat_tools" { "GE" { "display_name" "GE" } } }"#,
        );
        put(
            ge.join("proton"),
            &format!("(\"{DLSS}\", \"PROTON_HUD\", 'PROTON_LOG', 'PROTON_NEW')"),
        );
        put(ge.join("proton_config.py"), "");
        put(
            ge.join("user_settings.py"),
            "user_settings = {\n  \"PROTON_LOG\": \"1\",\n  #\"WINEDEBUG\": \"x\",\n}",
        );
        put(
            home.path().join(".config/proton/config.ini"),
            "[global]\nPROTON_HUD = 3\nPROTON_LOG=0\n# A = 1\n[steam:7]\nPROTON_HUD=4\n[steam:8]\nPROTON_HUD=5\n",
        );
        put(
            steam.join("config/config.vdf"),
            r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" { "0" { "name" "GE" } } } } } }"#,
        );
        let line = |line: &str| {
            put(
                steam.join("userdata/5/config/localconfig.vdf"),
                &format!(
                    r#""UserLocalConfigStore" {{ "Software" {{ "Valve" {{ "Steam" {{ "apps" {{ "7" {{ "LaunchOptions" "{line}" }} }} }} }} }} }}"#
                ),
            );
        };
        let launcher = Launcher::Steam {
            root: steam.clone(),
            app: "7".into(),
        };
        let game = game(&root, Kind::Windows, launcher);
        let now = |name: &str| {
            let told = parasol.proton(&game).unwrap().unwrap();
            let one = told.settings.into_iter().find(|one| one.said.name == name);
            one.and_then(|one| one.value)
        };
        let wanted = || match parasol.status(&game).unwrap().launch {
            Launch::Options { wanted, .. } => wanted,
            other => panic!("{other:?}"),
        };
        let is = |value: &str, from| Some((value.to_string(), from));
        line(&format!("{DLSS}=310.2 PROTON_TYPED=1 %command%"));
        assert_eq!(now(DLSS), is("310.2", From::Launch));
        assert_eq!(now("PROTON_HUD"), is("4", From::Game));
        assert_eq!(now("PROTON_LOG"), is("0", From::Games));
        assert_eq!(now("PROTON_NEW"), None);
        let told = parasol.proton(&game).unwrap().unwrap();
        let of = |name: &str| told.settings.iter().find(|one| one.said.name == name);
        assert!(of("PROTON_NEW").unwrap().is_known);
        assert!(!of("PROTON_TYPED").unwrap().is_known);

        let set = |name: &str, value| parasol.set_variable(&game, name, value).unwrap();
        set("PROTON_HUD", Some("5"));
        assert_eq!(now("PROTON_HUD"), is("5", From::Launch));
        assert!(wanted().contains("PROTON_HUD=5"), "{}", wanted());
        // What the user wrote goes too, and what is set elsewhere shows again.
        set(DLSS, None);
        set("PROTON_TYPED", None);
        set("PROTON_HUD", None);
        assert_eq!((now(DLSS), now("PROTON_HUD")), (None, is("4", From::Game)));
        assert_eq!(wanted(), "");
        for name in ["WINEDLLOVERRIDES", "a b", "PROTON_ENABLE_HDR"] {
            assert!(parasol.set_variable(&game, name, Some("1")).is_err());
        }

        // This build has no Wayland driver, and so no HDR.
        let warns = || {
            let warnings = parasol.status(&game).unwrap().warnings;
            warnings.iter().any(|one| one.contains("HDR"))
        };
        assert!(!warns());
        parasol.choose(&game, |c| c.hdr = Some(true)).unwrap();
        assert!(warns());
        let wayland = parasol.set_variable(&game, "PROTON_ENABLE_WAYLAND", Some("0"));
        assert!(wayland.is_err());
    }

    #[test]
    fn what_is_installed_can_be_searched_for() {
        let (home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        game.arch = Some(Arch::X64);
        assert_eq!(parasol.mods_in(&game), Vec::<String>::new());
        put_reshade(&root);
        let dll = home.path().join("Mine.dll");
        std::fs::write(&dll, made_up(Arch::X64, &[], &[])).unwrap();
        parasol.add_dll(&game, &dll, Some("version.dll")).unwrap();
        assert_eq!(parasol.mods_in(&game), ["ReShade", "version.dll"]);
        let status = parasol.status(&game).unwrap();
        assert_eq!(status.dlls[0].0, Component::Dll("version.dll".into()));
        parasol.remove(&game, &status.dlls[0].0).unwrap();
        assert!(!root.join("version.dll").exists());
    }

    #[test]
    fn what_goes_with_dxvk_and_what_does_not() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        let blocked = |game: &Game| {
            let parts = parasol.status(game).unwrap().parts.into_iter();
            let mut parts = parts.filter(|part| part.component == Component::Dxvk);
            parts.next().unwrap().blocked
        };
        assert_eq!(blocked(&game), None);
        game.api = Some(Api::Dx12);
        assert!(blocked(&game).unwrap().contains("DirectX 8 to 11"));
        game.api = Some(Api::Dx11);
        game.name = "Apex Legends".into();
        assert!(blocked(&game).unwrap().contains("ban"));
        game.name = "Test".into();
        put_optiscaler(&root, false);
        assert!(blocked(&game).unwrap().contains("OptiScaler"));
    }

    #[test]
    fn a_key_is_kept_for_the_user_alone() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().join("key");
        Parasol::keep_secret(&at, Some("abc")).unwrap();
        let mode = std::fs::metadata(&at).unwrap().permissions().mode();
        assert_eq!(
            (std::fs::read_to_string(&at).unwrap().as_str(), mode & 0o777),
            ("abc", 0o600)
        );
        Parasol::keep_secret(&at, None).unwrap();
        assert!(!at.exists());
    }
}
