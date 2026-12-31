//! The Proton or Wine a Windows game runs with, what that build can be told and is told now, and the
//! programs that change it. Nothing is taken for granted of a build: they add, rename and drop
//! variables, so each is asked for at the release that is installed.

use super::proton_docs::{self, Described, KNOWN, is_name};
use super::steam;
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::files::plain_name;
use crate::base::{vdf, web};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

const WAYLAND: &str = "PROTON_ENABLE_WAYLAND";
/// Of the parts every Proton has, whether or not its script names them.
const SHARED: [&str; 12] = [
    "DXVK_HUD",
    "DXVK_FRAME_RATE",
    "VKD3D_FRAME_RATE",
    "DXVK_CONFIG",
    "DXVK_FILTER_DEVICE_NAME",
    "VKD3D_CONFIG",
    "VKD3D_FILTER_DEVICE_NAME",
    "MANGOHUD",
    "HOST_LC_ALL",
    "DXVK_LOG_LEVEL",
    "VKD3D_DEBUG",
    "WINEDEBUG",
];
/// Of the shared ones, that which Proton's script reads itself.
const OF_PROTON: &str = "HOST_LC_ALL";
/// What a script tells itself, and not the user it.
const INNER: [&str; 5] = [
    "PROTON_VERB",
    "PROTON_BUILD_NAME",
    "PROTON_DLL_COPY",
    "PROTON_RADV_VERSION",
    "PROTON_WAYLAND_VULKAN_LAYER_ORDER",
];

/// Where a variable is set. The first of these wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// The game's launch options.
    Launch,
    /// `~/.config/proton/config.ini`, for this game and for all: of Proton-Wineland.
    Game,
    Games,
    /// `user_settings.py` in the build's own folder, for each game that runs with it.
    Build,
}

/// One thing a Proton can be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub said: Described,
    pub value: Option<(String, From)>,
    /// The build's makers or its script name it.
    pub is_known: bool,
}

impl Setting {
    /// Whether it is on or off, and no more than that.
    pub fn is_switch(&self) -> bool {
        const SWITCHES: [&str; 5] = [
            "0 or 1",
            "0, 1 or unset",
            "1 or unset",
            "Set or unset",
            "0 or 1.",
        ];
        let values = self.said.values.as_deref();
        let is_plain = |(value, _): &(String, From)| matches!(value.as_str(), "" | "0" | "1");
        values.is_none_or(|values| SWITCHES.contains(&values))
            && self.value.as_ref().is_none_or(is_plain)
    }

    pub fn is_on(&self) -> bool {
        match (&self.value, &self.said.usual) {
            (Some((value, _)), _) => !value.is_empty() && value != "0",
            (None, Some(usual)) => usual == "On" || usual.starts_with("On "),
            (None, None) => false,
        }
    }

    /// What turns it the other way: the user's own is taken out where that is enough.
    pub fn turned(&self) -> Option<&'static str> {
        let without = Self {
            value: self.value.clone().filter(|(_, from)| *from != From::Launch),
            ..self.clone()
        };
        match self.is_on() {
            false => Some("1"),
            true if without.is_on() => Some("0"),
            // Below the launch options nothing is known of what is set further down.
            true => None,
        }
    }
}

/// All there is to show of the Proton of a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub proton: Proton,
    pub settings: Vec<Setting>,
    /// What its makers say of it was read; else the settings are described by Parasol alone.
    pub is_read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proton {
    /// As its launcher shows it.
    pub name: String,
    /// `GE-Proton11-16`, where its name does not tell.
    pub version: Option<String>,
    /// Else it is Wine without Proton's script, which reads none of Proton's variables.
    pub is_proton: bool,
    /// None of plain Wine, and of a build that is not here yet.
    folder: Option<PathBuf>,
    /// The names in its scripts.
    reads: BTreeSet<String>,
    /// Its repository on GitHub, and the release.
    source: Option<(String, String)>,
}

