//! What the interface shows and asks for. Everything here may read the disk or the network, so it
//! is called off the window's thread.

use crate::base::desktop::{self, Colours};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::pe::{Api, Arch};
use crate::base::{files, process, registry, version, web};
use crate::games::achievements::{self, Achievement};
use crate::games::art::Art;
use crate::games::others::Other;
use crate::games::proton::Proton;
use crate::games::sessions::{self, Session};
use crate::games::steam::Screenshot;
use crate::games::{
    Game, Kind, Launcher, Sandbox, Vulkan, engine, heroic, lutris, recomp, scan, steam,
};
use crate::install::addons::{self, Profile};
use crate::install::folder::Folder;
use crate::install::launch::{self, Native, Wanted};
use crate::install::presets::{self, Preset};
use crate::install::shaders::{Setup, Store};
use crate::install::{
    Component, NIGHTLY, OWN, Package, dlss, native, optiscaler, windows, wrappers,
};
use crate::journal::{self, Change};
use crate::rhi::{Data, Download, of_game};
use crate::settings::{Added, Choice, Look, Settings, Tune};
use crate::sources::about::{self, About, News};
use crate::sources::addons::{Addon, Addons, DOF_FIX, Platform, Source, needs_dof_fix};
use crate::sources::beat::{self, Beat};
use crate::sources::covers;
use crate::sources::luma::{self, Luma};
use crate::sources::packs::{HEADERS, Pack, Packs, with_required};
use crate::sources::renodx::{Catalogue, Mod};
use crate::sources::sums::{Downloads, Sums};
use crate::sources::tags;
use crate::update;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ScopedJoinHandle;

/// The lists, as last read.
#[derive(Clone)]
struct Lists {
    data: Data,
    mods: Catalogue,
    luma: Luma,
    packs: Packs,
    addons: Addons,
    sums: Sums,
    /// The newest version of each component, as last heard of.
    latest: BTreeMap<Component, String>,
}

impl Lists {
    fn downloads<'a>(&'a self, cache: &'a Path) -> Downloads<'a> {
        let sums = &self.sums;
        Downloads { cache, sums }
    }
}

pub(crate) struct Known {
    pub(crate) settings: Settings,
    lists: Lists,
}

pub struct Parasol {
    pub dirs: Dirs,
    known: Mutex<Known>,
}

/// Words to translate, and what goes in their `{0}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub text: &'static str,
    pub holds: Vec<String>,
}

impl From<&'static str> for Told {
    fn from(text: &'static str) -> Self {
        Self {
            text,
            holds: Vec::new(),
        }
    }
}

/// One of the things that can be put in a Windows game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub component: Component,
    pub about: Told,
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
    /// What it is for (`sources::tags`).
    pub tags: Vec<&'static str>,
}

/// What an add-on is to a game, for those RHI has beside the components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// One of those of which a game has one at most.
    Limiter,
    Recommended,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddonState {
    pub component: Component,
    pub role: Role,
    pub name: String,
    pub about: String,
    pub page: Option<String>,
    pub tags: Vec<&'static str>,
    pub version: Option<String>,
    /// A newer version than the one installed. A file with no version is never told to have one.
    pub update: Option<String>,
    /// It can be downloaded again.
    pub is_listed: bool,
}

/// Something installed that has a newer version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outdated {
    pub game: String,
    pub component: Component,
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
    /// Its launcher starts it, with these options: as Steam writes them, whatever the launcher.
    Options {
        now: String,
        /// What they should be; the same when nothing is left to do.
        wanted: String,
    },
    /// Parasol starts it, with all it needs.
    Own,
    /// The options cannot be worked out, and why.
    Unclear(String),
}

/// The ReShade a game has. Two at once would draw one over the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Off,
    /// The one for Windows, by itself or as Luma's.
    Windows,
    Native,
}

#[derive(Clone, Debug)]
pub struct Status {
    pub reshade: Which,
    /// What goes with the Windows ReShade when that goes, itself included.
    pub on_windows: Vec<Component>,
    /// Why the Windows one cannot be installed, whatever the game has now.
    pub windows_blocked: Option<String>,
    /// Of a Windows game.
    pub parts: Vec<Part>,
    /// What RHI's list says about the RenoDX mod.
    pub mod_notes: Option<String>,
    pub mod_author: Option<String>,
    pub mod_in_progress: bool,
    /// Where RHI's list says more of the game.
    pub notes_page: Option<String>,
    /// Whether Proton gives the game HDR; none where that is not Proton's to do.
    pub hdr: Option<bool>,
    /// What the game is started with; none where the launcher is not Parasol's to tell.
    pub arguments: Option<String>,
    /// Whether there is a ReShade to give shaders, add-ons and presets to.
    pub has_reshade: bool,
    pub packs: Vec<PackState>,
    pub addons: Vec<AddonState>,
    pub shared_addons: Vec<SharedAddon>,
    pub presets: Vec<Preset>,
    pub dlss: Vec<DlssState>,
    /// OptiScaler's, once it is installed.
    pub settings: Vec<optiscaler::Setting>,
    pub ready: Vec<optiscaler::Ready>,
    /// The versions wanted over the newest.
    pub builds: BTreeMap<Component, String>,
    /// The versions of the Windows ReShade to choose from, the newest first.
    pub reshades: Vec<String>,
    pub native_versions: Vec<String>,
    /// The user's own, with their versions.
    pub dlls: Vec<(Component, String)>,
    /// Of `wrappers::LEVELS`, once Lilium's DXVK is installed.
    pub hdr_level: Option<usize>,
    pub warnings: Vec<String>,
    pub notes: Option<String>,
    pub launch: Launch,
    /// Of the launcher this game is in.
    pub native: native::Status,
    /// Why the native ReShade cannot be switched on for it, whatever the game has now.
    pub native_blocked: Option<String>,
    pub native_on: bool,
    /// The native ReShade's profile, when it is not the one it gives the game itself.
    pub profile: Option<String>,
    /// Steam's launch options with the native ReShade switched the other way, to paste into Steam
    /// while it runs.
    pub switched: Option<String>,
    pub has_loaded: bool,
}

impl Status {
    /// Whether anything is installed for this game.
    pub fn is_modded(&self) -> bool {
        let has_part = self.parts.iter().any(|p| p.version.is_some());
        self.native_on || has_part || !self.dlls.is_empty()
    }

    /// What `install` would bring to a newer version.
    pub fn outdated(&self) -> Vec<Component> {
        let parts = self.parts.iter().filter(|p| p.is_outdated());
        let addons = self.addons.iter().filter(|a| a.update.is_some());
        parts
            .map(|p| p.component.clone())
            .chain(addons.map(|a| a.component.clone()))
            .collect()
    }
}

impl Part {
    pub fn is_outdated(&self) -> bool {
        self.update.is_some() && self.blocked.is_none()
    }
}

/// A mod in one of the lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub game: String,
    /// The project it is of.
    pub by: &'static str,
    pub author: Option<String>,
    pub in_progress: bool,
    pub page: Option<String>,
}

const NO_HDR: &str = "HDR on launch does not work with the Proton version this game uses. Choose \
                      GE-Proton or Proton-CachyOS for this game. You can install either with \
                      ProtonPlus.";
const BOTH_HDR: &str = "RenoDX and DXVK HDR both convert the image to HDR. Remove the other one \
                        first";
/// The first a game can have is the one Tune gives it.
const HDR_MODS: [Component; 2] = [Component::RenoDx, Component::Luma];
const NO_RENODX: &str = "No RenoDX mod available for this game";

/// How many questions GitHub is asked at a time.
const AT_ONCE: usize = 8;

fn joined(asked: ScopedJoinHandle<'_, Result<()>>) -> Result<()> {
    let gone = |_| Err(Error::format("Could not read a list"));
    asked.join().unwrap_or_else(gone)
}

/// The newest version of each component, as last heard of.
fn newest_kept(cache: &Path, sums: &Sums) -> BTreeMap<Component, String> {
    let reframework = web::kept_release(cache, windows::REFRAMEWORK);
    let all = [
        (Component::ReShade, windows::newest_reshade(sums)),
        (
            Component::OptiScaler,
            windows::kept_optiscaler(cache, false),
        ),
        (
            Component::ReFramework,
            reframework.as_ref().map(windows::reframework_version),
        ),
        (
            Component::NativeReShade,
            native::versions(cache).into_iter().next(),
        ),
    ];
    let known = all.into_iter();
    known
        .filter_map(|(component, version)| Some((component, version?)))
        .collect()
}

fn renodx_of(game: &Game, lists: &Lists) -> Option<Mod> {
    let engine = engine::of(game);
    let manifest = &lists.data.manifest;
    lists
        .mods
        .of(&game.name, game.arch, engine.as_deref(), manifest)
}

impl Parasol {
    pub fn new(dirs: Dirs) -> Result<Self> {
        let cache = &dirs.cache;
        let sums = Sums::load(cache);
        let known = Known {
            settings: Settings::load(&dirs.config)?,
            lists: Lists {
                data: Data::load(cache),
                mods: Catalogue::load(cache),
                luma: Luma::load(cache),
                packs: Packs::load(cache),
                addons: Addons::load(cache),
                latest: newest_kept(cache, &sums),
                sums,
            },
        };
        let parasol = Self {
            dirs,
            known: Mutex::new(known),
        };
        parasol.read_token();
        Ok(parasol)
    }

    pub(crate) fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lists(&self) -> Lists {
        self.known().lists.clone()
    }

    /// Downloads something with the checksums known now.
    pub(crate) fn download<T>(&self, get: impl FnOnce(Downloads) -> Result<T>) -> Result<T> {
        get(self.lists().downloads(&self.dirs.cache))
    }

    pub(crate) fn data(&self) -> Data {
        self.known().lists.data.clone()
    }

    pub fn choice(&self, id: &str) -> Choice {
        self.known().settings.of(id)
    }

