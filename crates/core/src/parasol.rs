//! What the interface shows and asks for. Everything here may read the disk or the network, so it
//! is called off the window's thread.

use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::pe::Arch;
use crate::base::process;
use crate::games::{Game, Kind, Launcher, Sandbox, Vulkan, scan, steam};
use crate::install::addons::{self, Profile};
use crate::install::folder::Folder;
use crate::install::launch::{self, Native, Wanted};
use crate::install::presets::{self, Preset};
use crate::install::shaders::{Setup, Store};
use crate::install::{Component, OWN, dlss, native, optiscaler, windows};
use crate::rhi::{Data, Download, of_game};
use crate::settings::{Added, Choice, Settings};
use crate::sources::addons::{Addon, Addons, Platform, Source};
use crate::sources::luma::Luma;
use crate::sources::packs::{HEADERS, Pack, Packs, with_required};
use crate::sources::renodx::{Catalogue, Mod};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The lists, as last read.
#[derive(Clone)]
struct Lists {
    data: Data,
    mods: Catalogue,
    luma: Luma,
    packs: Packs,
    addons: Addons,
    /// The newest version of each component, once asked for.
    latest: BTreeMap<Component, String>,
}

struct Known {
    settings: Settings,
    lists: Lists,
}

pub struct Parasol {
    pub dirs: Dirs,
    known: Mutex<Known>,
}