/// What a launcher says it runs a game with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runner {
    /// The folder of a Proton.
    Folder(PathBuf),
    /// The name of a Proton's folder, or of a Wine.
    Name(String),
    Wine(String),
}

/// What umu and Lutris call the newest GE-Proton there is.
pub const NEWEST_GE: &str = "GE-Proton";

impl Proton {
    /// Finds what a launcher runs a game with. `places` hold Protons, a folder each.
    pub fn run_by(runner: Runner, places: &[PathBuf]) -> Self {
        let bare = |name: String, is_proton: bool| Self {
            version: None,
            is_proton,
            folder: None,
            reads: BTreeSet::new(),
            source: source(None, Some(&name)).filter(|_| is_proton),
            name,
        };
        match runner {
            Runner::Wine(name) => bare(name, false),
            Runner::Folder(at) => read(&at).unwrap_or_else(|| {
                let name = at.file_name().unwrap_or_default().to_string_lossy();
                bare(name.into_owned(), true)
            }),
            Runner::Name(name) => {
                let found = match name.as_str() {
                    NEWEST_GE => newest_ge(places),
                    // Since its 11, GE's folder has the processor's kind after the version.
                    _ => [name.clone(), format!("{name}-{}", std::env::consts::ARCH)]
                        .iter()
                        .flat_map(|name| places.iter().map(move |at| at.join(name)))
                        .find(|at| at.join("proton").is_file()),
                };
                let is_proton = name.to_lowercase().contains("proton");
                let found = found.and_then(|at| read(&at));
                found.unwrap_or_else(|| bare(name, is_proton))
            }
        }
    }

    /// Only a build whose scripts were read is said to have none.
    pub fn has_no_hdr(&self) -> bool {
        !self.reads.is_empty() && !self.reads.contains(WAYLAND)
    }

    /// Its makers' page of this release.
    pub fn page(&self) -> Option<String> {
        let (repository, release) = self.source.as_ref()?;
        Some(format!(
            "https://github.com/{repository}/blob/{release}/README.md"
        ))
    }

    /// What its makers say of its variables.
    pub fn describe(&self, cache: &Path) -> Result<Vec<Described>> {
        const VALVES: &str = "README_PROTON.md";
        let (repository, release) = self
            .source
            .as_ref()
            .ok_or_else(|| Error::refused("The developer of this Proton build is unknown"))?;
        let read = |release: &str, file: &str| {
            // What a release says does not change.
            let days = if release == NEWEST { 7 } else { 365 };
            let fresh = Duration::from_secs(days * 24 * 60 * 60);
            let url = format!("https://raw.githubusercontent.com/{repository}/{release}/{file}");
            web::answer(cache, &url, fresh)
        };
        let own = read(release, "README.md")?;
        let mut out = proton_docs::read(&own);
        let is_there =
            |out: &[Described], name: &str| out.iter().any(|one: &Described| one.name == name);
        // Some keep Valve's own beside theirs.
        if own.contains(VALVES) {
            for one in proton_docs::read(&read(release, VALVES)?) {
                if !is_there(&out, &one.name) {
                    out.push(one);
                }
            }
        }
        // CachyOS tells of its own on its branch alone, which may be ahead of this release.
        if release != NEWEST {
            let ahead = read(NEWEST, "README.md").unwrap_or_default();
            for one in proton_docs::read(&ahead) {
                if self.reads.contains(&one.name) && !is_there(&out, &one.name) {
                    out.push(one);
                }
            }
        }
        Ok(out)
    }

    /// What is set for it in files, the one that wins first.
    pub fn kept_settings(&self, config: &Path, app: Option<&str>) -> Vec<(String, String, From)> {
        let mut out = Vec::new();
        let Some(folder) = &self.folder else {
            return out;
        };
        if folder.join("proton_config.py").is_file() {
            let text = std::fs::read_to_string(config.join("proton/config.ini"));
            let text = text.unwrap_or_default();
            let own = app.map(|app| (format!("steam:{app}"), From::Game));
            for (section, from) in own.into_iter().chain([("global".into(), From::Games)]) {
                let set = in_section(&text, &section);
                out.extend(set.into_iter().map(|(name, value)| (name, value, from)));
            }
        }
        let text = std::fs::read_to_string(folder.join("user_settings.py"));
        let set = in_python(&text.unwrap_or_default());
        out.extend(
            set.into_iter()
                .map(|(name, value)| (name, value, From::Build)),
        );
        out
    }