    /// Another Parasol may have changed the settings since they were read here.
    pub(crate) fn change(&self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut known = self.known();
        let _one = files::Held::wait(&self.dirs.config.join("lock"))?;
        let mut settings = Settings::load(&self.dirs.config)?;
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

    fn games_at(&self) -> PathBuf {
        self.dirs.cache.join("games.json")
    }

    /// The games of the last scan that are there still, to show until the next is done.
    pub fn kept_games(&self) -> Vec<Game> {
        // Another version of Parasol may have written it: it is of no use then, and no problem.
        let kept: Option<Vec<Game>> = files::read_json(&self.games_at()).ok().flatten();
        let mut kept = kept.unwrap_or_default();
        kept.retain(|game| game.root.is_dir());
        kept
    }

    pub fn keep_games(&self, games: &[Arc<Game>]) -> Result<()> {
        let games: Vec<&Game> = games.iter().map(Arc::as_ref).collect();
        files::write_json(&self.games_at(), &games)
    }

    /// The lists and the newest versions, from the network. What fails is told, and what was
    /// known stays.
    pub fn refresh(&self) -> Vec<String> {
        let cache = &self.dirs.cache;
        let mut lists = self.lists();
        let Lists {
            data,
            mods,
            packs,
            addons,
            sums,
            ..
        } = &mut lists;
        // Each waits on another server, so they are asked at once.
        let mut problems: Vec<Result<()>> = std::thread::scope(|scope| {
            let asked = [
                scope.spawn(|| data.refresh(cache)),
                scope.spawn(|| mods.refresh(cache)),
                scope.spawn(|| packs.refresh(cache)),
                scope.spawn(|| addons.refresh(cache)),
                scope.spawn(|| sums.refresh(cache)),
            ];
            asked.map(joined).into()
        });
        // The lists just read tell which releases are of use.
        let releases: Vec<String> = self.releases_of_use(&lists).into_iter().collect();
        for some in releases.chunks(AT_ONCE) {
            std::thread::scope(|scope| {
                let asked = some.iter().map(|url| scope.spawn(|| web::ask(cache, url)));
                let asked: Vec<_> = asked.collect();
                problems.extend(asked.into_iter().map(joined));
            });
        }
        lists.luma = Luma::load(cache);
        lists.latest = newest_kept(cache, &lists.sums);
        self.known().lists = lists;
        let mut told: Vec<String> = Vec::new();
        if web::is_token_refused() {
            told.push(
                "GitHub no longer accepts your token. Checks still work without it, but you may \
                 reach the GitHub limit sooner. Add a new token in Settings › Accounts & Data."
                    .into(),
            );
        }
        for problem in problems.into_iter().filter_map(Result::err) {
            let text = problem.to_string();
            if !told.contains(&text) {
                told.push(text);
            }
        }
        told
    }

    /// GitHub's addresses of the releases that tell what is new: of each component, and of the mods
    /// and add-ons the games have.
    fn releases_of_use(&self, lists: &Lists) -> BTreeSet<String> {
        let cache = &self.dirs.cache;
        let mut out = BTreeSet::from([
            luma::RELEASE.to_string(),
            windows::REFRAMEWORK.to_string(),
            web::releases_of(windows::optiscaler_from(false)),
            web::releases_of(native::REPOSITORY),
        ]);
        if update::image().is_some() {
            out.insert(web::releases_of(update::REPOSITORY));
        }
        let is_nightly =
            |c: &Choice| c.builds.get(&Component::OptiScaler).map(String::as_str) == Some(NIGHTLY);
        if self.known().settings.games.values().any(is_nightly) {
            out.insert(web::releases_of(windows::optiscaler_from(true)));
        }
        let once_asked = [wrappers::DXVK, wrappers::ASI_LOADER].into_iter();
        let once_asked = once_asked.filter(|url| web::kept_release(cache, url).is_some());
        out.extend(once_asked.map(String::from));
        let addons = lists.addons.all(&lists.data.manifest);
        // None are kept before the first scan is done.
        let games = Some(self.kept_games()).filter(|kept| !kept.is_empty());
        for game in games.unwrap_or_else(|| self.games()) {
            let parts = Self::folder(&game).and_then(|folder| folder.installed());
            let parts = parts.unwrap_or_default();
            for (one, url) in [
                (Component::Dxvk, wrappers::DXVK),
                (Component::AsiLoader, wrappers::ASI_LOADER),
            ] {
                if parts.contains_key(&one) {
                    out.insert(url.into());
                }
            }
            let Ok(installed) = self.addons_in(&game) else {
                continue;
            };
            if installed.contains_key(&Component::RenoDx) {
                let url = renodx_of(&game, lists).and_then(|found| found.download);
                out.extend(url.and_then(|url| lists.sums.told_at(&url)));
            }
            let there = |one: &&Addon| installed.contains_key(&Component::Addon(one.id.clone()));
            let told_at = addons.iter().filter(there);
            out.extend(told_at.filter_map(|one| one.source.told_at(&lists.sums, game.arch)));
        }
        out
    }

    /// The version of the native ReShade that a launcher's games have, or are to have; none for
    /// the newest. Its own add-ons are to be of the same.
    fn native_version(&self, sandbox: &Sandbox) -> Option<String> {
        let there = native::Runtime::of(sandbox, &self.dirs).version();
        there.or_else(|| self.options().native_reshade)
    }

    pub fn native_latest(&self) -> Option<String> {
        let known = self.known();
        let chosen = known.settings.options.native_reshade.clone();
        chosen.or_else(|| known.lists.latest.get(&Component::NativeReShade).cloned())
    }

    /// What its store says of a game; none for a game of no store that tells.
    pub fn about(&self, game: &Game) -> Result<Option<About>> {
        let on_steam = match self.app_of(game) {
            Some(app) => About::of_steam(&self.dirs.cache, &app),
            None => Ok(None),
        };
        match (&game.launcher, &on_steam) {
            (Launcher::Heroic, Ok(None) | Err(_)) => {
                let config = heroic::config(&self.dirs, &game.sandbox);
                let mut id = game.id.splitn(3, ':').skip(1);
                let (store, app) = (id.next().unwrap_or_default(), id.next().unwrap_or_default());
                let kept = About::of_heroic(&heroic::told(&config, store, app));
                kept.map_or(on_steam, |kept| Ok(Some(kept)))
            }
            _ => on_steam,
        }
    }

    /// Steam's number for a game, also for one bought elsewhere.
    pub(crate) fn app_of(&self, game: &Game) -> Option<String> {
        let other = || match game.kind {
            Kind::Emulator => None,
            _ => beat::steam_app(&self.dirs.cache, &game.name).ok().flatten(),
        };
        game.steam_app().map(String::from).or_else(other)
    }

    pub fn news(&self, game: &Game) -> Result<Vec<News>> {
        match self.app_of(game) {
            Some(app) => about::news(&self.dirs.cache, &app),
            None => Ok(Vec::new()),
        }
    }

    pub fn screenshots(&self, game: &Game) -> Vec<Screenshot> {
        match &game.launcher {
            Launcher::Steam { root, app } => steam::screenshots(root, app),
            _ => Vec::new(),
        }
    }

    /// The desktop's own colours, as they are now.
    pub fn desktop_colours(&self) -> Option<Colours> {
        desktop::colours(&self.dirs.user_config)
    }

    pub fn look(&self) -> Look {
        self.known().settings.look.clone()
    }

    pub fn keep_look(&self, look: Look) -> Result<()> {
        self.change(|settings| settings.look = look)
    }

    /// Those Steam keeps on this computer.
    pub fn achievements(&self, game: &Game) -> Result<Vec<Achievement>> {
        match &game.launcher {
            Launcher::Steam { root, app } => achievements::of(root, &self.dirs.cache, app),
            _ => Ok(Vec::new()),
        }
    }

    /// When it was played, the oldest first: by Steam's log, or started from here.
    pub fn sessions(&self, game: &Game) -> Result<Vec<Session>> {
        let new = match &game.launcher {
            Launcher::Steam { root, app } => sessions::in_steams_log(root, app),
            _ => Vec::new(),
        };
        sessions::keep(&self.dirs.data, &game.id, new)
    }

    pub fn beat(&self, game: &Game) -> Result<Option<Beat>> {
        beat::of(&self.dirs.cache, &game.name, game.steam_app())
    }

    /// What it was made with, and what it takes on disk.
    pub fn build(&self, game: &Game) -> (Option<String>, Option<u64>) {
        (engine::of(game), engine::size(game))
    }

    /// What each game was made with, by the game's id.
    pub fn engines(&self, games: &[Arc<Game>]) -> BTreeMap<String, String> {
        let of = |game: &Arc<Game>| Some((game.id.clone(), engine::of(game)?));
        games.iter().filter_map(of).collect()
    }

    /// Pictures from the network for an emulator or a game it runs, and for any other that lacks
    /// some once the user has a SteamGridDB key; none when that brings nothing new. The user's own stay.
    pub fn find_art(&self, game: &Game) -> Option<Art> {
        let (now, mut found) = (game.art.clone(), Art::default());
        if game.kind == Kind::Emulator {
            found = covers::fetch(&self.dirs.cache, game);
        }
        // An emulator itself is shown by its icon.
        if game.kind != Kind::Emulator || game.rom.is_some() {
            let shown = Game {
                art: Art {
                    cover: now.cover.clone().or(found.cover.clone()),
                    hero: now.hero.clone().or(found.hero.clone()),
                    icon: None,
                },
                ..game.clone()
            };
            let (cover, hero) = self.missing_grids(&shown);
            (found.cover, found.hero) = (found.cover.or(cover), found.hero.or(hero));
        }
        let art = Art {
            cover: now.cover.or(found.cover),
            hero: now.hero.or(found.hero),
            icon: now.icon.or(found.icon),
        };
        (art != game.art).then_some(art)
    }

    /// The picture at an address, as a file.
    pub fn picture(&self, url: &str) -> Result<PathBuf> {
        web::picture(&self.dirs.cache, url)
    }

    /// Every mod that is made for one game, by the game's name.
    pub fn mods(&self) -> Vec<Listed> {
        let lists = self.lists();
        let mut out = lists.mods.listed();
        out.extend(lists.luma.listed());
        out.sort_by_cached_key(|one| (one.game.to_lowercase(), one.by));
        out
    }

    pub(crate) fn hdr(&self, game: &Game) -> Option<bool> {
        if game.kind != Kind::Windows {
            return None;
        }
        let asked = self.choice(&game.id).hdr;
        asked
            .or_else(|| {
                let line = self.options_of(game)?.ok()?;
                Some(launch::has_hdr(&line))
            })
            .or(Some(false))
    }

    /// What a game's launcher starts it with; none for a game Parasol starts.
    pub(crate) fn options_of(&self, game: &Game) -> Option<Result<String>> {
        let app = || game.id.rsplit(':').next().unwrap_or_default();
        match &game.launcher {
            Launcher::Steam { root, app } => Some(steam::launch_options(root, app)),
            Launcher::Heroic => {
                let config = heroic::config(&self.dirs, &game.sandbox);
                Some(Ok(heroic::launch_options(&config, app())))
            }
            Launcher::Lutris => {
                let place = lutris::Place::of(&self.dirs, &game.sandbox);
                Some(lutris::launch_options(&place, app()))
            }
            Launcher::Other { by, .. } => Some(by.launch_options(&self.dirs, game)),
            Launcher::Own(_) => None,
        }
    }

    fn set_options_of(&self, game: &Game, line: &str) -> Result<()> {
        let app = || game.id.rsplit(':').next().unwrap_or_default();
        match &game.launcher {
            Launcher::Steam { root, app } => steam::set_launch_options(root, app, line),
            Launcher::Heroic => {
                let config = heroic::config(&self.dirs, &game.sandbox);
                heroic::set_launch_options(&config, app(), line)
            }
            Launcher::Lutris => {
                let place = lutris::Place::of(&self.dirs, &game.sandbox);
                lutris::set_launch_options(&place, app(), line)
            }
            Launcher::Other { by, .. } => by.set_launch_options(&self.dirs, game, line),
            Launcher::Own(_) => Ok(()),
        }
    }

    /// Whether a game's launcher runs, and would write its own settings over new ones.
    fn is_launcher_open(&self, game: &Game) -> bool {
        match &game.launcher {
            Launcher::Steam { .. } => steam::running(),
            Launcher::Heroic => heroic::running(&heroic::config(&self.dirs, &game.sandbox)),
            Launcher::Lutris => lutris::running(),
            Launcher::Other { by, .. } => by.is_open(),
            Launcher::Own(_) => false,
        }
    }

    /// Closes Steam for `work` on one of its games, and opens it again.
    pub fn with_steam_closed(
        &self,
        game: &Game,
        work: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        steam::while_closed(&game.sandbox, || work(self))
    }

    /// Writes what the user just changed to the game's launcher when that is closed; until then
    /// `status` tells what is left to do.
    pub(crate) fn follow(&self, game: &Game) -> Result<()> {
        match game.launcher {
            Launcher::Own(_) => Ok(()),
            _ if self.is_launcher_open(game) => Ok(()),
            _ => self.apply_launch(game),
        }
    }

    /// Does all the user chose for a click on Tune. What a game cannot have is left out.
    pub fn tune(&self, game: &Game) -> Result<()> {
        let tune = self.options().tune;
        let mut done = Vec::new();
        let result = self.tune_with(game, &tune, &mut done);
        // What was done before one failed can be taken back too.
        let has_hdr = tune.hdr && result.is_ok() && self.hdr(game) == Some(false);
        if !done.is_empty() || has_hdr {
            self.change(|s| {
                s.change(&game.id, |c| {
                    c.tuned.extend(done);
                    c.tuned_hdr |= has_hdr;
                });
            })?;
        }
        result?;
        match has_hdr {
            true => self.set_hdr(game, true),
            false => Ok(()),
        }
    }

    /// Takes out what Tune put in, and nothing else.
    pub fn untune(&self, game: &Game) -> Result<()> {
        let choice = self.choice(&game.id);
        let status = self.status(game)?;
        let parts = status.parts.iter().filter(|part| part.version.is_some());
        let addons = status.addons.iter().filter(|one| one.version.is_some());
        let swapped = status.dlss.iter().filter(|one| one.is_swapped);
        let there: BTreeSet<Component> = parts
            .map(|part| part.component.clone())
            .chain(addons.map(|one| one.component.clone()))
            .chain(swapped.map(|one| Component::Dlss(one.kind)))
            .collect();
        for component in choice.tuned.iter().rev() {
            if there.contains(component) {
                self.remove(game, component)?;
            }
        }
        if choice.tuned_hdr {
            self.set_hdr(game, false)?;
        }
        self.change(|s| {
            s.change(&game.id, |c| {
                c.tuned.clear();
                c.tuned_hdr = false;
            });
        })
    }

    /// The one of these that can be had, or else the first, to tell why it cannot.
    fn first_of(status: &Status, of: &[Component]) -> Option<Part> {
        let has = |one: &Component| status.parts.iter().find(|part| part.component == *one);
        let parts: Vec<&Part> = of.iter().filter_map(has).collect();
        let can = |part: &&&Part| part.version.is_some() || part.blocked.is_none();
        let first = parts.iter().find(can).or(parts.first());
        first.map(|part| (*part).clone())
    }

    /// Whether Tune gives a game ReShade by itself: Luma has its own, and is refused beside another.
    fn tunes_reshade(status: &Status, tune: &Tune) -> bool {
        let is_luma = |part: &Part| part.component == Component::Luma;
        let has_luma = status
            .parts
            .iter()
            .any(|p| is_luma(p) && p.version.is_some());
        let gets_luma = tune.hdr_mod
            && Self::first_of(status, &HDR_MODS)
                .is_some_and(|part| is_luma(&part) && part.blocked.is_none());
        tune.reshade && !has_luma && !gets_luma
    }

    fn tune_with(&self, game: &Game, tune: &Tune, done: &mut Vec<Component>) -> Result<()> {
        let reshade = Self::tunes_reshade(&self.status(game)?, tune);
        let wanted: [(bool, &[Component]); 3] = [
            (reshade, &[Component::ReShade]),
            (tune.hdr_mod, &HDR_MODS),
            (tune.optiscaler, &[Component::OptiScaler]),
        ];
        for (_, of) in wanted.iter().filter(|(on, _)| *on) {
            let Some(part) = Self::first_of(&self.status(game)?, of) else {
                continue;
            };
            match part.blocked {
                _ if part.version.is_some() => {}
                None if part.page.is_none() => {
                    self.install(game, &part.component, false)?;
                    done.push(part.component);
                }
                Some(why) if part.component == Component::ReShade => {
                    return Err(Error::refused(why));
                }
                _ => {}
            }
        }
        if tune.limiter {
            let status = self.status(game)?;
            let limiter = Component::Addon("relimiter".into());
            let one = status
                .addons
                .iter()
                .find(|addon| addon.component == limiter);
            let has_one = |one: &AddonState| one.role == Role::Limiter && one.version.is_some();
            if one.is_some() && !status.addons.iter().any(has_one) {
                self.install(game, &limiter, false)?;
                done.push(limiter);
            }
        }
        if tune.dlss {
            let swapped = |status: Status| -> Vec<Component> {
                let swapped = status.dlss.into_iter().filter(|one| one.is_swapped);
                swapped.map(|one| Component::Dlss(one.kind)).collect()
            };
            let before = swapped(self.status(game)?);
            self.newest_dlss(game)?;
            let after = swapped(self.status(game)?).into_iter();
            done.extend(after.filter(|one| !before.contains(one)));
        }
        Ok(())
    }

    /// What the game is started with from now on.
    pub fn set_arguments(&self, game: &Game, arguments: &str) -> Result<()> {
        if arguments.contains(launch::COMMAND) {
            return Err(Error::refused(
                "Enter only game arguments here. Put %command%, variables and wrappers in the \
                 launch options of your launcher. Nothing was saved.",
            ));
        }
        launch::split(arguments)?;
        self.change(|s| s.change(&game.id, |c| c.arguments = Some(arguments.trim().into())))?;
        self.follow(game)
    }

    /// What was installed, updated and removed in a game, the newest first.
    pub fn changes(&self, game: &Game) -> Result<Vec<Change>> {
        journal::of(&self.dirs.data, &game.id)
    }

    fn version_of(&self, game: &Game, component: &Component) -> Option<String> {
        let installed = match component {
            Component::Addon(_) => self.addons_in(game),
            _ => Self::folder(game).and_then(|folder| folder.installed()),
        };
        installed.ok()?.get(component).cloned()
    }

    /// Does `work`, and keeps what it changed of a component in mind.
    pub(crate) fn noted(
        &self,
        game: &Game,
        component: &Component,
        work: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        if self.is_aside(game) {
            return Err(Error::refused(
                "This game is currently running without mods. Close it first",
            ));
        }
        let before = self.version_of(game, component);
        // It may be there though a part of it failed, such as a shader pack.
        let done = work();
        let after = self.version_of(game, component);
        let name = component.name();
        let noted = match Change::between(name, before.as_ref(), after.as_ref()) {
            Some(change) => journal::add(&self.dirs.data, &game.id, change),
            None => Ok(()),
        };
        done.and(noted)
    }

    /// Has Proton give the game HDR, or no more.
    pub fn set_hdr(&self, game: &Game, on: bool) -> Result<()> {
        self.change(|s| s.change(&game.id, |c| c.hdr = Some(on)))?;
        self.follow(game)
    }

    /// Whether anything is installed for a game, without reading all of its `status`.
    pub fn is_modded(&self, game: &Game) -> bool {
        match (game.kind, &game.launcher) {
            (Kind::Windows, _) if Self::has_files(game) => true,
            (_, Launcher::Own(_)) => self.is_switched_on(game),
            _ => self.has_native(game),
        }
    }

    fn has_files(game: &Game) -> bool {
        let installed = |folder| Folder::of_game(folder).installed();
        let installed = game.folder().map(installed);
        installed.is_some_and(|all| all.is_ok_and(|all| !all.is_empty()))
    }

    /// Whether a game's ReShade is the native one: always but for a Windows game, where Proton
    /// draws with Vulkan and either works.
    pub(crate) fn uses_native(&self, game: &Game) -> bool {
        match (game.kind, &game.launcher) {
            (Kind::Native | Kind::Emulator, _) => true,
            (Kind::Windows, Launcher::Own(_)) => self.is_switched_on(game),
            (Kind::Windows, _) => self.has_native(game),
        }
    }

    fn platform(&self, game: &Game) -> Platform {
        match self.uses_native(game) {
            true => Platform::Native,
            false => Platform::Windows,
        }
    }

    /// Whether the native ReShade can load in a game.
    fn check_native(game: &Game) -> Result<()> {
        let why = match () {
            () if game.kind != Kind::Windows => return Ok(()),
            () if game.arch != Some(Arch::X64) => "Native ReShade only supports 64-bit games",
            () if game.api == Some(Api::OpenGl) => "Native ReShade does not load in OpenGL games",
            () => return Ok(()),
        };
        Err(Error::refused(why))
    }

    /// Whether Parasol starts a game with the native ReShade: as it is set, or as its emulator is.
    fn is_switched_on(&self, game: &Game) -> bool {
        let set = |id: &str| self.choice(id).native_reshade;
        let set = set(&game.id).or_else(|| set(game.emulator()?));
        set.unwrap_or(false)
    }

    /// Whether the launcher's options switch the native ReShade on.
    fn has_native(&self, game: &Game) -> bool {
        let line = self.options_of(game);
        line.is_some_and(|line| line.is_ok_and(|line| launch::has_native(&line)))
    }

    /// Of all games, what has a newer version, as the lists were last read. The native ReShade is
    /// left out: it is one install for many games.
    pub fn outdated(&self, games: &[Arc<Game>]) -> Vec<Outdated> {
        let modded = games.iter().filter(|game| self.is_modded(game));
        modded
            .filter_map(|game| Some((game, self.status(game).ok()?)))
            .flat_map(|(game, status)| self.outdated_in(game, &status))
            .collect()
    }

    /// What a game has that is older than it could be, but for what the user has left alone.
    pub fn outdated_in(&self, game: &Game, status: &Status) -> Vec<Outdated> {
        if self.follows(game) {
            // It is told of once, in the emulator.
            return Vec::new();
        }
        let (unchecked, alone) = (self.options().unchecked, self.choice(&game.id).left_alone);
        let mut found = status.outdated();
        found.retain(|one| !unchecked.contains(one.name()) && !alone.contains(one));
        let old = found.into_iter().map(|component| Outdated {
            game: game.id.clone(),
            component,
        });
        old.collect()
    }

    /// A component's settings and logs that are there: their names, and where they are.
    pub fn files_of(&self, game: &Game, component: &Component) -> Vec<(String, PathBuf)> {
        let names: &[&str] = match component {
            Component::ReShade | Component::Luma => {
                &["ReShade.ini", "ReShade.log", "ReShadePreset.ini"]
            }
            Component::OptiScaler => &["OptiScaler.ini", "OptiScaler.log"],
            Component::Addon(id) if id == "relimiter" => &["relimiter.ini", "relimiter.log"],
            Component::Addon(id) if id.contains("displaycommander") => {
                &["DisplayCommander.ini", "DisplayCommander.log"]
            }
            _ => &[],
        };
        if *component == Component::NativeReShade {
            return self.native_files(game);
        }
        let Some(folder) = game.folder() else {
            return Vec::new();
        };
        let there = |name: &&str| {
            let at = files::resolve(folder, name).ok()?;
            at.is_file().then(|| (name.to_string(), at))
        };
        names.iter().filter_map(there).collect()
    }

    fn native_files(&self, game: &Game) -> Vec<(String, PathBuf)> {
        let Ok(Some(setup)) = self.setup(game) else {
            return Vec::new();
        };
        let folder = setup.folder();
        let named = |name: &str| (name.to_string(), folder.join(name));
        let runtime = native::Runtime::of(&game.sandbox, &self.dirs);
        let log = folder.file_name().zip(game.executable.as_deref());
        let log = log.map(|(profile, program)| runtime.log_of(profile, program));
        let mut all = vec![named("ReShade.ini"), named("ReShadePreset.ini")];
        all.extend(log.map(|at| ("ReShade.log".to_string(), at)));
        all.retain(|(_, at)| at.is_file());
        all
    }

    /// Installs the newer version of each. One that fails does not stop the others.
    pub fn update_all(&self, games: &[Arc<Game>], outdated: &[Outdated]) -> Result<()> {
        let mut failed = Vec::new();
        for one in outdated {
            let Some(game) = games.iter().find(|g| g.id == one.game) else {
                continue;
            };
            if let Err(problem) = self.install(game, &one.component, false) {
                failed.push(format!(
                    "{} in {}: {problem}",
                    one.component.name(),
                    game.name
                ));
            }
        }
        match failed.is_empty() {
            true => Ok(()),
            false => Err(Error::refused(failed.join(". "))),
        }
    }

    pub(crate) fn folder(game: &Game) -> Result<Folder> {
        let folder = game
            .folder()
            .ok_or_else(|| Error::refused("First choose the program this game starts"))?;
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
                _ => Some(match &game.rom {
                    Some(rom) => native::emulated(rom.by, &rom.file),
                    None => native::known_as(&game.name).into(),
                }),
            })
    }

    /// The profile of the emulator a game runs in, which a new one of the game's starts from.
    fn emulators_setup(&self, game: &Game) -> Option<Setup> {
        let rom = game.rom.as_ref()?;
        let data = game.sandbox.user_data(&self.dirs);
        let cache = game.sandbox.user_cache(&self.dirs);
        let set = self.choice(&rom.emulator).profile;
        let set = set.filter(|name| !name.is_empty());
        let name = set.as_deref().unwrap_or(native::known_as(rom.by));
        let folder = native::profile_folder(&data, Some(name), &game.root, "");
        let setup = Setup::native(&folder, &data, &cache);
        (!setup.is_new()).then_some(setup)
    }

    /// Whether a game has no profile of its own yet, and will have its emulator's.
    pub(crate) fn follows(&self, game: &Game) -> bool {
        game.rom.is_some()
            && self
                .own_setup(game)
                .is_ok_and(|own| own.is_none_or(|own| own.is_new()))
    }

    /// Gives such a game its own, as the emulator's is.
    fn begin_profile(&self, game: &Game) -> Result<()> {
        if !self.follows(game) {
            return Ok(());
        }
        match (self.emulators_setup(game), self.own_setup(game)?) {
            (Some(from), Some(own)) => native::copy_profile(from.folder(), own.folder()),
            _ => Ok(()),
        }
    }

    /// Where ReShade has its settings for a game; none while a Windows game has no ReShade.
    pub(crate) fn setup(&self, game: &Game) -> Result<Option<Setup>> {
        match self.follows(game).then(|| self.emulators_setup(game)) {
            Some(Some(emulators)) => Ok(Some(emulators)),
            _ => self.own_setup(game),
        }
    }

    fn own_setup(&self, game: &Game) -> Result<Option<Setup>> {
        if !self.uses_native(game) {
            let Some(folder) = game.folder() else {
                return Ok(None);
            };
            let installed = Folder::of_game(folder).installed()?;
            return Ok(windows::has_reshade(&installed).then(|| Setup::windows(folder)));
        }
        Ok(Some(self.native_setup(game)))
    }

    /// The profile a game has, or would have, in the native ReShade.
    fn native_setup(&self, game: &Game) -> Setup {
        let data = game.sandbox.user_data(&self.dirs);
        let app = match &game.launcher {
            Launcher::Steam { app, .. } => app.as_str(),
            _ => "",
        };
        let profile = self.profile(game);
        let folder = native::profile_folder(&data, profile.as_deref(), &game.root, app);
        let cache = game.sandbox.user_cache(&self.dirs);
        Setup::native(&folder, &data, &cache)
    }

    /// To be changed: a game that had its emulator's settings so far gets its own.
    fn some_setup(&self, game: &Game) -> Result<Setup> {
        self.begin_profile(game)?;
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
    fn packs_for(&self, game: &Game, lists: &Lists) -> Vec<Pack> {
        let mut packs = lists.packs.all(&lists.data.manifest);
        let is_native = self.uses_native(game);
        packs.retain(|pack| !is_native || pack.id != HEADERS);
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
        let native = runtime.status()?;
        let uses_native = self.uses_native(game);
        let on_windows = windows::on_reshade(&installed);
        let mut warnings = self.warnings(game);
        let proton = self.proton_of(game);
        if self.hdr(game) == Some(true) && proton.as_ref().is_some_and(Proton::has_no_hdr) {
            warnings.push(NO_HDR.into());
        }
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
        let switched = match &launch {
            Launch::Options { now, .. } if !is_windows => self
                .wanted(game, !launch::has_native(now))
                .and_then(|wanted| launch::apply(now, &[], &wanted))
                .ok()
                .map(|(line, _)| line),
            _ => None,
        };
        let engine = match is_windows {
            true => engine::of(game),
            false => None,
        };
        let renodx = lists
            .mods
            .of(&game.name, game.arch, engine.as_deref(), manifest)
            .filter(|_| is_windows);
        let notes_page = of_game(&manifest.game_notes, &game.name)
            .filter(|_| is_windows)
            .and_then(|note| note.notes_url.clone())
            .filter(|url| url.starts_with("https://"));

        let setup = self.setup(game)?;
        let store = Store::of(&game.sandbox, &self.dirs);
        let packs = self.packs_for(game, &lists);
        let on = setup.as_ref().map(Setup::packs).unwrap_or_default();
        let presets = setup.as_ref().map(|s| presets::all(s, &store, &packs));
        let (own, shared) = match (&setup, uses_native) {
            (Some(setup), true) => {
                let profile = self.addon_profile(game, setup);
                (profile.installed()?.into_iter().collect(), profile.shared())
            }
            _ => (installed.clone(), Vec::new()),
        };
        let native_on = match &launch {
            _ if is_windows => uses_native,
            Launch::Options { now, .. } => launch::has_native(now),
            _ => self.is_switched_on(game),
        };
        let unclear = match &launch {
            Launch::Unclear(why) => Some(why.clone()),
            _ => None,
        };
        Ok(Status {
            reshade: match (on_windows.is_empty(), native_on) {
                (false, _) => Which::Windows,
                (true, true) => Which::Native,
                (true, false) => Which::Off,
            },
            on_windows,
            windows_blocked: match is_windows {
                true => self.check_windows(game, &installed).err(),
                false => None,
            }
            .map(|e| e.to_string()),
            parts: match is_windows {
                true => self.parts(game, &installed, renodx.as_ref(), &lists),
                false => Vec::new(),
            },
            hdr: self.hdr(game),
            arguments: match &launch {
                Launch::Options { now, .. } => {
                    let set = self.choice(&game.id).arguments;
                    set.or_else(|| launch::arguments(now))
                }
                Launch::Own => Some(self.choice(&game.id).arguments.unwrap_or_default()),
                Launch::Unclear(_) => None,
            },
            mod_in_progress: renodx.as_ref().is_some_and(|m| m.in_progress),
            notes_page,
            mod_author: renodx.as_ref().and_then(|m| m.author.clone()),
            mod_notes: renodx.and_then(|m| m.notes),
            has_reshade: setup.is_some(),
            packs: packs
                .into_iter()
                .map(|pack| PackState {
                    is_on: on.contains(&pack.id),
                    is_kept: store.has(&pack.id),
                    tags: tags::of(&[&pack.name, &pack.about]),
                    pack,
                })
                .collect(),
            addons: self.addons(game, &own, engine.as_deref(), &lists),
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
            ready: match Self::folder(game) {
                Ok(folder) if installed.contains_key(&Component::OptiScaler) => {
                    let can_choose = optiscaler::is_new(&folder)?;
                    let chosen = self.choice(&game.id).optiscaler_preset;
                    let all = optiscaler::presets(&lists.data.presets).into_iter();
                    let ready = all.map(|one| optiscaler::Ready {
                        is_chosen: chosen.as_ref() == Some(&one.id),
                        id: one.id,
                        name: one.name,
                        about: one.description,
                        can_choose,
                    });
                    ready.collect()
                }
                _ => Vec::new(),
            },
            builds: [Component::ReShade, Component::OptiScaler]
                .into_iter()
                .filter(|_| is_windows)
                .filter_map(|one| Some((one.clone(), self.build_of(game, &one, &lists.data)?)))
                .collect(),
            reshades: manifest.reshades.clone(),
            native_versions: native::versions(&self.dirs.cache),
            dlls: installed
                .iter()
                .filter(|(one, _)| matches!(one, Component::Dll(_)))
                .map(|(one, version)| (one.clone(), version.clone()))
                .collect(),
            hdr_level: installed
                .contains_key(&Component::Dxvk)
                .then(|| self.choice(&game.id).hdr_level.unwrap_or_default()),
            switched,
            warnings,
            notes,
            native_on,
            launch,
            profile: self.profile(game).filter(|_| uses_native),
            has_loaded: match (is_windows, game.executable.as_deref()) {
                (false, Some(program)) => runtime.has_loaded_in(program),
                (true, Some(program)) if uses_native => setup
                    .as_ref()
                    .and_then(|setup| setup.folder().file_name())
                    .is_some_and(|profile| runtime.has_log_of(profile, program)),
                _ => false,
            },
            native,
            native_blocked: Self::check_native(game)
                .err()
                .map(|e| e.to_string())
                .or(unclear),
        })
    }

    /// Whether the Windows ReShade can load in a game.
    fn check_windows(&self, game: &Game, installed: &BTreeMap<Component, String>) -> Result<()> {
        let other = Component::OptiScaler;
        if game.api == Some(Api::Vulkan) && installed.contains_key(&other) {
            return Err(Error::refused(not_with(&other)));
        }
        Self::folder(game)?;
        self.proxy(game).map(|_| ())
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
        let part = |component: Component, about: Told, blocked: Option<String>| {
            let version = installed.get(&component).cloned();
            let kept = |url| web::kept_release(&self.dirs.cache, url).map(|one| one.tag_name);
            let build = self.build_of(game, &component, &lists.data);
            let newest = |now: &String| match (&component, build.as_deref()) {
                (Component::OptiScaler, Some(NIGHTLY)) => {
                    windows::kept_optiscaler(&self.dirs.cache, true)
                }
                // Its nightly has no number, and the user's own archive is what it is.
                (Component::OptiScaler, Some(_)) | (_, Some(NIGHTLY)) => None,
                (_, Some(build)) => Some(build.to_string()),
                (Component::Dxvk, _) => kept(wrappers::DXVK),
                (Component::AsiLoader, _) => kept(wrappers::ASI_LOADER),
                (Component::RenoDx, _) => {
                    let url = renodx.and_then(|found| found.download.as_ref());
                    url.and_then(|url| lists.sums.kept_snapshot(&self.dirs.cache, url))
                }
                // The list of its versions may be behind what is there.
                (Component::ReShade, _) => {
                    let newest = lists.latest.get(&component).cloned();
                    newest.filter(|new| version::is_newer(new, now))
                }
                _ => lists.latest.get(&component).cloned(),
            };
            Part {
                update: version
                    .as_ref()
                    .and_then(|now| newest(now).filter(|new| new != now)),
                version,
                component,
                about,
                blocked: game
                    .executable
                    .is_none()
                    .then(|| "First choose the program this game starts".to_string())
                    .or(blocked),
                page: None,
            }
        };
        let said = |refused: Result<_>| refused.err().map(|e: Error| e.to_string());
        let luma_there = has(Component::Luma);
        let is_vulkan = game.api == Some(Api::Vulkan);
        let native_there = self.uses_native(game);
        // Wine's Vulkan loads the native one too, and then both would draw.
        let with_native = || {
            native_there
                .then(|| "Native ReShade is on for this game. Turn it off first".to_string())
        };
        let with_luma = |what: &str| luma_there.then(|| format!("Luma is installed, and {what}"));
        let mut out = vec![part(
            Component::ReShade,
            "Effects applied to the game image and add-ons that other mods use".into(),
            with_luma("it includes its own copy of ReShade")
                .or_else(with_native)
                .or_else(|| said(self.check_windows(game, installed))),
        )];

        let mut one = part(
            Component::RenoDx,
            match renodx.map(|found| found.author.clone()) {
                Some(Some(by)) => Told {
                    text: "HDR mod for this game by {0}",
                    holds: vec![by],
                },
                Some(None) => "HDR mod for this game".into(),
                None => NO_RENODX.into(),
            },
            match renodx {
                Some(_) => with_luma("it changes the same things as RenoDX")
                    .or_else(with_native)
                    .or_else(|| has(Component::Dxvk).then(|| BOTH_HDR.to_string())),
                None => Some(NO_RENODX.into()),
            },
        );
        if let Some(found) = renodx.filter(|found| found.download.is_none()) {
            one.page.clone_from(&found.page);
            one.blocked = one
                .blocked
                .or(Some("You can only get it from its own page".into()));
        }
        out.push(one);

        let found = lists.luma.of(&game.name, game.arch, &lists.data.manifest);
        let mut one = part(
            Component::Luma,
            "HDR, better scaling and better image quality for this game. Includes its own copy of \
             ReShade"
                .into(),
            match () {
                () if has(Component::OptiScaler) => {
                    Some("The same file loads OptiScaler. Remove OptiScaler first".into())
                }
                () if has(Component::ReShade) => Some(
                    "Luma includes its own copy of ReShade. Remove the installed copy first".into(),
                ),
                () => with_native(),
            },
        );
        if let Some(found) = &found {
            one.update = Some(found.version.clone())
                .filter(|new| one.version.as_ref().is_some_and(|now| now != new));
            if found.dgvoodoo.is_some() {
                one.about = "Adds HDR, better scaling and better image quality to this game. \
                             Includes its own copy of ReShade and dgVoodoo, which Luma needs for \
                             this DirectX 9 game"
                    .into();
            }
        }
        if found.is_some() || one.version.is_some() {
            out.push(one);
        }

        if has(Component::ReFramework) || windows::is_re_engine(&game.root) {
            let framework = part(
                Component::ReFramework,
                "Scripts, plugins and VR for RE Engine games by Capcom".into(),
                (game.arch != Some(Arch::X64)).then(|| "It supports 64-bit games only".into()),
            );
            // The others are loaded through it, so RHI has it first.
            out.insert(0, framework);
        }
        out.push(part(
            Component::OptiScaler,
            "Replaces the built-in upscaler with DLSS, FSR or XeSS and adds frame generation"
                .into(),
            with_luma("the same file loads both mods")
                .or_else(|| {
                    let both = is_vulkan && has(Component::ReShade);
                    both.then(|| not_with(&Component::ReShade))
                })
                .or_else(|| {
                    let behind = "The same file loads DXVK HDR. Remove DXVK HDR first";
                    has(Component::Dxvk).then(|| behind.to_string())
                })
                .or_else(|| {
                    let small = game.arch != Some(Arch::X64);
                    small.then(|| "It supports 64-bit games only".into())
                })
                .or_else(|| said(windows::optiscaler_proxy(game.api).map(|_| ()))),
        ));
        let blacklist = &lists.data.manifest.dxvk_blacklist;
        let bans = blacklist
            .iter()
            .any(|name| files::plain_name(name) == files::plain_name(&game.name));
        out.push(part(
            Component::Dxvk,
            "DXVK by Lilium renders DirectX 8 to 11 games in HDR. ReShade HDR shaders do the \
             rest. Enable HDR on launch when using it"
                .into(),
            with_luma("it changes the same things as RenoDX")
                .or_else(with_native)
                .or_else(|| {
                    bans.then(|| {
                        "Using a different version of DXVK can get you banned \
                                          from this game"
                            .into()
                    })
                })
                .or_else(|| has(Component::RenoDx).then(|| BOTH_HDR.to_string()))
                .or_else(|| {
                    let same = "The same file loads OptiScaler. Remove OptiScaler first";
                    has(Component::OptiScaler).then(|| same.to_string())
                })
                .or_else(|| {
                    said(wrappers::chain(game.api).and_then(|(name, _)| {
                        match self.proxy(game)?.eq_ignore_ascii_case(name) {
                            true => Ok(()),
                            false => Err(Error::refused(
                                "This game loads ReShade through a different file that cannot \
                                 load DXVK after ReShade",
                            )),
                        }
                    }))
                }),
        ));
        out.push(part(
            Component::AsiLoader,
            "Loads .asi mods made for a game. Installs automatically when you add your first .asi \
             mod"
            .into(),
            None,
        ));
        out
    }

    fn addons(
        &self,
        game: &Game,
        installed: &BTreeMap<Component, String>,
        engine: Option<&str>,
        lists: &Lists,
    ) -> Vec<AddonState> {
        let mut listed = lists.addons.all(&lists.data.manifest);
        let needs_dof_fix = needs_dof_fix(&game.name, engine, &lists.data.manifest);
        let has_dof_fix = installed.contains_key(&Component::Addon(DOF_FIX.into()));
        listed.retain(|addon| addon.id != DOF_FIX || needs_dof_fix || has_dof_fix);
        let of_native = || {
            let there = self.native_version(&game.sandbox);
            there.or_else(|| lists.latest.get(&Component::NativeReShade).cloned())
        };
        let mut out = Vec::new();
        for (component, version) in installed {
            if let Component::Addon(id) = component
                && !listed.iter().any(|addon| addon.id == *id)
            {
                out.push(AddonState {
                    role: Role::Other,
                    name: component.name().into(),
                    about: match id.starts_with(OWN) {
                        true => "Added by you".into(),
                        false => "No longer on the list".into(),
                    },
                    page: None,
                    tags: Vec::new(),
                    component: component.clone(),
                    version: Some(version.clone()),
                    update: None,
                    is_listed: false,
                });
            }
        }
        // Reads the launcher's settings, so it is asked once and not for each.
        let platform = self.platform(game);
        let fits = listed
            .into_iter()
            .filter(|addon| addon.runs_in(platform, game.arch));
        out.extend(fits.map(|addon| {
            let component = Component::Addon(addon.id.clone());
            let version = installed.get(&component).cloned();
            let newest = || match &addon.source {
                Source::Runtime(_) => of_native(),
                other => other.kept_version(&self.dirs.cache, &lists.sums, game.arch),
            };
            AddonState {
                role: match () {
                    () if addon.is_limiter => Role::Limiter,
                    () if addon.id == DOF_FIX => Role::Recommended,
                    () => Role::Other,
                },
                update: version
                    .as_ref()
                    .and_then(|now| newest().filter(|new| new != now)),
                is_listed: true,
                component,
                tags: tags::of(&[&addon.name, &addon.about]),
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

    fn is_layer(game: &Game) -> bool {
        let proxy = game.folder().map(|at| Folder::of_game(at).proxy());
        matches!(proxy, Some(Ok(Some(proxy))) if proxy == windows::LOADER_DLL)
    }

    fn warnings(&self, game: &Game) -> Vec<String> {
        let mut out: Vec<String> = game
            .anticheat
            .iter()
            .map(|name| {
                format!(
                    "This game includes {name}. Changing the game files or graphics can get your \
                     account banned. Only do this if you play offline or accept the risk."
                )
            })
            .collect();
        if game.kind == Kind::Windows && Self::is_layer(game) {
            let place = Self::layer_place(game);
            let is_known =
                place.is_ok_and(|(prefix, arch, layer)| registry::has_layer(&prefix, arch, &layer));
            if !is_known {
                out.push(
                    "Proton recreated the game folder, so ReShade is no longer registered there. \
                     Reinstall ReShade."
                        .into(),
                );
            }
        }
        if game.kind == Kind::Native && game.vulkan == Vulkan::Absent {
            out.push(
                "None of the game files mention Vulkan. Native ReShade does not load in OpenGL \
                 games."
                    .into(),
            );
        }
        out
    }

    /// What the game's launcher should set for what is installed.
    fn wanted(&self, game: &Game, native_on: bool) -> Result<Wanted> {
        if game.kind != Kind::Windows {
            return Ok(Wanted {
                hdr: None,
                arguments: self.choice(&game.id).arguments,
                variables: Vec::new(),
                gone: Vec::new(),
                dlls: Vec::new(),
                native: match native_on {
                    true => Native::On(self.profile(game)),
                    false => Native::Off,
                },
            });
        }
        let folder = Self::folder(game)?;
        Ok(Wanted {
            hdr: self.choice(&game.id).hdr,
            arguments: self.choice(&game.id).arguments,
            variables: {
                let choice = self.choice(&game.id);
                let set = choice.variables.into_iter();
                let set = set.filter_map(|(name, value)| Some((name, value?)));
                set.chain(choice.render.variables()).collect()
            },
            gone: {
                let set = self.choice(&game.id).variables.into_iter();
                let gone = set.filter(|(_, value)| value.is_none());
                gone.map(|(name, _)| name).collect()
            },
            dlls: windows::dlls(&folder)?,
            native: match (windows::has_reshade(&folder.installed()?), native_on) {
                (true, true) => Native::Never,
                (false, true) => Native::On(self.profile(game)),
                (_, false) => Native::Off,
            },
        })
    }

    fn launch(&self, game: &Game) -> Result<Launch> {
        let Some(now) = self.options_of(game) else {
            return Ok(Launch::Own);
        };
        let now = now?;
        let wanted = self.wanted(game, launch::has_native(&now))?;
        let added = self.choice(&game.id).added_dlls;
        let (wanted, _) = launch::apply(&now, &added, &wanted)?;
        Ok(Launch::Options { now, wanted })
    }

    fn write_options(&self, game: &Game, native_on: Option<bool>) -> Result<()> {
        let Some(now) = self.options_of(game) else {
            return Ok(());
        };
        let now = now?;
        let on = native_on.unwrap_or_else(|| launch::has_native(&now));
        let wanted = self.wanted(game, on)?;
        let added = self.choice(&game.id).added_dlls;
        let (line, added) = launch::apply(&now, &added, &wanted)?;
        self.set_options_of(game, &line)?;
        self.change(|s| {
            s.change(&game.id, |c| {
                c.added_dlls = added;
                // They are gone now, and the user may write them again.
                c.variables.retain(|_, value| value.is_some());
            });
        })
    }

    /// Brings the launcher's options in line with what is installed.
    pub fn apply_launch(&self, game: &Game) -> Result<()> {
        self.write_options(game, None)
    }

    pub(crate) fn check_closed(game: &Game) -> Result<()> {
        match game.executable.as_deref().is_some_and(process::running) {
            true => Err(Error::refused(format!("Close {} first", game.name))),
            false => Ok(()),
        }
    }

    pub fn install(&self, game: &Game, component: &Component, replace: bool) -> Result<()> {
        self.noted(game, component, || self.put_in(game, component, replace))?;
        // What is there may be newer than what the last check heard of.
        let mut known = self.known();
        known.lists.latest = newest_kept(&self.dirs.cache, &known.lists.sums);
        Ok(())
    }

    fn put_in(&self, game: &Game, component: &Component, replace: bool) -> Result<()> {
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
        let from = lists.downloads(&self.dirs.cache);
        Self::check_closed(game)?;
        let installed = folder.installed()?;
        let mods = renodx_of(game, &lists);
        let parts = self.parts(game, &installed, mods.as_ref(), &lists);
        let part = parts.into_iter().find(|part| part.component == *component);
        let build = self.build_of(game, component, &lists.data);
        let build = build.as_deref();
        if let Some(why) = part.and_then(|part| part.blocked) {
            return Err(Error::refused(why));
        }
        match component {
            Component::ReShade => {
                let is_re = windows::is_re_engine(&game.root) && arch == Arch::X64;
                // There ReShade does not start without it.
                if is_re && !installed.contains_key(&Component::ReFramework) {
                    self.install(game, &Component::ReFramework, replace)?;
                }
                let proxy = self.proxy(game)?;
                let package = windows::fetch_reshade(from, arch, game.api, build)?;
                Self::check_closed(game)?;
                match game.api {
                    Some(Api::Vulkan) => self.place_layer(game, &folder, package, replace)?,
                    _ => windows::place_reshade(&folder, package, &proxy, replace)?,
                }
                let packs = self.first_packs(game);
                self.write_reshade(game)?;
                packs
            }
            Component::RenoDx => {
                let url = mods
                    .and_then(|found| found.download)
                    .ok_or_else(|| Error::refused("RenoDX has no download for this game"))?;
                let package = windows::fetch_renodx(from, &url, arch)?;
                if !windows::has_reshade(&installed) {
                    self.install(game, &Component::ReShade, replace)?;
                }
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::Luma => {
                let found = lists.luma.of(&game.name, game.arch, &lists.data.manifest);
                let found = found.ok_or_else(|| Error::refused("Luma has no mod for this game"))?;
                let package = windows::fetch_luma(from, &found, arch)?;
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::OptiScaler => {
                let proxy = windows::optiscaler_proxy(game.api)?;
                let mut package = windows::fetch_optiscaler(from, proxy, build)?;
                let mut files = package.files.iter();
                let is_new = files.any(|file| optiscaler::is_in_its_folder(&file.path));
                if let Some(preset) = self.preset_of(game).filter(|_| is_new) {
                    let more = optiscaler::fetch_for(from, &preset, &lists.data.dlss)?;
                    package.files.extend(more);
                }
                Self::check_closed(game)?;
                windows::place_optiscaler(&folder, &package, replace)?;
                self.write_optiscaler_key(game).map(|_| ())
            }
            Component::ReFramework => {
                let package = windows::fetch_reframework(from)?;
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::Dxvk => {
                let api = game
                    .api
                    .ok_or_else(|| Error::refused("Choose the graphics API first"))?;
                let level = self.choice(&game.id).hdr_level.unwrap_or_default();
                let package = wrappers::fetch_dxvk(from, api, arch, level)?;
                if !windows::has_reshade(&installed) {
                    self.install(game, &Component::ReShade, replace)?;
                }
                Self::check_closed(game)?;
                wrappers::place_dxvk(&folder, package, game.api, false, replace)
            }
            Component::AsiLoader => {
                let package = wrappers::fetch_asi_loader(from, &folder, arch)?;
                Self::check_closed(game)?;
                folder.install(component, &package, replace, None)
            }
            Component::NativeReShade
            | Component::Dlss(_)
            | Component::Addon(_)
            | Component::Dll(_) => Err(Error::refused(format!(
                "You cannot install {} this way",
                component.name()
            ))),
        }
    }

    pub(crate) fn arch(game: &Game) -> Result<Arch> {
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
        let platform = self.platform(game);
        let fits = |addon: &&Addon| addon.runs_in(platform, game.arch);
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
                    "{other} already limits the frame rate in this game. Remove it first"
                )));
            }
        }
        let native = self.native_version(&game.sandbox);
        let from = lists.downloads(&self.dirs.cache);
        let package = addons::fetch(from, addon, Self::arch(game)?, native.as_deref())?;
        self.place_addon(game, &Component::Addon(id.into()), &package, replace)
    }

    pub(crate) fn addons_in(&self, game: &Game) -> Result<BTreeMap<Component, String>> {
        match self.setup(game)? {
            None => Ok(BTreeMap::new()),
            Some(_) if !self.uses_native(game) => Self::folder(game)?.installed(),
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
        if self.uses_native(game) {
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
        let (component, package) = addons::own(path, (self.platform(game), Self::arch(game)?))?;
        self.place_addon(game, &component, &package, false)
    }

    pub fn switch_shared_addon(&self, game: &Game, file: &str, on: bool) -> Result<()> {
        Self::check_closed(game)?;
        let setup = self.some_setup(game)?;
        self.addon_profile(game, &setup).switch_shared(file, on)
    }

    /// The name RHI's manifest gives for a game that does not load the usual one, else the usual.
    fn proxy(&self, game: &Game) -> Result<String> {
        if game.api == Some(Api::Vulkan) {
            Self::layer_place(game)?;
            return windows::proxy(game.api).map(String::from);
        }
        if game.api == Some(Api::Dx8) && game.arch == Some(Arch::X64) {
            return Err(Error::refused(
                "DirectX 8 games are 32-bit. Choose the correct API",
            ));
        }
        let known = self.known();
        let set = of_game(&known.lists.data.manifest.dll_name_overrides, &game.name)
            .and_then(|names| names.get("reshade"))
            .filter(|name| name.ends_with(".dll") && !name.contains(['/', '\\']));
        match set {
            Some(set) => Ok(set.clone()),
            None => windows::proxy(game.api).map(String::from),
        }
    }

    /// The prefix that must name ReShade as a Vulkan layer, and the file it names.
    fn layer_place(game: &Game) -> Result<(PathBuf, Arch, PathBuf)> {
        let prefix = game.prefix.clone().ok_or_else(|| {
            Error::refused(
                "Start this game once first. Proton will create the folder where ReShade needs to \
                 be registered for this Vulkan game",
            )
        })?;
        let folder = game
            .folder()
            .ok_or_else(|| Error::refused("First choose the program this game starts"))?;
        let arch = Self::arch(game)?;
        Ok((prefix, arch, folder.join(windows::layer(arch))))
    }

    /// Installs ReShade as a layer, or leaves nothing.
    fn place_layer(
        &self,
        game: &Game,
        folder: &Folder,
        package: Package,
        replace: bool,
    ) -> Result<()> {
        let (prefix, arch, layer) = Self::layer_place(game)?;
        registry::check_unused(&prefix)?;
        windows::place_reshade(folder, package, windows::LOADER_DLL, replace)?;
        registry::set_layer(&prefix, arch, &layer, true).inspect_err(|_| {
            let _ = windows::remove(folder, &Component::ReShade);
        })
    }

    pub fn remove(&self, game: &Game, component: &Component) -> Result<()> {
        self.noted(game, component, || self.take_from(game, component))?;
        self.change(|s| {
            s.change(&game.id, |c| {
                // Put in again by hand, it is no longer Tune's to take out.
                c.tuned.retain(|one| one != component);
                if *component == Component::OptiScaler {
                    c.optiscaler_preset = None;
                }
            });
        })
    }

    fn take_from(&self, game: &Game, component: &Component) -> Result<()> {
        Self::check_closed(game)?;
        if *component == Component::ReShade
            && Self::is_layer(game)
            && let Ok((prefix, arch, layer)) = Self::layer_place(game)
        {
            registry::check_unused(&prefix)?;
            windows::remove(&Self::folder(game)?, component)?;
            return registry::set_layer(&prefix, arch, &layer, false);
        }
        match component {
            Component::Dlss(_) => dlss::folder(&game.root).remove(component),
            Component::Addon(_) if self.uses_native(game) => {
                let setup = self.some_setup(game)?;
                self.addon_profile(game, &setup).remove(component)
            }
            _ => windows::remove(&Self::folder(game)?, component),
        }
    }

    pub fn swap_dlss(&self, game: &Game, kind: dlss::Kind, version: &str) -> Result<()> {
        Self::check_closed(game)?;
        let lists = self.lists();
        let data = &lists.data;
        let to = kind.versions(&data.dlss).iter();
        let to = to
            .clone()
            .find(|v| v.version == version)
            .ok_or_else(|| Error::refused(format!("{version} is not in the list")))?;
        let found = dlss::find(&game.root).into_iter().find(|f| f.kind == kind);
        let found = found
            .ok_or_else(|| Error::refused(format!("This game has no {} files", kind.name())))?;
        dlss::swap(lists.downloads(&self.dirs.cache), &game.root, &found, to)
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
        let what = "ReShade is installed, but some shader packs are missing";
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
        let packs = self.packs_for(game, &self.lists());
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
                let packs = self.packs_for(game, &self.lists());
                let needed = with_required(&chosen, &packs);
                if let Some(id) = ids.iter().find(|id| needed.contains(id)) {
                    let name = |id: &String| {
                        let pack = packs.iter().find(|pack| pack.id == *id);
                        pack.map_or(id.clone(), |pack| pack.name.clone())
                    };
                    return Err(Error::refused(format!(
                        "Other packs for this game need {}",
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
                "{updated} updated. These did not update: {}",
                failed.join(". ")
            ))),
        }
    }

    pub fn install_native(&self, sandbox: &Sandbox) -> Result<()> {
        let runtime = native::Runtime::of(sandbox, &self.dirs);
        if let native::Status::Theirs(_) = runtime.status()? {
            return Ok(());
        }
        let version = self.options().native_reshade;
        let package = self.download(|from| native::fetch(from, version.as_deref()))?;
        runtime.install(&package, false)
    }

    pub fn remove_native(&self, sandbox: &Sandbox) -> Result<()> {
        native::Runtime::of(sandbox, &self.dirs).remove()
    }

    /// Gives a game this ReShade in place of the one it has, with the same shader packs and
    /// presets. What needs the Windows one goes with it (`Status::on_windows`). Nothing is taken
    /// out before the other is known to be possible, and here.
    pub fn switch_reshade(&self, game: &Game, to: Which, replace: bool) -> Result<()> {
        Self::check_closed(game)?;
        if game.kind != Kind::Windows {
            return match to {
                Which::Windows => Err(Error::refused("ReShade is for Windows games only")),
                Which::Native => self.set_native(game, true),
                Which::Off => self.set_native(game, false),
            };
        }
        let had_native = self.uses_native(game);
        if had_native || to == Which::Native {
            self.check_options(game)?;
        }
        let there = windows::on_reshade(&Self::folder(game)?.installed()?);
        if to == Which::Native {
            Self::check_native(game)?;
        }
        if to != Which::Windows && !there.is_empty() {
            self.own_overrides(game, to, &there)?;
        }
        let from = self.setup(game)?;
        let from = from.map(|from| (from.packs(), presets::chosen(&from), from));
        let next = match to {
            Which::Off => None,
            Which::Windows => game.folder().map(Setup::windows),
            Which::Native => Some(self.native_setup(game)),
        };
        // Its own settings from an earlier time stay.
        let was_new = next.as_ref().is_some_and(Setup::is_new);
        // Packs that could not be had keep nothing else from being carried over.
        let mut short = Ok(());
        match to {
            Which::Windows => {
                if had_native {
                    self.set_native(game, false)?;
                }
                if there.is_empty()
                    && let Err(problem) = self.install(game, &Component::ReShade, replace)
                {
                    let installed = Self::folder(game)?.installed()?;
                    if !windows::has_reshade(&installed) {
                        if had_native {
                            self.set_native(game, true)?;
                        }
                        return Err(problem);
                    }
                    short = Err(problem);
                }
            }
            Which::Native => {
                self.have_native(game)?;
                self.remove_all(game, &there)?;
                short = self.set_native(game, true);
                if short.is_err() && !self.uses_native(game) {
                    return short;
                }
            }
            Which::Off => {
                self.remove_all(game, &there)?;
                if had_native {
                    self.set_native(game, false)?;
                }
            }
        }
        self.follow(game)?;
        let is_other = had_native != (to == Which::Native);
        if let (Some((packs, chosen, from)), Some(next)) = (from, next)
            && is_other
        {
            presets::carry(&from, &chosen, &next)?;
            self.carry_packs(game, packs, was_new)?;
        }
        short
    }

    /// Whether a game's launcher can be told other options now.
    fn check_options(&self, game: &Game) -> Result<()> {
        self.launch(game)?;
        match &game.launcher {
            _ if !self.is_launcher_open(game) => Ok(()),
            Launcher::Steam { .. } => Err(Error::SteamOpen),
            _ => Err(Error::refused(format!(
                "Close {} first",
                game.launcher_name()
            ))),
        }
    }

    /// The DLL overrides of what is to go are Parasol's to take out, though the user may have
    /// pasted them. Tells before that what the launch options have against the native one.
    fn own_overrides(&self, game: &Game, to: Which, gone: &[Component]) -> Result<()> {
        let Some(now) = self.options_of(game) else {
            return Ok(());
        };
        let folder = Self::folder(game)?;
        let left = windows::dlls_without(&folder, gone)?;
        let mut added = self.choice(&game.id).added_dlls;
        let its = windows::dlls(&folder)?.into_iter();
        let its = its.filter(|dll| !left.contains(dll) && !added.contains(dll));
        added.extend(its.collect::<Vec<_>>());
        if to == Which::Native {
            let wanted = Wanted {
                dlls: left,
                native: Native::On(self.profile(game)),
                ..self.wanted(game, true)?
            };
            launch::apply(&now?, &added, &wanted)?;
        }
        self.change(|s| s.change(&game.id, |c| c.added_dlls = added))
    }

    fn remove_all(&self, game: &Game, all: &[Component]) -> Result<()> {
        // It would stop only the last of them.
        if let Some(prefix) = game.prefix.as_deref().filter(|_| Self::is_layer(game)) {
            registry::check_unused(prefix)?;
        }
        all.iter().try_for_each(|one| self.remove(game, one))
    }

    /// The packs of the ReShade a game had, beside those the one it has now had before.
    fn carry_packs(&self, game: &Game, packs: Vec<String>, was_new: bool) -> Result<()> {
        let mut packs: BTreeSet<String> = packs.into_iter().collect();
        if self.uses_native(game) {
            // It has these itself.
            packs.remove(HEADERS);
        }
        if packs.is_empty() {
            return Ok(());
        }
        if !was_new {
            packs.extend(self.some_setup(game)?.packs());
        }
        self.link_packs(game, &packs)
    }

    fn have_native(&self, game: &Game) -> Result<()> {
        let runtime = native::Runtime::of(&game.sandbox, &self.dirs);
        match runtime.status()?.is_usable() {
            true => Ok(()),
            false => self.install_native(&game.sandbox),
        }
    }

    /// Switches the native ReShade on or off for one game, installing it first if needed.
    fn set_native(&self, game: &Game, on: bool) -> Result<()> {
        if on {
            Self::check_native(game)?;
            self.have_native(game)?;
        }
        match &game.launcher {
            Launcher::Own(_) => {
                self.change(|s| s.change(&game.id, |c| c.native_reshade = Some(on)))?;
            }
            _ => self.write_options(game, Some(on))?,
        }
        // Until it is on, a Windows game has no profile to put them in.
        match on && self.some_setup(game)?.is_new() {
            true => self.first_packs(game),
            false => Ok(()),
        }
    }

    /// What starts a game Parasol starts itself, and the variables it needs.
    fn own_start(&self, game: &Game, command: &[String]) -> Result<Command> {
        let choice = self.choice(&game.id);
        let is_on = self.is_switched_on(game);
        if is_on {
            self.begin_profile(game)?;
        }
        let mut variables = launch::variables(&self.wanted(game, is_on)?)?;
        let mut command = command.to_vec();
        if game.kind == Kind::Windows {
            // Wine would start, and only then find nothing.
            if let Some(program) = command.first().map(Path::new).filter(|at| !at.is_file()) {
                let gone = std::io::ErrorKind::NotFound.into();
                return Err(Error::file(program, gone));
            }
            command.insert(0, wine()?.into());
            let prefix = game.prefix.as_ref().map(|at| at.display().to_string());
            variables.extend(prefix.map(|at| ("WINEPREFIX".to_string(), at)));
        }
        command.extend(launch::split(&choice.arguments.unwrap_or_default())?);
        own_command(&command, &game.sandbox, &variables)
    }

    /// What starts a game from outside of Parasol.
    pub(crate) fn starter(&self, game: &Game) -> Result<Vec<String>> {
        let Launcher::Own(command) = &game.launcher else {
            return launcher_command(game);
        };
        let command = self.own_start(game, command)?;
        let word = |word: &std::ffi::OsStr| word.to_string_lossy().into_owned();
        // Those with no value are taken out of Parasol's own surroundings, and are not there.
        let set = command
            .get_envs()
            .filter_map(|(name, value)| Some(format!("{}={}", word(name), word(value?))));
        let set: Vec<_> = set.collect();
        let mut out = Vec::new();
        if !set.is_empty() {
            out.push("env".into());
            out.extend(set);
        }
        out.push(word(command.get_program()));
        out.extend(command.get_args().map(word));
        Ok(out)
    }

    /// Starts a game the way its launcher would.
    pub fn start(&self, game: &Game) -> Result<()> {
        let is_own = matches!(game.launcher, Launcher::Own(_));
        let mut command = match &game.launcher {
            Launcher::Own(command) => self.own_start(game, command)?,
            _ => own_command(&launcher_command(game)?, &Sandbox::None, &[])?,
        };
        if let Some(folder) = game.folder().filter(|_| is_own) {
            command.current_dir(folder);
        }
        let started = command.spawn();
        let mut child = started.map_err(|e| Error::file(Path::new(command.get_program()), e))?;
        let (data, id) = (self.dirs.data.clone(), game.id.clone());
        let start = jiff::Timestamp::now();
        std::thread::spawn(move || {
            let ended = child.wait();
            if is_own && ended.is_ok() {
                let end = jiff::Timestamp::now();
                // It is only told as a session played, so there is nobody to tell of a failure.
                let _ = sessions::keep(&data, &id, vec![Session { start, end }]);
            }
        });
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
                "Before changing this setting, remove everything installed in this game",
            ));
        }
        self.change(|s| s.change(&game.id, |c| *c = after))
    }

    pub fn add(&self, executable: &Path) -> Result<()> {
        let added = Added {
            name: name_of(executable)
                .ok_or_else(|| Error::refused("Choose the program the game starts"))?,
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

/// Not seen to work together as a layer yet, so not offered.
fn not_with(other: &Component) -> String {
    format!(
        "{} is installed. You cannot use both together in a Vulkan game",
        other.name()
    )
}

/// The folder a game is in names it better than its program does (`Some Game/bin/x64/sg.exe`),
/// unless that folder is one many programs share.
fn name_of(executable: &Path) -> Option<String> {
    const INSIDE: [&str; 11] = [
        "bin", "bin32", "bin64", "binaries", "x64", "x86", "win32", "win64", "wingdk", "release",
        "retail",
    ];
    const SHARED: [&str; 8] = [
        "drive_c",
        "program files",
        "program files (x86)",
        "games",
        "downloads",
        "desktop",
        "home",
        "",
    ];
    let program = executable.file_stem()?.to_string_lossy().into_owned();
    let mut folders = executable.ancestors().skip(1).map(|at| {
        let name = at.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    });
    let folder = folders.find(|name| !INSIDE.contains(&name.to_lowercase().as_str()));
    folder
        .filter(|name| !SHARED.contains(&name.to_lowercase().as_str()))
        .or(Some(program))
}

/// Runs Windows' programs: umu gives them Proton, as Heroic and Lutris do.
fn wine() -> Result<&'static str> {
    // A test never starts the real one: it would make a prefix in the user's home.
    if cfg!(test) {
        return Ok("true");
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let is_there = |name: &str| std::env::split_paths(&path).any(|at| at.join(name).is_file());
    let known = ["umu-run", "wine"];
    known
        .into_iter()
        .find(|name| is_there(name))
        .ok_or_else(|| {
            Error::refused("Install umu-launcher or Wine to start this game from Parasol")
        })
}

/// What to paste in a launcher by hand for a line of options: Steam takes the line as it is, and
/// RecompLauncher with its own quotes; the others have lists, and Lutris one of its own for Wine's DLLs.
pub fn to_paste(game: &Game, line: &str) -> String {
    if matches!(game.launcher, Launcher::Steam { .. }) {
        return line.to_string();
    }
    if matches!(
        game.launcher,
        Launcher::Other {
            by: Other::Recomp,
            ..
        }
    ) {
        return recomp::text_of(line).unwrap_or_else(|_| line.to_string());
    }
    let is_lutris = matches!(game.launcher, Launcher::Lutris) && game.kind == Kind::Windows;
    let mut out = Vec::new();
    for (name, value) in launch::variables_in(line).unwrap_or_default() {
        match is_lutris && name == "WINEDLLOVERRIDES" {
            true => out.extend(
                launch::overrides(&value)
                    .iter()
                    .map(|(dll, how)| format!("DLL overrides: {dll} = {how}")),
            ),
            false => out.push(format!("{name}={value}")),
        }
    }
    let arguments = launch::arguments(line).filter(|text| !text.is_empty());
    out.extend(arguments.map(|text| format!("Arguments: {text}")));
    out.join("\n")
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
        Launcher::Lutris => lutris::address(first),
        Launcher::Other { start, .. } => return Ok(start.clone()),
        Launcher::Own(_) => return Err(Error::refused("There is nothing to start")),
    };
    let program: &[&str] = match (&game.launcher, &game.sandbox) {
        (_, Sandbox::Flatpak(id)) => &["flatpak", "run", id],
        (_, Sandbox::Snap) => &["snap", "run", "steam"],
        (Launcher::Steam { .. }, Sandbox::None) => &["steam"],
        _ => &["xdg-open"],
    };
    let program = program.iter().map(ToString::to_string);
    Ok(program.chain([address]).collect())
}

pub(crate) fn own_command(
    command: &[String],
    sandbox: &Sandbox,
    variables: &[(String, String)],
) -> Result<Command> {
    let (program, arguments) = command
        .split_first()
        .ok_or_else(|| Error::refused("There is nothing to start"))?;
    let mut out = Command::new(program);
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::install::{NEWEST, Payload, Rule};

    pub(crate) fn game(root: &Path, kind: Kind, launcher: Launcher) -> Game {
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
            played: Default::default(),
            prefix: None,
            rom: None,
            anticheat: vec!["BattlEye".into()],
        }
    }

    impl Parasol {
        pub(crate) fn know_latest(&self, component: Component, version: &str) {
            let latest = &mut self.known().lists.latest;
            latest.insert(component, version.into());
        }
    }

    pub(crate) fn setup() -> (tempfile::TempDir, Parasol, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let parasol = Parasol::new(Dirs::under(home.path())).unwrap();
        let root = home.path().join("game");
        std::fs::create_dir(&root).unwrap();
        (home, parasol, root)
    }

    pub(crate) fn put_reshade(root: &Path) {
        let package = Package {
            version: "1".into(),
            files: vec![Payload::new("x", "x", Rule::Owned)],
        };
        windows::place_reshade(&Folder::of_game(root), package, "dxgi.dll", false).unwrap();
    }

    #[test]
    fn two_parasols_keep_each_others_choices() {
        let (_home, one, _root) = setup();
        let two = Parasol::new(one.dirs.clone()).unwrap();
        let note = |parasol: &Parasol, id: &str| {
            let change = |s: &mut Settings| s.change(id, |c| c.note = id.into());
            parasol.change(change).unwrap();
        };
        note(&one, "a");
        note(&two, "b");
        note(&one, "c");
        let kept = Settings::load(&one.dirs.config).unwrap();
        assert_eq!(kept.games.len(), 3);
        assert_eq!(one.choice("b").note, "b");
    }

    #[test]
    fn a_line_is_not_taken_for_arguments() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        let set = |text: &str| parasol.set_arguments(&game, text);
        assert!(set("mangohud %command% -w").is_err());
        assert_eq!(parasol.choice(&game.id).arguments, None);
    }

    #[test]
    fn what_was_put_in_again_by_hand_is_not_tunes() {
        let (_home, parasol, root) = setup();
        let game = game(
            &root,
            Kind::Windows,
            Launcher::Own(vec!["/bin/true".into()]),
        );
        put_reshade(&root);
        let tuned = |c: &mut Choice| c.tuned = vec![Component::ReShade, Component::OptiScaler];
        parasol.change(|s| s.change(&game.id, tuned)).unwrap();
        parasol.remove(&game, &Component::ReShade).unwrap();
        assert_eq!(parasol.choice(&game.id).tuned, [Component::OptiScaler]);
    }

    #[test]
    fn only_what_is_installed_and_older_is_outdated() {
        let (home, parasol, root) = setup();
        let modded = Arc::new(game(&root, Kind::Windows, Launcher::Heroic));
        let other = home.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let bare = Arc::new(Game {
            id: "bare".into(),
            ..game(&other, Kind::Windows, Launcher::Heroic)
        });
        put_reshade(&root);
        let games = [modded, bare];
        let newest = |version: &str| parasol.know_latest(Component::ReShade, version);
        newest("2");
        let old = Outdated {
            game: "test".into(),
            component: Component::ReShade,
        };
        assert_eq!(parasol.outdated(&games), [old]);
        assert!(parasol.is_modded(&games[0]) && !parasol.is_modded(&games[1]));
        newest("1");
        assert_eq!(parasol.outdated(&games), []);
    }

    #[test]
    fn a_snapshot_is_old_once_its_release_has_another() {
        let (_home, parasol, root) = setup();
        let folder = root.join("Game/Binaries/Win64");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(root.join("Engine/Binaries")).unwrap();
        let unreal = Game {
            executable: Some(folder.join("game.exe")),
            ..game(&root, Kind::Windows, Launcher::Heroic)
        };
        put_reshade(&folder);
        let snapshot = Package {
            version: "snapshot 01234567".into(),
            files: vec![Payload::new("a.addon64", "x", Rule::Owned)],
        };
        let folder = Folder::of_game(&folder);
        folder
            .install(&Component::RenoDx, &snapshot, false, None)
            .unwrap();
        parasol.keep_games(&[Arc::new(unreal.clone())]).unwrap();
        let release = "https://api.github.com/repos/clshortfuse/renodx/releases/tags/snapshot";
        assert!(parasol.releases_of_use(&parasol.lists()).contains(release));

        let old = |digest: &str| {
            let answer = format!(
                r#"{{"tag_name": "snapshot", "assets": [{{"name": "renodx-unrealengine.addon64",
                    "browser_download_url": "https://x", "digest": "sha256:{digest}"}}]}}"#
            );
            web::tests::answered(&parasol.dirs.cache, release, &answer);
            let status = parasol.status(&unreal).unwrap();
            status.outdated().contains(&Component::RenoDx)
        };
        assert!(!old("0123456789"));
        assert!(old("9876543210"));
    }

    #[test]
    fn a_list_that_is_behind_brings_no_older_reshade() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        put_reshade(&root);
        let is_old = || {
            let status = parasol.status(&game).unwrap();
            status.outdated().contains(&Component::ReShade)
        };
        parasol.know_latest(Component::ReShade, "0.9");
        assert!(!is_old());
        // One chosen by the user is wanted, older or not.
        parasol
            .choose(&game, |c| {
                c.builds.insert(Component::ReShade, "0.9".into());
            })
            .unwrap();
        assert!(is_old());
    }

    #[test]
    fn what_is_installed_decides_the_variables() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        let status = parasol.status(&game).unwrap();
        let none = Launch::Options {
            now: String::new(),
            wanted: String::new(),
        };
        assert_eq!(status.launch, none);
        assert!(status.warnings[0].contains("BattlEye"));
        assert_eq!(status.native, native::Status::Missing);

        put_reshade(&root);
        let status = parasol.status(&game).unwrap();
        assert_eq!(
            variables(&parasol, &game),
            "WINEDLLOVERRIDES=dxgi=n,b;d3dcompiler_47=n,b"
        );
        let own = Game {
            launcher: Launcher::Own(vec![root.join("game.exe").display().to_string()]),
            prefix: Some("/p".into()),
            ..game.clone()
        };
        assert_eq!(parasol.status(&own).unwrap().launch, Launch::Own);
        let starter = parasol.starter(&own).unwrap();
        assert!(starter.contains(&"WINEPREFIX=/p".into()));
        assert_eq!(starter[starter.len() - 2], "true");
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
    fn a_game_of_a_known_engine_has_the_engines_mod_and_fixes() {
        let (_home, parasol, root) = setup();
        let bare = game(&root, Kind::Windows, Launcher::Heroic);
        let of = |status: &Status, component: Component| {
            let part = status.parts.iter().find(|part| part.component == component);
            part.unwrap().clone()
        };
        let status = parasol.status(&bare).unwrap();
        let none = of(&status, Component::RenoDx);
        assert_eq!(none.blocked.as_deref(), Some(NO_RENODX));
        assert!(
            status
                .addons
                .iter()
                .all(|one| one.role != Role::Recommended)
        );

        let folder = root.join("Game/Binaries/Win64");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(root.join("Engine/Binaries")).unwrap();
        let unreal = Game {
            executable: Some(folder.join("game.exe")),
            ..bare
        };
        let status = parasol.status(&unreal).unwrap();
        let found = of(&status, Component::RenoDx);
        assert_eq!(
            (found.blocked, found.about.holds),
            (None, vec!["ShortFuse".into()])
        );
        assert_eq!(status.mod_author.as_deref(), Some("ShortFuse"));
    }

    #[test]
    fn what_is_left_alone_is_not_told_to_be_old_and_tuning_is_taken_back() {
        let (_home, parasol, root) = setup();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        put_reshade(&root);
        let newest = BTreeMap::from([(Component::ReShade, "2".to_string())]);
        parasol.known().lists.latest = newest;
        let old = || {
            let status = parasol.status(&game).unwrap();
            parasol.outdated_in(&game, &status).len()
        };
        assert_eq!(old(), 1);
        let choose = |change: &dyn Fn(&mut Choice)| parasol.choose(&game, change).unwrap();
        choose(&|c| c.left_alone = [Component::ReShade].into());
        assert_eq!(old(), 0);
        // OptiScaler was there before, or is gone since.
        choose(&|c| c.tuned = vec![Component::ReShade, Component::OptiScaler]);
        parasol.untune(&game).unwrap();
        assert!(!parasol.is_modded(&game));
        assert!(parasol.choice(&game.id).tuned.is_empty());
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
        let Launch::Options { now, wanted } = parasol.status(&game).unwrap().launch else {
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
        // Typed there beside the Windows one: refused, but it can be switched off.
        assert!(parasol.wanted(&game, true).unwrap().native == Native::Never);
        assert!(parasol.wanted(&game, false).unwrap().native == Native::Off);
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

    #[test]
    fn a_game_in_an_emulator_has_its_settings_until_it_gets_its_own() {
        let (home, parasol, root) = setup();
        let mut emulator = game(&root, Kind::Emulator, Launcher::Own(vec!["true".into()]));
        (emulator.id, emulator.name) = ("emulator:x".into(), "RPCS3".into());
        let one = Game {
            id: "rom:RPCS3:1".into(),
            name: "Souls".into(),
            rom: Some(crate::games::roms::Rom {
                emulator: emulator.id.clone(),
                by: "RPCS3",
                console: "PlayStation 3",
                number: None,
                file: root.join("Souls (USA).iso"),
                picture: None,
            }),
            ..emulator.clone()
        };
        let profiles = home.path().join(".local/share/reshade/configurations");
        let ini = profiles.join("RPCS3/ReShade.ini");
        std::fs::create_dir_all(ini.parent().unwrap()).unwrap();
        std::fs::write(&ini, "[GENERAL]\nMine=1\n").unwrap();
        let switch = |game: &Game, on| {
            let on = |c: &mut Choice| c.native_reshade = Some(on);
            parasol.choose(game, on).unwrap();
        };
        assert!(!parasol.is_modded(&one));
        switch(&emulator, true);
        assert!(parasol.is_modded(&one) && parasol.follows(&one));
        // To look at it makes nothing.
        let status = parasol.status(&one).unwrap();
        assert!(status.native_on);
        assert_eq!(status.profile.as_deref(), Some("RPCS3-Souls_USA"));
        let own = profiles.join("RPCS3-Souls_USA/ReShade.ini");
        assert!(!own.exists());
        let command = parasol.starter(&one).unwrap();
        assert!(command.contains(&"RESHADE_PROFILE=RPCS3-Souls_USA".into()));
        assert!(std::fs::read_to_string(&own).unwrap().contains("Mine=1"));
        assert!(!parasol.follows(&one));
        switch(&one, false);
        assert!(!parasol.is_modded(&one) && parasol.is_modded(&emulator));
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
    fn a_windows_game_has_one_reshade_or_the_other() {
        let (home, parasol, root) = setup();
        let data = home.path().join(".local");
        std::fs::create_dir_all(data.join("lib/reshade")).unwrap();
        std::fs::write(data.join("lib/reshade/ReShade64.so"), "").unwrap();
        put_pack(&parasol, "SweetFX");
        parasol
            .change(|s| s.packs = Some(vec!["SweetFX".into()]))
            .unwrap();
        let mut game = game(&root, Kind::Windows, Launcher::Own(vec!["x.exe".into()]));
        game.name = "Kid: A".into();
        (game.arch, game.api) = (Some(Arch::X64), Some(Api::Dx12));
        let status = || parasol.status(&game).unwrap();
        assert!(status().native_blocked.is_none() && !status().native_on);
        assert!(!status().has_reshade && !parasol.is_modded(&game));

        parasol.set_native(&game, true).unwrap();
        let at = data.join("share/reshade/configurations/Kid_A");
        let packs = at.join("reshade-shaders/Packs");
        assert!(packs.join("SweetFX/Shaders/a.fx").is_file());
        assert!(!packs.join(HEADERS).exists());
        let on = status();
        assert!(on.native_on && on.has_reshade && parasol.is_modded(&game));
        assert_eq!(on.profile.as_deref(), Some("Kid: A"));
        // Those of the native ReShade, as RenoDX and its like cannot load in it.
        assert_eq!(on.addons.len(), 10);
        let part = |status: &Status, component| {
            let mut parts = status.parts.iter();
            parts.find(|p| p.component == component).unwrap().clone()
        };
        for component in [Component::ReShade, Component::Dxvk] {
            let blocked = part(&on, component).blocked.unwrap();
            assert!(blocked.contains("Native ReShade is on"), "{blocked}");
        }
        assert_eq!(on.reshade, Which::Native);
        assert!(on.windows_blocked.is_none() && on.on_windows.is_empty());
        assert!(part(&on, Component::OptiScaler).blocked.is_none());
        let wanted = parasol.wanted(&game, true).unwrap();
        assert_eq!(wanted.native, Native::On(Some("Kid: A".into())));
        assert!(parasol.play(&game, true).is_err());

        assert!(!on.has_loaded);
        let logs = data.join("share/reshade/logs/Kid_A");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("ReShade-explorer.log"), "").unwrap();
        assert!(!status().has_loaded);
        std::fs::write(logs.join("ReShade-game.log"), "").unwrap();
        assert!(status().has_loaded);

        parasol.set_native(&game, false).unwrap();
        assert!(!status().native_on && !parasol.is_modded(&game));
        assert_eq!(status().reshade, Which::Off);
        let small = Game {
            arch: Some(Arch::X86),
            executable: Some(home.path().join("other/game.exe")),
            ..game.clone()
        };
        let why = parasol.status(&small).unwrap().native_blocked.unwrap();
        assert!(why.contains("64-bit"), "{why}");
    }

    #[test]
    fn a_game_keeps_its_look_when_it_changes_its_reshade() {
        let (home, parasol, root) = setup();
        let data = home.path().join(".local");
        std::fs::create_dir_all(data.join("lib/reshade")).unwrap();
        std::fs::write(data.join("lib/reshade/ReShade64.so"), "").unwrap();
        for id in [HEADERS, "Lilium", "SweetFX", "Azen", "SmolbbsoopShaders"] {
            put_pack(&parasol, id);
        }
        let mut game = game(&root, Kind::Windows, Launcher::Own(vec!["x.exe".into()]));
        game.name = "Kid: A".into();
        let folder = Folder::of_game(&root);
        put_reshade(&root);
        for component in [Component::RenoDx, Component::Addon("relimiter".into())] {
            let name = format!("{}.addon64", component.name());
            let package = Package {
                version: "1".into(),
                files: vec![Payload::new(&name, "x", Rule::Owned)],
            };
            folder.install(&component, &package, false, None).unwrap();
        }
        parasol.set_packs(&game, &["SweetFX".into()], true).unwrap();
        let mine = home.path().join("Mine.ini");
        std::fs::write(&mine, "Techniques=A@a.fx\n").unwrap();
        parasol.add_preset(&game, &mine).unwrap();
        std::fs::write(root.join("Empty.ini"), "Techniques=\n").unwrap();
        let status = || parasol.status(&game).unwrap();
        let before = status();
        assert_eq!(before.reshade, Which::Windows);
        assert_eq!(before.on_windows.len(), 3);
        assert_eq!(before.on_windows.last(), Some(&Component::ReShade));
        assert!(before.native_blocked.is_none());

        // An earlier look of the same name is not lost.
        let at = data.join("share/reshade/configurations/Kid_A");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("Mine.ini"), "Techniques=B@b.fx\n").unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH;
        let file = std::fs::File::options()
            .write(true)
            .open(at.join("Mine.ini"))
            .unwrap();
        file.set_modified(old).unwrap();

        parasol.switch_reshade(&game, Which::Native, false).unwrap();
        let after = status();
        assert_eq!(after.reshade, Which::Native);
        assert!(folder.installed().unwrap().is_empty() && !root.join("dxgi.dll").exists());
        let on = after.packs.iter().filter(|pack| pack.is_on);
        let on: Vec<_> = on.map(|pack| pack.pack.id.as_str()).collect();
        assert_eq!(on, ["SweetFX"]);
        let presets: Vec<_> = after.presets.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(presets, ["Mine (1).ini", "Mine.ini"]);
        assert!(after.presets[1].is_chosen);
        let text = |name: &str| std::fs::read_to_string(at.join(name)).unwrap();
        assert!(text("Mine.ini").contains("a.fx") && text("Mine (1).ini").contains("b.fx"));

        parasol.switch_reshade(&game, Which::Off, false).unwrap();
        assert_eq!(status().reshade, Which::Off);
        assert!(at.join("Mine.ini").is_file() && root.join("Mine.ini").is_file());
    }

    #[test]
    fn the_launch_options_are_tried_before_a_reshade_is_taken_out() {
        let (home, parasol, root) = setup();
        let library = home.path().join(".local/lib/reshade/ReShade64.so");
        crate::base::files::write(&library, b"").unwrap();
        let game = game(&root, Kind::Windows, Launcher::Heroic);
        let config = heroic::config(&parasol.dirs, &game.sandbox);
        if heroic::running(&config) {
            return;
        }
        let write = |variables: &[(&str, &str)]| {
            let set = variables.iter();
            let set = set.map(|(key, value)| serde_json::json!({ "key": key, "value": value }));
            let set: Vec<_> = set.collect();
            let text = serde_json::json!({ "test": { "enviromentOptions": set } }).to_string();
            let at = config.join("GamesConfig/test.json");
            crate::base::files::write(&at, text.as_bytes()).unwrap();
        };
        for id in [HEADERS, "Lilium"] {
            put_pack(&parasol, id);
        }
        put_reshade(&root);
        let which = || parasol.status(&game).unwrap().reshade;
        // Another program's own; and one that keeps the native ReShade out.
        for other in [
            ("WINEDLLOVERRIDES", "opengl32=n,b"),
            ("DISABLE_RESHADE", "1"),
        ] {
            write(&[other]);
            assert!(parasol.switch_reshade(&game, Which::Native, false).is_err());
            assert_eq!(which(), Which::Windows);
        }
        // As Parasol gives it to be pasted.
        write(&[("WINEDLLOVERRIDES", "dxgi=n,b;d3dcompiler_47=n,b;x=b")]);
        parasol.switch_reshade(&game, Which::Native, false).unwrap();
        assert_eq!(which(), Which::Native);
        let line = heroic::launch_options(&config, "test");
        assert!(line.contains("RESHADE_ENABLE=1") && line.contains("x=b"));
        assert!(!line.contains("dxgi"), "{line}");
    }

    #[test]
    fn nothing_is_taken_out_when_the_other_reshade_cannot_load() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Own(vec!["x.exe".into()]));
        game.api = Some(Api::OpenGl);
        put_reshade(&root);
        assert!(parasol.switch_reshade(&game, Which::Native, false).is_err());
        assert_eq!(parasol.status(&game).unwrap().reshade, Which::Windows);
        let native = Game {
            kind: Kind::Native,
            ..game
        };
        assert!(
            parasol
                .switch_reshade(&native, Which::Windows, false)
                .is_err()
        );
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
    fn tune_leaves_reshade_to_luma() {
        let (_home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        let release = r#"{"tag_name": "1", "assets": [{"name": "Luma-Only_Luma.zip",
            "browser_download_url": "https://x"}]}"#;
        web::tests::answered(&parasol.dirs.cache, luma::RELEASE, release);
        parasol.known().lists.luma = Luma::load(&parasol.dirs.cache);
        let tunes = |game: &Game, hdr_mod| {
            let tune = Tune {
                hdr_mod,
                ..Tune::default()
            };
            Parasol::tunes_reshade(&parasol.status(game).unwrap(), &tune)
        };
        assert!(tunes(&game, true), "it has no HDR mod");
        game.name = "Only Luma".into();
        assert!(!tunes(&game, true) && tunes(&game, false));
        // Beside a ReShade that is there Luma is refused, and nothing is changed for it.
        put_reshade(&root);
        assert!(tunes(&game, true));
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
        let none = Some(Some(NO_RENODX.to_string()));
        assert_eq!(blocked(&game, Component::RenoDx), none);
        assert_eq!(blocked(&game, Component::ReFramework), None);
        std::fs::write(root.join("re_chunk_000.pak"), "").unwrap();
        assert_eq!(blocked(&game, Component::ReFramework), Some(None));
        // Proton has not made its folder yet.
        game.api = Some(Api::Vulkan);
        assert!(blocked(&game, Component::ReShade).unwrap().is_some());
        let refused = parasol.install(&game, &Component::ReShade, false);
        assert!(matches!(refused, Err(Error::Refused(_))));
        game.arch = Some(Arch::X86);
        assert!(blocked(&game, Component::OptiScaler).unwrap().is_some());
    }

    #[test]
    fn a_vulkan_game_knows_reshade_by_its_prefix() {
        let (home, parasol, root) = setup();
        let mut game = game(&root, Kind::Windows, Launcher::Heroic);
        game.api = Some(Api::Vulkan);
        let prefix = home.path().join("pfx");
        std::fs::create_dir(&prefix).unwrap();
        std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
        game.prefix = Some(prefix.clone());
        let part = |game: &Game, component: Component| {
            let parts = parasol.status(game).unwrap().parts;
            parts
                .into_iter()
                .find(|p| p.component == component)
                .unwrap()
        };
        assert_eq!(part(&game, Component::ReShade).blocked, None);
        let package = Package {
            version: "1".into(),
            files: ["ReShade64.dll", "ReShade64.json", "vulkan-1.dll"]
                .map(|name| Payload::new(name, name, Rule::Owned))
                .into(),
        };
        let folder = Folder::of_game(&root);
        parasol.place_layer(&game, &folder, package, false).unwrap();
        let layer = root.join("ReShade64.json");
        assert!(root.join("ReShade64.dll").is_file() && root.join("vulkan-1.dll").is_file());
        assert!(registry::has_layer(&prefix, Arch::X64, &layer));
        let status = parasol.status(&game).unwrap();
        assert_eq!(
            variables(&parasol, &game),
            "WINEDLLOVERRIDES=vulkan-1=n,b;d3dcompiler_47=n,b"
        );
        assert_eq!(status.warnings.len(), 1);
        assert!(part(&game, Component::OptiScaler).blocked.is_some());

        std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
        assert!(parasol.status(&game).unwrap().warnings[1].contains("Reinstall"));
        registry::set_layer(&prefix, Arch::X64, &layer, true).unwrap();
        parasol.remove(&game, &Component::ReShade).unwrap();
        assert!(!registry::has_layer(&prefix, Arch::X64, &layer));
        assert!(!root.join("vulkan-1.dll").exists());
    }

    #[test]
    fn a_game_added_by_hand_is_named_after_its_folder() {
        let name = |path: &str| name_of(Path::new(path)).unwrap();
        assert_eq!(
            name("/g/Some Game/Binaries/Win64/SG-Shipping.exe"),
            "Some Game"
        );
        assert_eq!(name("/g/Some Game/sg.exe"), "Some Game");
        assert_eq!(name("/home/a/Downloads/sg.exe"), "sg");
        assert_eq!(name("/p/drive_c/bin/sg.exe"), "sg");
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
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("game");
        std::fs::create_dir(&root).unwrap();
        let mut dirs = Dirs::under(home.path());
        dirs.cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-downloads");
        // GitHub answers more often to one it knows.
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            files::write(&dirs.config.join("github-token"), token.as_bytes()).unwrap();
        }
        let parasol = Parasol::new(dirs).unwrap();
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
            Launch::Options { wanted, .. } => to_paste(game, &wanted),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_games_of_the_last_scan_are_kept() {
        let (_home, parasol, root) = setup();
        assert!(parasol.kept_games().is_empty());
        let mut all = vec![Arc::new(game(&root, Kind::Windows, Launcher::Heroic))];
        for (by, console) in [
            ("RPCS3", "PlayStation 3"),
            ("PCSX2", "PlayStation 2"),
            ("Dolphin", "GameCube"),
            ("Dolphin", "Wii"),
            ("Eden", "Switch"),
        ] {
            let mut one = game(&root, Kind::Emulator, Launcher::Own(vec![by.into()]));
            one.played.last = Some(std::time::SystemTime::now());
            one.rom = Some(crate::games::roms::Rom {
                emulator: "emulator:/usr/bin/x".into(),
                by,
                console,
                number: None,
                file: "/a/b".into(),
                picture: None,
            });
            all.push(Arc::new(one));
        }
        let mut gone = game(&root, Kind::Windows, Launcher::Lutris);
        gone.root = root.join("gone");
        let kept: Vec<_> = all.iter().map(|one| (**one).clone()).collect();
        all.push(Arc::new(gone));
        parasol.keep_games(&all).unwrap();
        assert_eq!(parasol.kept_games(), kept);
        std::fs::write(parasol.games_at(), "[{\"id\": 1}]").unwrap();
        assert!(parasol.kept_games().is_empty());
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
        let wanted = [Component::ReShade, Component::RenoDx, Component::OptiScaler];
        for one in &status.parts {
            println!("{one:?}");
            assert_eq!(one.version.is_some(), wanted.contains(&one.component));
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

        for _ in 0..2 {
            parasol.tune(&game).unwrap();
            let installed = Folder::of_game(&root).installed().unwrap();
            assert_eq!(installed.keys().collect::<Vec<_>>(), [&Component::Luma]);
        }
        parasol.untune(&game).unwrap();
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
    fn real_downloads_of_other_versions_and_presets() {
        let (_home, parasol, root, game) = real_game("Unlisted", Api::Dx12);
        let version = |component: &Component| {
            let parts = parasol.status(&game).unwrap().parts.into_iter();
            let mut parts = parts.filter(|part| part.component == *component);
            parts.next().unwrap().version
        };
        parasol.install(&game, &Component::ReShade, false).unwrap();
        for build in ["6.4.1", NIGHTLY] {
            parasol
                .choose_build(&game, &Component::ReShade, build)
                .unwrap();
            let now = version(&Component::ReShade).unwrap();
            assert_eq!(now == build, build != NIGHTLY, "{now}");
        }
        let scaler = Component::OptiScaler;
        parasol.install(&game, &scaler, false).unwrap();
        assert!(!parasol.status(&game).unwrap().ready[0].can_choose);
        parasol.choose_build(&game, &scaler, NIGHTLY).unwrap();
        let before = std::fs::read_to_string(root.join(optiscaler::INI)).unwrap();
        for ready in parasol.status(&game).unwrap().ready {
            assert!(ready.can_choose);
            parasol.choose_ready(&game, Some(&ready.id)).unwrap();
            let ini = std::fs::read_to_string(root.join(optiscaler::INI)).unwrap();
            assert_ne!(ini, before, "{}", ready.id);
        }
        let enabler = root.join("OptiScaler/dlss-enabler-headless.dll");
        assert!(enabler.exists());
        assert!(root.join("OptiScaler/Streamline/nvngx_dlssg.dll").exists());
        parasol.choose_ready(&game, None).unwrap();
        assert!(!enabler.exists());
        // One of the user's own is kept in the cache as any download is.
        parasol.choose_build(&game, &scaler, NEWEST).unwrap();
        assert!(!root.join("OptiScaler").exists());
        parasol.remove(&game, &scaler).unwrap();
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_dxvk_hdr_and_the_asi_loader() {
        for (api, arch, name) in [
            (Api::Dx11, Arch::X64, "dxvk_dxgi.dll"),
            (Api::Dx9, Arch::X86, "dxvk_d3d9.dll"),
        ] {
            let (home, parasol, root, mut game) = real_game("Unlisted", api);
            game.arch = Some(arch);
            parasol.install(&game, &Component::Dxvk, false).unwrap();
            assert!(root.join(name).exists(), "{api:?}");
            let ini = std::fs::read_to_string(root.join("ReShade.ini")).unwrap();
            assert!(ini.contains(name), "{ini}");
            let conf = || std::fs::read_to_string(root.join("dxvk.conf")).unwrap();
            let before = conf();
            parasol.set_hdr_level(&game, 3).unwrap();
            assert_ne!(conf(), before);
            let refused = parasol.remove(&game, &Component::ReShade);
            assert!(refused.is_err());
            let asi = home.path().join("Mine.asi");
            std::fs::write(&asi, crate::base::pe::tests::made_up(arch, &[], &[])).unwrap();
            parasol.add_dll(&game, &asi, None).unwrap();
            assert!(parasol.remove(&game, &Component::AsiLoader).is_err());
            let all = [
                Component::Dll("Mine.asi".into()),
                Component::AsiLoader,
                Component::Dxvk,
                Component::ReShade,
            ];
            for component in all {
                parasol.remove(&game, &component).unwrap();
            }
            assert!(!root.join(name).exists());
        }
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_an_older_native_reshade() {
        let (_home, parasol, _, mut game) = real_game("Prey", Api::Dx11);
        game.kind = Kind::Native;
        parasol.install_native(&Sandbox::None).unwrap();
        let versions = parasol.status(&game).unwrap().native_versions;
        assert!(versions.len() > 1, "{versions:?}");
        let oldest = versions.last().unwrap();
        parasol
            .choose_native(&Sandbox::None, Some(oldest), false)
            .unwrap();
        assert_eq!(parasol.native_latest().as_ref(), Some(oldest));
        let there = native::Runtime::of(&Sandbox::None, &parasol.dirs).status();
        assert_eq!(there.unwrap(), native::Status::Installed(oldest.clone()));
        parasol.choose_native(&Sandbox::None, None, false).unwrap();
        let there = native::Runtime::of(&Sandbox::None, &parasol.dirs).status();
        assert_eq!(
            there.unwrap(),
            native::Status::Installed(versions[0].clone())
        );
    }

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_for_vulkan_and_directx_8() {
        for (api, arch, overrides) in [
            (Api::Vulkan, Arch::X64, "vulkan-1=n,b;d3dcompiler_47=n,b"),
            (Api::Vulkan, Arch::X86, "vulkan-1=n,b;d3dcompiler_47=n,b"),
            (Api::Dx8, Arch::X86, "d3d9=n,b;d3d8=n,b;d3dcompiler_47=n,b"),
        ] {
            let (home, parasol, root, mut game) = real_game("Unlisted", api);
            let prefix = home.path().join("pfx");
            std::fs::create_dir(&prefix).unwrap();
            std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
            (game.arch, game.prefix) = (Some(arch), Some(prefix));
            parasol.install(&game, &Component::ReShade, false).unwrap();
            let expected = format!("WINEDLLOVERRIDES={overrides}");
            assert_eq!(variables(&parasol, &game), expected);
            for file in left_in(&root) {
                if file.extension().is_some_and(|end| end == "dll") {
                    let dll = std::fs::read(&file).unwrap();
                    assert_eq!(crate::base::pe::arch(&dll), Some(arch), "{file:?}");
                }
            }
            parasol.remove(&game, &Component::ReShade).unwrap();
            assert_eq!(left_in(&root), Vec::<PathBuf>::new());
        }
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

    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_when_a_game_changes_its_reshade() {
        let (_home, parasol, root, game) = real_game("Prey", Api::Dx11);
        let status = || parasol.status(&game).unwrap();
        let on = || {
            let packs = status().packs.into_iter().filter(|pack| pack.is_on);
            let mut on: Vec<_> = packs.map(|pack| pack.pack.id).collect();
            on.retain(|id| id != HEADERS);
            on
        };
        parasol.switch_reshade(&game, Which::Native, false).unwrap();
        assert_eq!(status().reshade, Which::Native);
        let packs = on();
        assert!(!packs.is_empty());
        parasol
            .switch_reshade(&game, Which::Windows, false)
            .unwrap();
        assert_eq!((status().reshade, on()), (Which::Windows, packs.clone()));
        assert!(root.join("dxgi.dll").is_file());
        let limiter = Component::Addon("relimiter".into());
        parasol.install(&game, &limiter, false).unwrap();
        assert_eq!(status().on_windows, [limiter, Component::ReShade]);
        parasol.switch_reshade(&game, Which::Native, false).unwrap();
        assert_eq!((status().reshade, on()), (Which::Native, packs));
        assert!(!root.join("dxgi.dll").exists());
    }

    /// Third parties move and take down their packs: which ones are gone is told, not failed.
    #[test]
    #[ignore = "downloads from the projects' own servers"]
    fn real_downloads_of_every_shader_pack() {
        let (_home, parasol, _, game) = real_game("Prey", Api::Dx11);
        let packs = parasol.packs_for(&game, &parasol.lists());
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