/// One of the things that can be put in a Windows game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub component: Component,
    pub about: String,
    pub version: Option<String>,
    /// A newer version than the one installed.
    pub update: Option<String>,
    /// Why it cannot be installed now.
    pub blocked: Option<String>,
    /// Where it is had from, when Parasol cannot download it.
    pub page: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackState {
    pub pack: Pack,
    pub is_on: bool,
    /// Already downloaded, for this game or another.
    pub is_kept: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddonState {
    pub component: Component,
    pub name: String,
    pub about: String,
    pub page: Option<String>,
    pub version: Option<String>,
    pub update: Option<String>,
}

/// An add-on that every profile of the native ReShade shares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedAddon {
    pub file: String,
    pub is_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DlssState {
    pub kind: dlss::Kind,
    pub version: Option<String>,
    /// The game's own is kept aside.
    pub is_swapped: bool,
    pub versions: Vec<Download>,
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
    /// Of a Windows game.
    pub parts: Vec<Part>,
    /// What RHI's list says about the RenoDX mod.
    pub mod_notes: Option<String>,
    /// Whether there is a ReShade to give shaders, add-ons and presets to.
    pub has_reshade: bool,
    pub packs: Vec<PackState>,
    pub addons: Vec<AddonState>,
    pub shared_addons: Vec<SharedAddon>,
    pub presets: Vec<Preset>,
    pub dlss: Vec<DlssState>,
    /// OptiScaler's, once it is installed.
    pub settings: Vec<optiscaler::Setting>,
    pub warnings: Vec<String>,
    pub notes: Option<String>,
    pub launch: Launch,
    /// Of the launcher this game is in; none for a Windows game.
    pub native: Option<native::Status>,
    pub native_on: bool,
    /// The native ReShade's profile, when it is not the one it gives the game itself.
    pub profile: Option<String>,
    /// Steam's launch options with the native ReShade switched the other way, to paste into Steam
    /// while it runs.
    pub switched: Option<String>,
    pub has_loaded: bool,
}

fn platform(game: &Game) -> Platform {
    match game.kind {
        Kind::Windows => Platform::Windows,
        Kind::Native | Kind::Emulator => Platform::Native,
    }
}

impl Parasol {
    pub fn new(dirs: Dirs) -> Result<Self> {
        let cache = &dirs.cache;
        let known = Known {
            settings: Settings::load(&dirs.config)?,
            lists: Lists {
                data: Data::load(cache),
                mods: Catalogue::load(cache),
                luma: Luma::load(cache),
                packs: Packs::load(cache),
                addons: Addons::load(cache),
                latest: BTreeMap::new(),
            },
        };
        Ok(Self {
            dirs,
            known: Mutex::new(known),
        })
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lists(&self) -> Lists {
        self.known().lists.clone()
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
        let (settings, manifest) = {
            let known = self.known();
            (known.settings.clone(), known.lists.data.manifest.clone())
        };
        scan::scan(&self.dirs, &settings, &manifest)
    }

    /// The lists and the newest versions, from the network. What fails is told, and what was
    /// known stays.
    pub fn refresh(&self) -> Vec<String> {
        let cache = &self.dirs.cache;
        let mut lists = self.lists();
        let mut latest = BTreeMap::new();
        let Lists {
            data,
            mods,
            luma,
            packs,
            addons,
            ..
        } = &mut lists;
        // Each waits on another server, so they are asked at once.
        let mut problems: Vec<Result<()>> = std::thread::scope(|scope| {
            let asked = [
                scope.spawn(|| data.refresh(cache)),
                scope.spawn(|| mods.refresh(cache)),
                scope.spawn(|| luma.refresh(cache)),
                scope.spawn(|| packs.refresh(cache)),
                scope.spawn(|| addons.refresh(cache)),
            ];
            let gone = || Err(Error::format("A list could not be read"));
            asked
                .map(|one| one.join().unwrap_or_else(|_| gone()))
                .into()
        });
        let mut asked = |component, version: Result<String>| {
            problems.push(version.map(|version| {
                latest.insert(component, version);
            }));
        };
        asked(Component::ReShade, windows::latest_reshade());
        asked(
            Component::OptiScaler,
            windows::latest_optiscaler(cache).map(|(v, _)| v),
        );
        asked(
            Component::ReFramework,
            windows::latest_reframework(cache).map(|(v, _)| v),
        );
        if cfg!(target_os = "linux") {
            asked(
                Component::NativeReShade,
                native::latest(cache).map(|(v, _)| v),
            );
        }
        lists.latest.append(&mut latest);
        self.known().lists = lists;
        let mut told: Vec<String> = Vec::new();
        for problem in problems.into_iter().filter_map(Result::err) {
            let text = problem.to_string();
            if !told.contains(&text) {
                told.push(text);
            }
        }
        told
    }

    pub fn native_latest(&self) -> Option<String> {
        let known = self.known();
        known.lists.latest.get(&Component::NativeReShade).cloned()
    }

    fn folder(game: &Game) -> Result<Folder> {
        let folder = game
            .folder()
            .ok_or_else(|| Error::refused("Choose the program this game starts first"))?;
        Ok(Folder::of_game(folder))
    }

    /// The profile a native game is given by name; none for the one ReShade makes up itself.
    fn profile(&self, game: &Game) -> Option<String> {
        let chosen = self.choice(&game.id).profile;
        let is_chosen = chosen.is_some();
        chosen
            .filter(|name| !name.is_empty())
            .or_else(|| match &game.launcher {
                Launcher::Steam { root, app } if !is_chosen => {
                    launch::profile(&steam::launch_options(root, app).ok()?)
                }
                Launcher::Steam { .. } => None,
                // ReShade names these after what the program calls itself, which its files do
                // not tell, and gives every game of an emulator's own list the same one.
                _ => Some(game.name.clone()),
            })
    }

    /// Where ReShade has its settings for a game; none while a Windows game has no ReShade.
    fn setup(&self, game: &Game) -> Result<Option<Setup>> {
        if game.kind == Kind::Windows {
            let Some(folder) = game.folder() else {
                return Ok(None);
            };
            let installed = Folder::of_game(folder).installed()?;
            return Ok(windows::has_reshade(&installed).then(|| Setup::windows(folder)));
        }
        let data = game.sandbox.user_data(&self.dirs);
        let app = match &game.launcher {
            Launcher::Steam { app, .. } => app.as_str(),
            _ => "",
        };
        let profile = self.profile(game);
        let folder = native::profile_folder(&data, profile.as_deref(), &game.root, app);
        let cache = game.sandbox.user_cache(&self.dirs);
        Ok(Some(Setup::native(&folder, &data, &cache)))
    }

    fn some_setup(&self, game: &Game) -> Result<Setup> {
        self.setup(game)?
            .ok_or_else(|| Error::refused("Install ReShade in this game first"))
    }

    fn addon_profile<'a>(&self, game: &Game, setup: &'a Setup) -> Profile<'a> {
        Profile {
            setup,
            shared: game.sandbox.user_data(&self.dirs).join("reshade"),
        }
    }

    /// The packs for a game: the native ReShade comes with crosire's.
    fn packs_for(game: &Game, lists: &Lists) -> Vec<Pack> {
        let mut packs = lists.packs.all(&lists.data.manifest);
        packs.retain(|pack| game.kind == Kind::Windows || pack.id != HEADERS);
        packs
    }

    pub fn status(&self, game: &Game) -> Result<Status> {
        let lists = self.lists();
        let manifest = &lists.data.manifest;
        let is_windows = game.kind == Kind::Windows;
        let installed = match game.folder().filter(|_| is_windows) {
            Some(folder) => Folder::of_game(folder).installed()?,
            None => BTreeMap::new(),
        };
        let runtime = native::Runtime::of(&game.sandbox, &self.dirs);
        let native = match is_windows || cfg!(not(target_os = "linux")) {
            true => None,
            false => Some(runtime.status()?),
        };
        let mut warnings = self.warnings(game);
        if let Some(of_game) =
            of_game(&manifest.install_warnings, &game.name).filter(|_| is_windows)
        {
            let shown = ["reshade", "renodx", "luma", "optiscaler"];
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
        let renodx = lists
            .mods
            .of(&game.name, game.arch, manifest)
            .filter(|_| is_windows);

        let setup = self.setup(game)?;
        let store = Store::of(&game.sandbox, &self.dirs);
        let packs = Self::packs_for(game, &lists);
        let on = setup.as_ref().map(Setup::packs).unwrap_or_default();
        let presets = setup.as_ref().map(|s| presets::all(s, &store, &packs));
        let (own, shared) = match (&setup, is_windows) {
            (Some(setup), false) => {
                let profile = self.addon_profile(game, setup);
                (profile.installed()?.into_iter().collect(), profile.shared())
            }
            _ => (installed.clone(), Vec::new()),
        };
        Ok(Status {
            parts: match is_windows {
                true => self.parts(game, &installed, renodx.as_ref(), &lists),
                false => Vec::new(),
            },
            mod_notes: renodx.and_then(|m| m.notes),
            has_reshade: setup.is_some(),
            packs: packs
                .into_iter()
                .map(|pack| PackState {
                    is_on: on.contains(&pack.id),
                    is_kept: store.has(&pack.id),
                    pack,
                })
                .collect(),
            addons: Self::addons(game, &own, &lists),
            shared_addons: shared
                .into_iter()
                .map(|(file, is_on)| SharedAddon { file, is_on })
                .collect(),
            presets: presets.unwrap_or_default(),
            dlss: match is_windows && game.arch == Some(Arch::X64) {
                true => Self::dlss(game, &lists.data)?,
                false => Vec::new(),
            },
            settings: match game.folder() {
                Some(folder) if installed.contains_key(&Component::OptiScaler) => {
                    optiscaler::read(folder, game.api).unwrap_or_default()
                }
                _ => Vec::new(),
            },
            switched,
            warnings,
            notes,
            native_on: match &launch {
                Launch::Steam { now, .. } => launch::has_native(now),
                _ => self.choice(&game.id).native_reshade,
            },
            launch,
            profile: self.profile(game).filter(|_| !is_windows),
            has_loaded: !is_windows
                && game
                    .executable
                    .as_deref()
                    .is_some_and(|exe| runtime.has_loaded_in(exe)),
            native,
        })
    }

    /// What this game can have. A mod no list has for it is left out, unless it is installed.
    fn parts(
        &self,
        game: &Game,
        installed: &BTreeMap<Component, String>,
        renodx: Option<&Mod>,
        lists: &Lists,
    ) -> Vec<Part> {
        let has = |component| installed.contains_key(&component);
        let part = |component: Component, about: String, blocked: Option<String>| {
            let version = installed.get(&component).cloned();
            let newest = lists.latest.get(&component);
            Part {
                update: newest
                    .filter(|n| version.is_some() && Some(*n) != version.as_ref())
                    .cloned(),
                version,
                component,
                about,
                blocked: game
                    .executable
                    .is_none()
                    .then(|| "Choose the program this game starts first".to_string())
                    .or(blocked),
                page: None,
            }
        };
        let said = |refused: Result<_>| refused.err().map(|e: Error| e.to_string());
        let luma_there = has(Component::Luma);
        let native_there = match &game.launcher {
            Launcher::Steam { root, app } => {
                steam::launch_options(root, app).is_ok_and(|line| launch::has_native(&line))
            }
            _ => false,
        };
        // Wine's Vulkan loads the native one too, and then both would draw.
        let with_native = || {
            native_there.then(|| {
                "Steam's launch options switch the native ReShade on for this game \
                 (RESHADE_ENABLE=1). Take that out first: the two must not load together"
                    .to_string()
            })
        };
        let with_luma = |what: &str| luma_there.then(|| format!("Luma is installed, and {what}"));
        let mut out = vec![part(
            Component::ReShade,
            "Effects over the game's picture, and the add-ons other mods are made of".into(),
            with_luma("brings a ReShade of its own")
                .or_else(with_native)
                .or_else(|| said(self.proxy(game).map(|_| ()))),
        )];

        let mut one = part(
            Component::RenoDx,
            renodx.map_or("No list has a mod for this game any more".into(), |found| {
                let by = found.author.as_ref().map(|by| format!(" by {by}"));
                let state = if found.in_progress {
                    ", still in progress"
                } else {
                    ""
                };
                format!(
                    "HDR and better tone mapping: {}{}{state}",
                    found.name,
                    by.unwrap_or_default()
                )
            }),
            with_luma("changes the same things").or_else(with_native),
        );
        if let Some(found) = renodx.filter(|found| found.download.is_none()) {
            one.page.clone_from(&found.page);
            one.blocked = one
                .blocked
                .or(Some("It is only had from its own page".into()));
        } else if one.version.is_some() && renodx.is_some() {
            // A snapshot has no version to compare, so it can always be fetched again.
            one.update = Some("newest snapshot".into());
        }
        if renodx.is_some() || one.version.is_some() {
            out.push(one);
        }

        let found = lists.luma.of(&game.name, game.arch, &lists.data.manifest);
        let mut one = part(
            Component::Luma,
            "HDR, better scaling and image quality for this game, with a ReShade of its own".into(),
            match () {
                () if has(Component::OptiScaler) => {
                    Some("OptiScaler is loaded by the same file; remove it first".into())
                }
                () if has(Component::ReShade) => Some(
                    "Luma brings its own ReShade; remove the one that is installed first".into(),
                ),
                () => with_native(),
            },
        );
        if let Some(found) = &found {
            one.update = Some(found.version.clone())
                .filter(|new| one.version.as_ref().is_some_and(|now| now != new));
            if found.dgvoodoo.is_some() {
                one.about += ". Brings dgVoodoo, which this DirectX 9 game needs for it";
            }
        }
        if found.is_some() || one.version.is_some() {
            out.push(one);
        }

        if has(Component::ReFramework) || windows::is_re_engine(&game.root) {
            out.push(part(
                Component::ReFramework,
                "Scripts, plugins and VR for Capcom's RE Engine games".into(),
                (game.arch != Some(Arch::X64)).then(|| "It supports 64-bit games only".into()),
            ));
        }
        out.push(part(
            Component::OptiScaler,
            "DLSS, FSR or XeSS in place of the one the game has, and frame generation".into(),
            with_luma("is loaded by the same file")
                .or_else(|| {
                    let small = game.arch != Some(Arch::X64);
                    small.then(|| "It supports 64-bit games only".into())
                })
                .or_else(|| said(windows::optiscaler_proxy(game.api).map(|_| ()))),
        ));
        out
    }

    fn addons(
        game: &Game,
        installed: &BTreeMap<Component, String>,
        lists: &Lists,
    ) -> Vec<AddonState> {
        let listed = lists.addons.all(&lists.data.manifest);
        let newest = lists.latest.get(&Component::NativeReShade);
        let mut out = Vec::new();
        for (component, version) in installed {
            if let Component::Addon(id) = component
                && !listed.iter().any(|addon| addon.id == *id)
            {
                out.push(AddonState {
                    name: component.name().into(),
                    about: match id.starts_with(OWN) {
                        true => "Added by you".into(),
                        false => "Not in the list any more".into(),
                    },
                    page: None,
                    component: component.clone(),
                    version: Some(version.clone()),
                    update: None,
                });
            }
        }
        let fits = listed
            .into_iter()
            .filter(|addon| addon.runs_in(platform(game), game.arch));
        out.extend(fits.map(|addon| {
            let component = Component::Addon(addon.id.clone());
            let version = installed.get(&component).cloned();
            let newest = match addon.source {
                Source::Runtime(_) => newest.filter(|n| Some(*n) != version.as_ref()).cloned(),
                _ => Some("newest".to_string()),
            };
            AddonState {
                update: newest.filter(|_| version.is_some()),
                component,
                name: addon.name,
                about: addon.about,
                page: addon.page,
                version,
            }
        }));
        out.sort_by_key(|addon| addon.version.is_none());
        out
    }

    fn dlss(game: &Game, data: &Data) -> Result<Vec<DlssState>> {
        let swapped = dlss::folder(&game.root).installed()?;
        let found = dlss::find(&game.root).into_iter();
        Ok(found
            .map(|found| {
                let versions = found.kind.versions(&data.dlss).iter();
                DlssState {
                    is_swapped: swapped.contains_key(&Component::Dlss(found.kind)),
                    versions: versions
                        .filter(|v| dlss::fits(found.kind, &v.version, found.version.as_deref()))
                        .cloned()
                        .collect(),
                    kind: found.kind,
                    version: found.version,
                }
            })
            .collect())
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
            return Ok(Wanted {
                dlls: Vec::new(),
                native: match native_on {
                    true => Native::On(self.profile(game)),
                    false => Native::Off,
                },
            });
        }
        let folder = Self::folder(game)?;
        Ok(Wanted {
            dlls: windows::dlls(&folder)?,
            native: match windows::has_reshade(&folder.installed()?) {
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

    pub fn install(&self, game: &Game, component: &Component, replace: bool) -> Result<()> {
        if let Component::Addon(id) = component {
            return self.install_addon(game, id, replace);
        }
        if game.kind != Kind::Windows {
            return Err(Error::refused(format!(
                "{} is for Windows games only",
                component.name()
            )));
        }
        let lists = self.lists();
        let folder = Self::folder(game)?;
        let arch = Self::arch(game)?;
        let cache = &self.dirs.cache;
        Self::check_closed(game)?;
        let installed = folder.installed()?;
        let mods = lists.mods.of(&game.name, game.arch, &lists.data.manifest);
        let parts = self.parts(game, &installed, mods.as_ref(), &lists);
        let part = parts.into_iter().find(|part| part.component == *component);
        if let Some(why) = part.and_then(|part| part.blocked) {
            return Err(Error::refused(why));
        }
        match component {
            Component::ReShade => {
                let proxy = self.proxy(game)?;
                let package = windows::fetch_reshade(cache, arch)?;
                Self::check_closed(game)?;
                windows::place_reshade(&folder, package, &proxy, replace)?;
                self.first_packs(game)
            }
            Component::RenoDx => {
                let url = mods
                    .and_then(|found| found.download)
                    .ok_or_else(|| Error::refused("RenoDX has no download for this game"))?;
                let package = windows::fetch_renodx(&url, arch)?;
                if !windows::has_reshade(&installed) {
                    self.install(game, &Component::ReShade, replace)?;
                }
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::Luma => {
                let found = lists.luma.of(&game.name, game.arch, &lists.data.manifest);
                let found = found.ok_or_else(|| Error::refused("Luma has no mod for this game"))?;
                let package = windows::fetch_luma(cache, &found, arch)?;
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::OptiScaler => {
                let package =
                    windows::fetch_optiscaler(cache, windows::optiscaler_proxy(game.api)?)?;
                Self::check_closed(game)?;
                windows::place_optiscaler(&folder, &package, replace)
            }
            Component::ReFramework => {
                let package = windows::fetch_reframework(cache)?;
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::NativeReShade | Component::Dlss(_) | Component::Addon(_) => Err(
                Error::refused(format!("{} is not installed this way", component.name())),
            ),
        }
    }

    fn arch(game: &Game) -> Result<Arch> {
        match game.kind {
            Kind::Windows => game
                .arch
                .ok_or_else(|| Error::refused("The chosen program is not a Windows program")),
            Kind::Native | Kind::Emulator => Ok(Arch::X64),
        }
    }

    fn install_addon(&self, game: &Game, id: &str, replace: bool) -> Result<()> {
        let lists = self.lists();
        let all = lists.addons.all(&lists.data.manifest);
        let fits = |addon: &&Addon| addon.runs_in(platform(game), game.arch);
        let addon = all
            .iter()
            .filter(fits)
            .find(|addon| addon.id == id)
            .ok_or_else(|| Error::refused("This add-on is not for this game"))?;
        if addon.is_limiter {
            let status = self.addons_in(game)?;
            let other = all.iter().filter(|a| a.is_limiter && a.id != id);
            let other = other
                .filter(|a| status.contains_key(&Component::Addon(a.id.clone())))
                .map(|a| a.name.clone())
                .next();
            if let Some(other) = other {
                return Err(Error::refused(format!(
                    "{other} already limits this game's frames; remove it first"
                )));
            }
        }
        let package = addons::fetch(&self.dirs.cache, addon, Self::arch(game)?)?;
        self.place_addon(game, &Component::Addon(id.into()), &package, replace)
    }

    fn addons_in(&self, game: &Game) -> Result<BTreeMap<Component, String>> {
        match self.setup(game)? {
            None => Ok(BTreeMap::new()),
            Some(_) if game.kind == Kind::Windows => Self::folder(game)?.installed(),
            Some(setup) => {
                let installed = self.addon_profile(game, &setup).installed()?;
                Ok(installed.into_iter().collect())
            }
        }
    }

    fn place_addon(
        &self,
        game: &Game,
        component: &Component,
        package: &crate::install::Package,
        replace: bool,
    ) -> Result<()> {
        Self::check_closed(game)?;
        if game.kind != Kind::Windows {
            let setup = self.some_setup(game)?;
            let profile = self.addon_profile(game, &setup);
            return profile.install(component, package, replace);
        }
        let folder = Self::folder(game)?;
        if !windows::has_reshade(&folder.installed()?) {
            self.install(game, &Component::ReShade, replace)?;
        }
        folder.install(component, package, replace, None)
    }

    /// An add-on from the user's own file. The file itself says which ReShade it is for.
    pub fn add_addon(&self, game: &Game, path: &Path) -> Result<()> {
        let (component, package) = addons::own(path, (platform(game), Self::arch(game)?))?;
        self.place_addon(game, &component, &package, false)
    }

    pub fn switch_shared_addon(&self, game: &Game, file: &str, on: bool) -> Result<()> {
        Self::check_closed(game)?;
        let setup = self.some_setup(game)?;
        self.addon_profile(game, &setup).switch_shared(file, on)
    }

    /// The name RHI's manifest gives for a game that does not load the usual one, else the usual.
    fn proxy(&self, game: &Game) -> Result<String> {
        let known = self.known();
        let set = of_game(&known.lists.data.manifest.dll_name_overrides, &game.name)
            .and_then(|names| names.get("reshade"))
            .filter(|name| name.ends_with(".dll") && !name.contains(['/', '\\']));
        match set {
            Some(set) => Ok(set.clone()),
            None => windows::proxy(game.api).map(String::from),
        }
    }

    pub fn remove(&self, game: &Game, component: &Component) -> Result<()> {
        Self::check_closed(game)?;
        match component {
            Component::Dlss(_) => dlss::folder(&game.root).remove(component),
            Component::Addon(_) if game.kind != Kind::Windows => {
                let setup = self.some_setup(game)?;
                self.addon_profile(game, &setup).remove(component)
            }
            _ => windows::remove(&Self::folder(game)?, component),
        }
    }

    pub fn swap_dlss(&self, game: &Game, kind: dlss::Kind, version: &str) -> Result<()> {
        Self::check_closed(game)?;
        let data = self.lists().data;
        let to = kind.versions(&data.dlss).iter();
        let to = to
            .clone()
            .find(|v| v.version == version)
            .ok_or_else(|| Error::refused(format!("{version} is not in the list")))?;
        let found = dlss::find(&game.root).into_iter().find(|f| f.kind == kind);
        let found = found
            .ok_or_else(|| Error::refused(format!("This game has no {} files", kind.name())))?;
        dlss::swap(&self.dirs.cache, &game.root, &found, to)
    }

    pub fn set_option(&self, game: &Game, setting: &str, choice: usize) -> Result<()> {
        Self::check_closed(game)?;
        let folder = Self::folder(game)?;
        optiscaler::write(folder.root(), game.api, setting, choice)
    }

    pub fn add_preset(&self, game: &Game, path: &Path) -> Result<()> {
        // ReShade writes its settings when the game ends, over what is changed meanwhile.
        Self::check_closed(game)?;
        presets::add(&self.some_setup(game)?, path)
    }

    pub fn choose_preset(&self, game: &Game, file: &str) -> Result<()> {
        Self::check_closed(game)?;
        presets::choose(&self.some_setup(game)?, file)
    }

    /// Those a game starts with, unless its settings name others from an earlier time.
    fn first_packs(&self, game: &Game) -> Result<()> {
        let known = self.some_setup(game)?.packs();
        let ids = match known.is_empty() {
            false => known,
            true => self.default_packs(),
        };
        let what = "ReShade is installed, but not every shader pack is";
        self.link_packs(game, &ids.into_iter().collect())
            .map_err(|e| Error::format(format!("{what}: {e}")))
    }

    fn default_packs(&self) -> Vec<String> {
        let known = self.known();
        let chosen = known.settings.packs.clone();
        chosen.unwrap_or_else(|| {
            let all = known.lists.packs.all(&known.lists.data.manifest);
            let first = all.into_iter().filter(|pack| pack.default);
            first.map(|pack| pack.id).collect()
        })
    }

    /// Links in what can be had: one pack that is gone from the network keeps no other out.
    fn link_packs(&self, game: &Game, chosen: &BTreeSet<String>) -> Result<()> {
        let setup = self.some_setup(game)?;
        let store = Store::of(&game.sandbox, &self.dirs);
        let packs = Self::packs_for(game, &self.lists());
        let mut problem = None;
        let mut ids = with_required(chosen, &packs);
        // A pack that left the lists still works.
        ids.extend(
            chosen
                .iter()
                .filter(|id| !packs.iter().any(|p| p.id == **id))
                .cloned(),
        );
        ids.retain(|id| {
            let pack = packs.iter().find(|pack| pack.id == *id);
            let missing = pack.filter(|_| !store.has(id));
            match missing.map(|pack| store.fetch(pack)) {
                Some(Err(e)) => {
                    problem = Some(e);
                    false
                }
                Some(Ok(_)) => true,
                None => store.has(id),
            }
        });
        Self::check_closed(game)?;
        setup.choose(&store, &ids)?;
        problem.map_or(Ok(()), Err)
    }

    pub fn set_packs(&self, game: &Game, ids: &[String], on: bool) -> Result<()> {
        Self::check_closed(game)?;
        let mut chosen: BTreeSet<String> = self.some_setup(game)?.packs().into_iter().collect();
        match on {
            true => chosen.extend(ids.iter().cloned()),
            false => {
                // The headers are never chosen by the user alone, and go with the last pack.
                chosen.retain(|id| !ids.contains(id));
                if chosen.iter().all(|id| id == HEADERS) && !ids.contains(&HEADERS.to_string()) {
                    chosen.clear();
                }
                let packs = Self::packs_for(game, &self.lists());
                let needed = with_required(&chosen, &packs);
                if let Some(id) = ids.iter().find(|id| needed.contains(id)) {
                    let name = |id: &String| {
                        let pack = packs.iter().find(|pack| pack.id == *id);
                        pack.map_or(id.clone(), |pack| pack.name.clone())
                    };
                    return Err(Error::refused(format!(
                        "The other packs of this game need {}",
                        name(id)
                    )));
                }
            }
        }
        self.link_packs(game, &chosen)
    }

    /// Makes this game's packs the ones every new game starts with.
    pub fn keep_packs_as_default(&self, game: &Game) -> Result<()> {
        let packs = self.some_setup(game)?.packs();
        self.change(|s| s.packs = Some(packs))
    }

    /// Brings every pack that games of this launcher share up to date, and tells how many were not.
    pub fn update_packs(&self, sandbox: &Sandbox) -> Result<usize> {
        let store = Store::of(sandbox, &self.dirs);
        let lists = self.lists();
        let packs = lists.packs.all(&lists.data.manifest);
        let (mut updated, mut failed) = (0, Vec::new());
        for id in store.kept() {
            let Some(pack) = packs.iter().find(|pack| pack.id == id) else {
                continue;
            };
            match store.fetch(pack) {
                Ok(new) => updated += usize::from(new),
                Err(e) => failed.push(format!("{}: {e}", pack.name)),
            }
        }
        match failed.is_empty() {
            true => Ok(updated),
            false => Err(Error::format(format!(
                "{updated} updated, but not these. {}",
                failed.join(". ")
            ))),
        }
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
            if self.some_setup(game)?.is_new() {
                self.first_packs(game)?;
            }
        }
        match &game.launcher {
            Launcher::Steam { .. } => self.write_options(game, Some(on)),
            _ => self.change(|s| s.change(&game.id, |c| c.native_reshade = on)),
        }
    }

    /// Starts a game the way its launcher would.
    pub fn start(&self, game: &Game) -> Result<()> {
        let (command, variables) = match &game.launcher {
            Launcher::Own(command) => {
                let on = self.choice(&game.id).native_reshade;
                let variables = match game.kind {
                    Kind::Windows => Vec::new(),
                    _ => launch::variables(&self.wanted(game, on)?)?,
                };
                (command.clone(), variables)
            }
            _ => (launcher_command(game)?, Vec::new()),
        };
        let is_own = matches!(game.launcher, Launcher::Own(_));
        let sandbox = if is_own {
            &game.sandbox
        } else {
            &Sandbox::None
        };
        let mut command = own_command(&command, sandbox, &variables)?;
        if let Some(folder) = game.folder().filter(|_| is_own) {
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

/// Asks a launcher to start one of its games, by the address it answers to.
fn launcher_command(game: &Game) -> Result<Vec<String>> {
    let mut id = game.id.splitn(3, ':').skip(1);
    let (first, second) = (id.next().unwrap_or_default(), id.next().unwrap_or_default());
    let address = match &game.launcher {
        Launcher::Steam { app, .. } => format!("steam://rungameid/{app}"),
        Launcher::Heroic => {
            let runner = match first {
                "epic" => "legendary",
                "amazon" => "nile",
                "own" => "sideload",
                store => store,
            };
            format!("heroic://launch/{runner}/{second}")
        }
        Launcher::Lutris => format!("lutris:rungame/{first}"),
        Launcher::Own(_) => return Err(Error::refused("There is nothing to start")),
    };
    let program: &[&str] = match (&game.launcher, &game.sandbox) {
        (_, Sandbox::Flatpak(id)) => &["flatpak", "run", id],
        (_, Sandbox::Snap) => &["snap", "run", "steam"],
        (Launcher::Steam { .. }, Sandbox::None) if cfg!(target_os = "linux") => &["steam"],
        _ if cfg!(windows) => &["explorer"],
        _ if cfg!(target_os = "macos") => &["open"],
        _ => &["xdg-open"],
    };
    let program = program.iter().map(ToString::to_string);
    Ok(program.chain([address]).collect())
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
            art: Default::default(),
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
        assert_eq!(status.parts[0].version.as_deref(), Some("1"));
        let moved = parasol.choose(&game, |c| c.kind = Some(Kind::Native));
        assert!(moved.is_err());
        parasol.remove(&game, &Component::ReShade).unwrap();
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
            config.clone(),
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
        let blocked = |line: &str| {
            let text = std::fs::read_to_string(&config).unwrap();
            let old = steam::launch_options(&steam, "5").unwrap();
            std::fs::write(&config, text.replace(&old, line)).unwrap();
            parasol.status(&game).unwrap().parts[0].blocked.clone()
        };
        assert!(blocked("RESHADE_ENABLE=1 %command%").is_some());
        assert_eq!(blocked("mangohud %command%"), None);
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
        parasol.remove(&game, &Component::ReShade).unwrap();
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
        let setup = parasol.some_setup(&game).unwrap();
        assert!(setup.folder().ends_with("configurations/inFamous"));
    }

    fn put_pack(parasol: &Parasol, id: &str) {
        let store = Store::of(&Sandbox::None, &parasol.dirs);
        let at = store.at(id);
        std::fs::create_dir_all(at.join("Shaders")).unwrap();
        std::fs::write(at.join("Shaders/a.fx"), "").unwrap();
        std::fs::write(at.with_extension("json"), "{\"version\": \"1\"}").unwrap();
    }

    #[test]
    fn packs_are_shared_by_games_and_bring_what_they_need() {
        let (home, parasol, root) = setup();
        for id in [HEADERS, "Azen", "SmolbbsoopShaders", "SweetFX"] {
            put_pack(&parasol, id);
        }
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        assert!(!parasol.status(&game).unwrap().has_reshade);
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert!(parasol.set_packs(&game, &ids(&["Azen"]), true).is_err());
        put_reshade(&root);
        parasol.set_packs(&game, &ids(&["Azen"]), true).unwrap();
        let on = || {
            let packs = parasol.status(&game).unwrap().packs;
            let on = packs.into_iter().filter(|p| p.is_on);
            on.map(|p| p.pack.id).collect::<BTreeSet<_>>()
        };
        assert_eq!(
            on(),
            ids(&["Azen", HEADERS, "SmolbbsoopShaders"])
                .into_iter()
                .collect()
        );
        let needed = parasol.set_packs(&game, &ids(&["SmolbbsoopShaders"]), false);
        assert!(needed.unwrap_err().to_string().contains("need"));
        parasol.keep_packs_as_default(&game).unwrap();
        assert_eq!(parasol.default_packs().len(), 3);

        // Another game: links to the same files.
        let second = home.path().join("second");
        std::fs::create_dir(&second).unwrap();
        put_reshade(&second);
        let mut other = game.clone();
        other.executable = Some(second.join("game.exe"));
        parasol.first_packs(&other).unwrap();
        let link = |root: &Path| std::fs::read_link(root.join("reshade-shaders/Packs/Azen"));
        assert_eq!(link(&root).unwrap(), link(&second).unwrap());

        parasol
            .set_packs(&game, &ids(&["Azen", "SmolbbsoopShaders"]), false)
            .unwrap();
        assert!(on().is_empty(), "the headers go with the last pack");
        parasol.remove(&other, &Component::ReShade).unwrap();
        assert!(!second.join("reshade-shaders").exists());
        assert!(Store::of(&Sandbox::None, &parasol.dirs).has("Azen"));
    }

    #[test]
    fn a_native_game_has_shaders_and_addons_of_its_own() {
        use crate::base::elf::tests::made_up;
        let (home, parasol, root) = setup();
        put_pack(&parasol, "SweetFX");
        let mut native = game(&root, Kind::Native, Launcher::Own(vec!["x".into()]));
        native.name = "Kid: A".into();
        parasol
            .set_packs(&native, &["SweetFX".into()], true)
            .unwrap();
        let at = home
            .path()
            .join(".local/share/reshade/configurations/Kid_A");
        assert!(
            at.join("reshade-shaders/Packs/SweetFX/Shaders/a.fx")
                .is_file()
        );
        assert!(!at.join("reshade-shaders/Packs").join(HEADERS).exists());
        let status = parasol.status(&native).unwrap();
        assert!(status.parts.is_empty() && status.has_reshade);
        assert_eq!(status.profile.as_deref(), Some("Kid: A"));
        assert_eq!(status.addons.len(), 10);

        let theirs = home.path().join("mine.addon64");
        std::fs::write(&theirs, made_up()).unwrap();
        parasol.add_addon(&native, &theirs).unwrap();
        let first = &parasol.status(&native).unwrap().addons[0];
        assert_eq!(
            (first.name.as_str(), first.version.is_some()),
            ("mine", true)
        );
        parasol.remove(&native, &first.component).unwrap();
        assert!(!at.join("addons").exists());

        // The same file in a Windows game is refused before anything is written.
        let windows = game(&root, Kind::Windows, Launcher::Heroic);
        put_reshade(&root);
        assert!(parasol.add_addon(&windows, &theirs).is_err());
        assert!(!root.join("mine.addon64").exists());
    }

    #[test]
    fn parts_say_what_keeps_them_out() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        let blocked = |game: &Game, component: Component| {
            let parts = parasol.status(game).unwrap().parts;
            let part = parts.into_iter().find(|p| p.component == component);
            part.map(|part| part.blocked)
        };
        assert_eq!(blocked(&game, Component::ReShade), Some(None));
        assert_eq!(blocked(&game, Component::RenoDx), None);
        assert_eq!(blocked(&game, Component::ReFramework), None);
        std::fs::write(root.join("re_chunk_000.pak"), "").unwrap();
        assert_eq!(blocked(&game, Component::ReFramework), Some(None));
        game.api = Some(Api::Vulkan);
        assert!(blocked(&game, Component::ReShade).unwrap().is_some());
        let refused = parasol.install(&game, &Component::ReShade, false);
        assert!(matches!(refused, Err(Error::Refused(_))));
        game.arch = Some(Arch::X86);
        assert!(blocked(&game, Component::OptiScaler).unwrap().is_some());
    }

    #[test]
    fn each_launcher_is_asked_its_own_way() {
        let (_home, _, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        game.id = "heroic:epic:Fortnite".into();
        let last = |game: &Game| launcher_command(game).unwrap().pop().unwrap();
        assert_eq!(last(&game), "heroic://launch/legendary/Fortnite");
        game.launcher = Launcher::Lutris;
        game.id = "lutris:some-game".into();
        assert_eq!(last(&game), "lutris:rungame/some-game");
        game.launcher = Launcher::Steam {
            root: root.clone(),
            app: "5".into(),
        };
        game.sandbox = Sandbox::Flatpak("com.valvesoftware.Steam".into());
        assert_eq!(
            launcher_command(&game).unwrap(),
            [
                "flatpak",
                "run",
                "com.valvesoftware.Steam",
                "steam://rungameid/5"
            ]
        );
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

    // Every download for real, in scratch homes: `just test-downloads`. They run side by side.

    /// A 64-bit game that RenoDX and Luma have a mod for, once the lists are here.
    fn real_game(name: &str, api: Api) -> (tempfile::TempDir, Parasol, PathBuf, Game) {
        // One cache for all, asked for once: GitHub answers 60 questions an hour.
        static LISTS: std::sync::Once = std::sync::Once::new();
        let (home, mut parasol, root) = setup();
        parasol.dirs.cache =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-downloads");
        LISTS.call_once(|| assert_eq!(parasol.refresh(), Vec::<String>::new()));
        parasol.known().lists = Parasol::new(parasol.dirs.clone()).unwrap().lists();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        game.name = name.into();
        game.api = Some(api);
        (home, parasol, root, game)
    }

    fn left_in(root: &Path) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(root).unwrap().flatten();
        let paths = entries.map(|e| e.path());
        paths.filter(|p| !p.ends_with("game.exe")).collect()
    }

    fn variables(parasol: &Parasol, game: &Game) -> String {
        match parasol.status(game).unwrap().launch {
            Launch::Variables(text) => text,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_reshade_renodx_optiscaler_and_dlss() {
        use crate::base::pe;
        let (_home, parasol, root, game) = real_game("007 First Light", Api::Dx12);
        for component in [Component::RenoDx, Component::OptiScaler] {
            parasol.install(&game, &component, false).unwrap();
        }
        let status = parasol.status(&game).unwrap();
        for one in &status.parts {
            println!("{one:?}");
            assert!(one.version.is_some());
        }
        assert_eq!(
            variables(&parasol, &game),
            "WINEDLLOVERRIDES=dxgi=n,b;d3dcompiler_47=n,b"
        );
        for name in ["dxgi.dll", "ReShade64.dll", "d3dcompiler_47.dll"] {
            let bytes = std::fs::read(root.join(name)).unwrap();
            assert_eq!(pe::arch(&bytes), Some(Arch::X64), "{name}");
        }
        let packs = root.join("reshade-shaders/Packs");
        assert!(packs.join(HEADERS).join("Shaders/ReShade.fxh").is_file());
        assert!(packs.join("Lilium").is_symlink());
        assert_eq!(parasol.update_packs(&Sandbox::None).unwrap(), 0);

        assert_eq!(status.settings.len(), 2);
        parasol.set_option(&game, "Frame generation", 1).unwrap();
        let ini = std::fs::read_to_string(root.join("OptiScaler.ini")).unwrap();
        assert!(ini.contains("LoadReshade=true") && ini.contains("FGOutput=fsrfg"));

        let dll = root.join("nvngx_dlss.dll");
        std::fs::write(&dll, pe::tests::versioned([2, 0, 0, 0])).unwrap();
        let newest = parasol.status(&game).unwrap().dlss[0].versions[0].clone();
        parasol
            .swap_dlss(&game, dlss::Kind::Upscaling, &newest.version)
            .unwrap();
        let state = &parasol.status(&game).unwrap().dlss[0];
        assert!(state.is_swapped);
        assert_eq!(state.version, Some(newest.version));
        let dlss = Component::Dlss(dlss::Kind::Upscaling);
        parasol.remove(&game, &dlss).unwrap();
        assert_eq!(pe::version(&dll).as_deref(), Some("2.0.0"));

        std::fs::remove_file(dll).unwrap();
        std::fs::remove_file(root.join("OptiScaler.ini")).unwrap();
        for component in [Component::OptiScaler, Component::RenoDx, Component::ReShade] {
            parasol.remove(&game, &component).unwrap();
        }
        assert_eq!(left_in(&root), Vec::<PathBuf>::new());
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_luma_reframework_and_the_32_bit_reshade() {
        let (_home, parasol, root, mut game) = real_game("Prey", Api::Dx11);
        std::fs::write(root.join("re_chunk_000.pak"), "").unwrap();
        let both = [Component::Luma, Component::ReFramework];
        for component in &both {
            parasol.install(&game, component, false).unwrap();
        }
        assert_eq!(
            variables(&parasol, &game),
            "WINEDLLOVERRIDES=dxgi=n,b;d3dcompiler_47=n,b;dinput8=n,b"
        );
        for component in &both {
            parasol.remove(&game, component).unwrap();
        }
        std::fs::remove_file(root.join("re_chunk_000.pak")).unwrap();
        assert_eq!(left_in(&root), Vec::<PathBuf>::new());

        game.name = "Vanquish".into();
        (game.arch, game.api) = (Some(Arch::X86), Some(Api::Dx9));
        parasol.install(&game, &Component::Luma, false).unwrap();
        assert_eq!(
            variables(&parasol, &game),
            "WINEDLLOVERRIDES=dxgi=n,b;d3d9=n,b;d3dcompiler_47=n,b"
        );
        parasol.remove(&game, &Component::Luma).unwrap();
        assert_eq!(left_in(&root), Vec::<PathBuf>::new());
        game.name = "Unlisted".into();
        parasol.install(&game, &Component::ReShade, false).unwrap();
        assert!(root.join("d3d9.dll").is_file());
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_every_windows_addon() {
        let (home, parasol, _, game) = real_game("Prey", Api::Dx11);
        let addons = parasol.status(&game).unwrap().addons;
        let failed = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for (nth, part) in addons.chunks(addons.len().div_ceil(6)).enumerate() {
                let (parasol, failed, mut game) = (&parasol, &failed, game.clone());
                let root = home.path().join(format!("game-{nth}"));
                std::fs::create_dir(&root).unwrap();
                put_reshade(&root);
                game.executable = Some(root.join("game.exe"));
                scope.spawn(move || {
                    for addon in part {
                        let done = parasol
                            .install(&game, &addon.component, false)
                            .and_then(|()| parasol.remove(&game, &addon.component));
                        if let Err(e) = done {
                            failed.lock().unwrap().push(format!("{}: {e}", addon.name));
                        }
                    }
                });
            }
        });
        let root = home.path().join("game-0");
        let game = Game {
            executable: Some(root.join("game.exe")),
            ..game
        };
        let limiter = |id: &str| Component::Addon(id.into());
        parasol
            .install(&game, &limiter("relimiter"), false)
            .unwrap();
        let second = parasol.install(&game, &limiter("displaycommanderbypmnoxx"), false);
        assert!(second.unwrap_err().to_string().contains("ReLimiter"));
        assert!(parasol.remove(&game, &Component::ReShade).is_err());
        println!("{} add-ons", addons.len());
        assert_eq!(failed.into_inner().unwrap(), Vec::<String>::new());
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_the_native_reshade_and_its_addons() {
        let (home, parasol, _, mut game) = real_game("Prey", Api::Dx11);
        game.kind = Kind::Native;
        for addon in parasol.status(&game).unwrap().addons {
            parasol.install(&game, &addon.component, false).unwrap();
        }
        let data = home.path().join(".local/share/reshade");
        let files = data.join("configurations/Prey/addons");
        assert_eq!(std::fs::read_dir(files).unwrap().count(), 10);

        let runtime = native::Runtime::of(&Sandbox::Snap, &parasol.dirs);
        parasol.install_native(&Sandbox::Snap).unwrap();
        assert!(runtime.status().unwrap().is_usable());
        let library = home
            .path()
            .join("snap/steam/common/.local/lib/reshade/ReShade64.so");
        assert!(library.is_file());
        parasol.remove_native(&Sandbox::Snap).unwrap();
        assert!(!library.exists());
    }

    /// Third parties move and take down their packs: which ones are gone is told, not failed.
    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_every_shader_pack() {
        let (_home, parasol, _, game) = real_game("Prey", Api::Dx11);
        let packs = Parasol::packs_for(&game, &parasol.lists());
        let store = Store::of(&Sandbox::None, &parasol.dirs);
        let failed = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for part in packs.chunks(packs.len().div_ceil(12)) {
                let (store, failed) = (&store, &failed);
                scope.spawn(move || {
                    for pack in part {
                        if let Err(e) = store.fetch(pack) {
                            failed.lock().unwrap().push(format!("{}: {e}", pack.id));
                        }
                    }
                });
            }
        });
        let failed = failed.into_inner().unwrap();
        println!("{} packs, not to be had: {failed:#?}", packs.len());
        assert!(failed.len() * 10 < packs.len());
        assert!(store.has_effect("SweetFX", "SMAA.fx"));
    }
}