    /// All it can be told: as its makers have it, then what only its scripts name, then what is
    /// set and neither names.
    pub fn settings(
        &self,
        described: Vec<Described>,
        set: Vec<(String, String, From)>,
    ) -> Vec<Setting> {
        let known = |name: &str| KNOWN.iter().find(|one| one.name == name);
        let mut all = described;
        for one in &mut all {
            if one.about.is_empty()
                && let Some(known) = known(&one.name)
            {
                one.about.clone_from(&known.about);
            }
        }
        let is_there =
            |all: &[Described], name: &str| all.iter().any(|one: &Described| one.name == name);
        for one in KNOWN.iter() {
            let is_shared = SHARED.contains(&one.name.as_str());
            let is_its = self.reads.contains(&one.name)
                || is_shared && (self.is_proton || one.name != OF_PROTON);
            if is_its && !is_there(&all, &one.name) {
                all.push(one.clone());
            }
        }
        let bare = |name: &String, group: &str| Described {
            name: name.clone(),
            group: group.into(),
            ..Described::default()
        };
        for name in &self.reads {
            let is_shown = name.starts_with("PROTON_") && !INNER.contains(&name.as_str());
            if is_shown && !is_there(&all, name) {
                all.push(bare(name, "Named only in its script"));
            }
        }
        let number = all.len();
        for (name, ..) in &set {
            if !is_there(&all, name) {
                let about = known(name).cloned();
                all.push(about.unwrap_or_else(|| bare(name, "")));
            }
        }
        let all = all.into_iter().enumerate();
        let all = all.map(|(nth, said)| Setting {
            value: set
                .iter()
                .find(|(name, ..)| *name == said.name)
                .map(|(_, value, from)| (value.clone(), *from)),
            // The others may be for something else in the game's way, which Proton is not to know.
            // Bottles reads some of Proton's itself, for its Wine.
            is_known: nth < number || !self.is_proton || !said.name.starts_with("PROTON"),
            said,
        });
        all.collect()
    }
}

/// `NAME = value` in one section, as Python's `configparser` reads it.
fn in_section(text: &str, section: &str) -> Vec<(String, String)> {
    let mut is_in = false;
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            is_in = name == section;
        } else if let Some((name, value)) = line.split_once('=')
            && is_in
            && is_name(name.trim())
        {
            out.push((name.trim().into(), value.trim().into()));
        }
    }
    out
}

/// `"NAME": "value",` on lines of their own.
fn in_python(text: &str) -> Vec<(String, String)> {
    let word = |text: &str| {
        let text = text.trim();
        let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        Some(text[1..].split_once(quote)?.0.to_string())
    };
    let set = text.lines().filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        Some((word(name)?, word(value)?))
    });
    set.filter(|(name, _)| is_name(name)).collect()
}

fn tools(root: &Path) -> [PathBuf; 3] {
    [
        root.join("compatibilitytools.d"),
        PathBuf::from("/usr/share/steam/compatibilitytools.d"),
        PathBuf::from("/usr/local/share/steam/compatibilitytools.d"),
    ]
}

/// Where the Protons are that Steam has, which other launchers use too.
pub fn places(dirs: &Dirs) -> Vec<PathBuf> {
    let roots = steam::roots(dirs).into_iter();
    let of_steam = roots.flat_map(|(root, _)| {
        let libraries = steam::libraries(&root).into_iter();
        let libraries = libraries.map(|library| library.join("steamapps/common"));
        tools(&root).into_iter().chain(libraries)
    });
    // umu puts its own there, where there is no Steam yet too.
    let own = dirs.user_data.join("Steam/compatibilitytools.d");
    [own].into_iter().chain(of_steam).collect()
}

fn newest_ge(places: &[PathBuf]) -> Option<PathBuf> {
    let numbers = |at: &PathBuf| -> Option<Vec<u32>> {
        let name = at.file_name()?.to_str()?.strip_prefix(NEWEST_GE)?;
        let mut numbers = name.split('-');
        Some(vec![
            numbers.next()?.parse().ok()?,
            numbers.next()?.parse().ok()?,
        ])
    };
    let all = places.iter().flat_map(|at| inside(at));
    let all = all.filter(|at| at.join("proton").is_file());
    let all = all.filter_map(|at| Some((numbers(&at)?, at)));
    Some(all.max()?.1)
}

/// The one Steam starts the game with, or that it was last started with where Steam chooses.
pub fn of(root: &Path, app: &str, prefix: Option<&Path>) -> Option<Proton> {
    let tools = tools(root);
    let chosen = steam::tool_of(root, app);
    let chosen = chosen.and_then(|name| installed(&name, &tools).or_else(|| valves(root, &name)));
    let folder = chosen.or_else(|| last_used(prefix?))?;
    read(&folder)
}

fn inside(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path())
}

/// A tool's folder and the names in its file: Steam's own for it, and the one it shows.
fn named(folder: &Path) -> Option<(String, Option<String>)> {
    let text = std::fs::read_to_string(folder.join("compatibilitytool.vdf")).ok()?;
    let read = vdf::parse(&text).ok()?;
    let tool = read
        .at(&["compatibilitytools", "compat_tools"])?
        .children
        .first()?;
    Some((
        tool.key.clone(),
        tool.text("display_name").map(String::from),
    ))
}

fn installed(name: &str, places: &[PathBuf]) -> Option<PathBuf> {
    let mut folders = places.iter().flat_map(|at| inside(at));
    folders.find(|folder| named(folder).is_some_and(|(known, _)| known == name))
}

/// Valve's are apps: `proton_experimental` is `Proton - Experimental`, `proton_9` `Proton 9.0 (Beta)`.
fn valves(root: &Path, name: &str) -> Option<PathBuf> {
    let wanted = plain_name(name);
    let folders = steam::libraries(root)
        .into_iter()
        .flat_map(|library| inside(&library.join("steamapps/common")));
    folders
        .filter(|folder| {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            plain_name(&name).starts_with(&wanted) && folder.join("proton").is_file()
        })
        .min_by_key(|folder| folder.as_os_str().len())
}

/// Proton writes where its files are beside the game's prefix.
pub fn last_used(prefix: &Path) -> Option<PathBuf> {
    // The prefix itself is in `pfx`, beside it.
    let mut places = prefix.ancestors().take(2);
    let told = places.find_map(|at| std::fs::read_to_string(at.join("config_info")).ok())?;
    let within = Path::new(told.lines().nth(1)?);
    let mut above = within.ancestors();
    above
        .find(|at| at.join("proton").is_file())
        .map(Path::to_path_buf)
}

/// The quoted names in its scripts. Those of single games (`protonfixes/gamefixes-*`) say nothing
/// of the build.
fn named_in(folder: &Path) -> BTreeSet<String> {
    let folders = [
        folder.to_path_buf(),
        folder.join("protonfixes"),
        folder.join("upscalers"),
    ];
    let is_script = |at: &PathBuf| {
        let name = at.file_name().unwrap_or_default().to_string_lossy();
        name == "proton" || name.ends_with(".py") && !name.starts_with("user_settings")
    };
    let scripts = folders.iter().flat_map(|at| inside(at)).filter(is_script);
    let mut out = BTreeSet::new();
    for text in scripts.filter_map(|at| std::fs::read_to_string(at).ok()) {
        let words = text.split(['"', '\'']);
        out.extend(words.filter(|word| is_name(word)).map(String::from));
    }
    out
}

/// The branch a repository shows, for a build whose release is not known by a tag.
const NEWEST: &str = "HEAD";

/// ProtonPlus writes where it had a build from; the others are told by how they call themselves.
fn source(folder: Option<&Path>, version: Option<&str>) -> Option<(String, String)> {
    #[derive(Deserialize)]
    struct Kept {
        runner_endpoint: String,
        tag: String,
    }
    let is_plain = |text: &str| {
        let mut chars = text.chars();
        !text.is_empty() && chars.all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let kept = folder.and_then(|at| std::fs::read(at.join(".protonplus")).ok());
    let kept = kept.and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok());
    let kept = kept.and_then(|kept| {
        let at = kept.runner_endpoint;
        let at = at.strip_prefix("https://api.github.com/repos/")?;
        let (owner, rest) = at.split_once('/')?;
        let name = rest.split('/').next()?;
        let is_whole = [owner, name, &kept.tag].into_iter().all(is_plain);
        is_whole.then(|| (format!("{owner}/{name}"), kept.tag))
    });
    kept.or_else(|| {
        let version = version.filter(|version| is_plain(version))?;
        let of = |repository: &str, release: &str| Some((repository.into(), release.into()));
        match version {
            NEWEST_GE => of("GloriousEggroll/proton-ge-custom", NEWEST),
            _ if version.starts_with("GE-Proton") => {
                of("GloriousEggroll/proton-ge-custom", version)
            }
            _ if version.contains("wineland") => of("nanomatters/proton-salkim", version),
            _ if version.starts_with("cachyos-") => of("CachyOS/proton-cachyos", version),
            _ if version.starts_with("proton-") || version.starts_with("experimental-") => {
                of("ValveSoftware/Proton", NEWEST)
            }
            _ => None,
        }
    })
}

fn read(folder: &Path) -> Option<Proton> {
    if !folder.join("proton").is_file() {
        return None;
    }
    let shown = named(folder).and_then(|(name, shown)| shown.or(Some(name)));
    let name = shown.or_else(|| Some(folder.file_name()?.to_string_lossy().into_owned()))?;
    // Its time, then its name.
    let version = std::fs::read_to_string(folder.join("version")).ok();
    let version = version.and_then(|text| Some(text.split_whitespace().nth(1)?.to_string()));
    let reads = named_in(folder);
    Some(Proton {
        name,
        is_proton: true,
        source: source(Some(folder), version.as_deref()),
        version,
        reads,
        folder: Some(folder.to_path_buf()),
    })
}

/// The programs that change a game's Proton, or what is in its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Plus,
    Tricks,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Plus => "ProtonPlus",
            Self::Tricks => "Protontricks",
        }
    }

    fn flatpak(self) -> &'static str {
        match self {
            Self::Plus => "com.vysp3r.ProtonPlus",
            Self::Tricks => "com.github.Matoking.protontricks",
        }
    }

    pub fn page(self) -> String {
        format!("https://flathub.org/apps/{}", self.flatpak())
    }

    /// What starts it; none where it is not installed.
    pub fn command(self, dirs: &Dirs) -> Option<Vec<String>> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let program = self.name().to_lowercase();
        let mut there = std::env::split_paths(&path).map(|at| at.join(&program));
        if let Some(at) = there.find(|at| at.is_file()) {
            return Some(vec![at.to_string_lossy().into_owned()]);
        }
        let flatpaks = [
            dirs.user_data.join("flatpak"),
            PathBuf::from("/var/lib/flatpak"),
        ];
        let mut flatpaks = flatpaks
            .iter()
            .map(|at| at.join("app").join(self.flatpak()));
        flatpaks
            .any(|at| at.is_dir())
            .then(|| ["flatpak", "run", self.flatpak()].map(String::from).into())
    }
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

    const GE: &str = r#"self.check_environment("PROTON_ENABLE_WAYLAND", "wayland")
        self.check_environment("PROTON_DLSS_UPGRADE", "dlss")
        # PROTON_XESS_UPGRADE is told of only
        if self.env.get('PROTON_FSR4_UPGRADE'):"#;

    fn steam_with(games: &str) -> tempfile::TempDir {
        let steam = tempfile::tempdir().unwrap();
        put(
            steam.path().join("config/config.vdf"),
            &format!(
                "\"InstallConfigStore\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"CompatToolMapping\" {{ {games} }} }} }} }} }}"
            ),
        );
        let ge = steam.path().join("compatibilitytools.d/a folder");
        put(
            ge.join("compatibilitytool.vdf"),
            "\"compatibilitytools\" { \"compat_tools\" { \"GE Latest\" // Internal name\n { \"install_path\" \".\" \"display_name\" \"Proton-GE\" } } }",
        );
        put(ge.join("proton"), GE);
        put(ge.join("version"), "1796087067 GE-Proton11-16\n");
        for name in ["Proton 9.0 (Beta)", "Proton - Experimental"] {
            let valves = steam.path().join("steamapps/common").join(name);
            put(valves.join("proton"), "\"PROTON_LOG\"");
        }
        steam
    }

    #[test]
    fn the_build_a_game_runs_with_tells_what_it_can() {
        let steam = steam_with(
            r#""1" { "name" "GE Latest" } "2" { "name" "proton_9" } "3" { "name" "gone" } "4" { "name" "" } "0" { "name" "proton_experimental" }"#,
        );
        let of = |app: &str| of(steam.path(), app, None);
        let ge = of("1").unwrap();
        assert_eq!(ge.name, "Proton-GE");
        assert_eq!(ge.version.as_deref(), Some("GE-Proton11-16"));
        assert!(!ge.has_no_hdr());
        let names: Vec<_> = ge.reads.iter().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "PROTON_DLSS_UPGRADE",
                "PROTON_ENABLE_WAYLAND",
                "PROTON_FSR4_UPGRADE"
            ]
        );
        let at = |one: &Proton| one.page().unwrap();
        assert!(at(&ge).contains("proton-ge-custom/blob/GE-Proton11-16/"));
        let nine = of("2").unwrap();
        assert_eq!(nine.name, "Proton 9.0 (Beta)");
        assert!(nine.has_no_hdr() && nine.page().is_none());
        assert_eq!(of("3"), None);
        // Steam's own choice for all games.
        for app in ["4", "5"] {
            assert_eq!(of(app).unwrap().name, "Proton - Experimental");
        }
    }

    #[test]
    fn where_steam_does_not_say_it_is_the_last_one_used() {
        let steam = steam_with("");
        let prefix = steam.path().join("steamapps/compatdata/7");
        assert_eq!(of(steam.path(), "7", Some(&prefix)), None);
        let ge = steam.path().join("compatibilitytools.d/a folder");
        put(
            prefix.join("config_info"),
            &format!("11.0\n{}/files/share/fonts/\n", ge.display()),
        );
        for at in [&prefix, &prefix.join("pfx")] {
            let found = of(steam.path(), "7", Some(at)).unwrap();
            assert_eq!(found.name, "Proton-GE");
        }
    }

    #[test]
    fn what_a_launcher_names_is_found_among_the_protons() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["GE-Proton9-20", "GE-Proton10-4", "GE-Proton Latest"] {
            put(dir.path().join(name).join("proton"), GE);
        }
        let arch = std::env::consts::ARCH;
        let new = format!("GE-Proton11-1-{arch}");
        put(dir.path().join(&new).join("proton"), GE);
        let of = |runner| Proton::run_by(runner, &[dir.path().to_path_buf()]);
        let named = |name: &str| of(Runner::Name(name.into()));
        assert_eq!(named(NEWEST_GE).name, new);
        assert_eq!(named("GE-Proton11-1").name, new);
        assert_eq!(named("GE-Proton9-20").name, "GE-Proton9-20");
        assert_eq!(of(Runner::Folder(dir.path().join(&new))), named(&new));
        // One that is still to be downloaded can be read of all the same.
        let gone = named("GE-Proton12-1");
        assert!(gone.is_proton && !gone.has_no_hdr() && gone.page().is_some());

        for wine in [named("soda-9.0-1"), of(Runner::Wine("Wine".into()))] {
            assert!(!wine.is_proton && !wine.has_no_hdr() && wine.page().is_none());
            let set = vec![("PROTON_X".into(), "1".into(), From::Launch)];
            let settings = wine.settings(Vec::new(), set);
            let has = |name: &str| settings.iter().any(|one| one.said.name == name);
            assert!(has("DXVK_HUD") && !has(OF_PROTON));
            assert!(settings.iter().all(|one| one.is_known));
        }
    }

    #[test]
    fn a_build_says_where_it_is_from() {
        let dir = tempfile::tempdir().unwrap();
        let of = |version| source(Some(dir.path()), Some(version));
        let is = |repository: &str, release: &str| Some((repository.into(), release.into()));
        assert_eq!(
            of("cachyos-11.0-20261204-slr"),
            is("CachyOS/proton-cachyos", "cachyos-11.0-20261204-slr")
        );
        assert_eq!(
            of("experimental-11.0-20261209-x86_64"),
            is("ValveSoftware/Proton", "HEAD")
        );
        assert_eq!(of("mine"), None);
        assert_eq!(of("GE-Proton/../x"), None);
        let kept = |at: &str| {
            let text = format!(r#"{{"runner_endpoint": "{at}", "tag": "v1", "other": 1}}"#);
            put(dir.path().join(".protonplus"), &text);
        };
        kept("https://api.github.com/repos/a/b/releases");
        assert_eq!(of("GE-Proton1-1"), is("a/b", "v1"));
        kept("https://elsewhere.com/repos/a/b/releases");
        assert_eq!(of("mine"), None);
    }

    #[test]
    fn a_setting_is_turned_by_the_least_that_does_it() {
        let setting = |value: Option<(&str, From)>, usual: &str| Setting {
            said: Described {
                usual: Some(usual.into()),
                ..Described::default()
            },
            value: value.map(|(value, from)| (value.into(), from)),
            is_known: true,
        };
        for (one, is_on, turned) in [
            (setting(None, "Off"), false, Some("1")),
            (setting(None, "On in a Wayland session"), true, Some("0")),
            (setting(None, "Only sometimes"), false, Some("1")),
            (setting(Some(("1", From::Launch)), "Off"), true, None),
            (setting(Some(("1", From::Games)), "Off"), true, Some("0")),
            (setting(Some(("0", From::Launch)), "On"), false, Some("1")),
        ] {
            assert_eq!((one.is_on(), one.turned()), (is_on, turned), "{one:?}");
        }
    }

    #[test]
    #[ignore = "downloads"]
    fn real_downloads_of_what_protons_say_of_themselves() {
        let cache = tempfile::tempdir().unwrap();
        for (version, least) in [
            ("GE-Proton11-16", 60),
            ("cachyos-11.0-20261204-slr", 25),
            ("wineland-11.0-20261226", 80),
            ("experimental-11.0-20261209-x86_64", 20),
        ] {
            let proton = Proton {
                name: version.into(),
                version: Some(version.into()),
                is_proton: true,
                folder: None,
                reads: ["PROTON_DXVK_SAREK".to_string()].into(),
                source: source(None, Some(version)),
            };
            let said = proton.describe(cache.path()).unwrap();
            println!("{version}: {}", said.len());
            assert!(said.len() >= least, "{version}: {}", said.len());
            let log = said.iter().find(|one| one.name == "PROTON_LOG").unwrap();
            assert!(!log.about.is_empty() && !log.group.is_empty());
            let sarek = said.iter().any(|one| one.name == "PROTON_DXVK_SAREK");
            assert_eq!(
                sarek,
                version.contains("11.0-2026") && !version.starts_with("exp")
            );
        }
    }

    #[test]
    fn a_value_that_is_neither_on_nor_off_has_no_switch() {
        let of = |value: &str| Setting {
            said: Described {
                name: "PROTON_SOMETHING".into(),
                ..Described::default()
            },
            value: Some((value.into(), From::Launch)),
            is_known: false,
        };
        assert!(of("1").is_switch() && of("0").is_switch());
        assert!(!of("5").is_switch());
    }
}
