pub mod achievements;
pub mod anticheat;
pub mod appinfo;
pub mod art;
pub mod bottles;
pub mod emulators;
pub mod engine;
pub mod faugus;
pub mod gog;
pub mod heroic;
pub mod lutris;
pub mod others;
pub mod programs;
pub mod proton;
pub mod proton_docs;
pub mod recomp;
pub mod roms;
pub mod scan;
pub mod sessions;
pub mod steam;

use crate::base::dirs::Dirs;
use crate::base::pe::{Api, Arch};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// A Windows program, run through Proton or Wine.
    Windows,
    Native,
    Emulator,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Launcher {
    Steam {
        root: PathBuf,
        app: String,
    },
    Heroic,
    Lutris,
    Other {
        by: others::Other,
        /// The command that has it start the game.
        start: Vec<String>,
    },
    /// Started by Parasol: the program and its arguments.
    Own(Vec<String>),
}

/// What a launcher's programs can see of the home folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sandbox {
    None,
    Flatpak(String),
    /// Steam's Snap, the only one a game is found in.
    Snap,
}

pub const STEAM_FLATPAK: &str = "com.valvesoftware.Steam";

impl Sandbox {
    /// Where the Vulkan loader inside it looks for the user's layers.
    pub fn user_data(&self, dirs: &Dirs) -> PathBuf {
        match self {
            Sandbox::None => dirs.user_data.clone(),
            // Steam's Flatpak sets XDG_DATA_HOME itself (`FLATPAK_STEAM_XDG_DIRS_PREFIX`);
            // Flatpak gives every other application `data`.
            Sandbox::Flatpak(id) if id == STEAM_FLATPAK => {
                dirs.home.join(".var/app").join(id).join(".local/share")
            }
            Sandbox::Flatpak(id) => dirs.home.join(".var/app").join(id).join("data"),
            Sandbox::Snap => dirs.home.join("snap/steam/common/.local/share"),
        }
    }

    /// `XDG_CONFIG_HOME` inside it.
    pub fn user_config(&self, dirs: &Dirs) -> PathBuf {
        match self {
            Sandbox::None => dirs.user_config.clone(),
            Sandbox::Flatpak(id) if id == STEAM_FLATPAK => {
                dirs.home.join(".var/app").join(id).join(".config")
            }
            Sandbox::Flatpak(id) => dirs.home.join(".var/app").join(id).join("config"),
            Sandbox::Snap => dirs.home.join("snap/steam/common/.config"),
        }
    }

    /// `XDG_CACHE_HOME` inside it.
    pub fn user_cache(&self, dirs: &Dirs) -> PathBuf {
        match self {
            Sandbox::None => dirs.user_cache.clone(),
            Sandbox::Flatpak(id) if id == STEAM_FLATPAK => {
                dirs.home.join(".var/app").join(id).join(".cache")
            }
            Sandbox::Flatpak(id) => dirs.home.join(".var/app").join(id).join("cache"),
            Sandbox::Snap => dirs.home.join("snap/steam/common/.cache"),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Sandbox::None => "your system",
            Sandbox::Flatpak(_) => "Flatpak",
            Sandbox::Snap => "Snap",
        }
    }
}

/// What tells that a native program can draw with Vulkan. Only its own log would tell that it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Vulkan {
    Linked,
    /// It names the Vulkan library, to load it while it runs: it may draw with OpenGL instead.
    Loaded,
    Absent,
}

/// What a launcher's own records say, before the game's files are read.
#[derive(Clone, Debug)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub launcher: Launcher,
    pub sandbox: Sandbox,
    pub root: PathBuf,
    pub executable: Option<PathBuf>,
    pub kind: Option<Kind>,
    /// Wine's folder for the game, as its launcher names it.
    pub prefix: Option<PathBuf>,
    pub played: Played,
    /// Of a game an emulator runs.
    pub rom: Option<roms::Rom>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub launcher: Launcher,
    pub sandbox: Sandbox,
    pub root: PathBuf,
    pub kind: Kind,
    pub executable: Option<PathBuf>,
    /// Every program that may be the game, the likeliest first.
    pub executables: Vec<PathBuf>,
    pub arch: Option<Arch>,
    /// Of a Windows game.
    pub api: Option<Api>,
    /// Of a native game or an emulator.
    pub vulkan: Vulkan,
    pub anticheat: Vec<String>,
    pub art: art::Art,
    pub played: Played,
    /// Wine's folder for the game, once it was started there.
    pub prefix: Option<PathBuf>,
    /// Of a game an emulator runs: its `kind` and program are the emulator's.
    pub rom: Option<roms::Rom>,
}

/// As the game's launcher counted, or Parasol for what it starts; nothing where neither tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Played {
    pub last: Option<SystemTime>,
    pub minutes: u64,
    /// In the last two weeks.
    pub lately: u64,
}

impl Game {
    pub fn steam_app(&self) -> Option<&str> {
        match &self.launcher {
            Launcher::Steam { app, .. } => Some(app),
            _ => None,
        }
    }

    /// The folder Steam makes for a game that runs with Proton, `compatdata/<app>`: the prefix is
    /// inside it.
    pub fn compat_folder(&self) -> Option<&Path> {
        self.steam_app()?;
        let prefix = self.prefix.as_deref()?;
        prefix.ends_with("pfx").then(|| prefix.parent())?
    }

    /// Beside the executable, where Windows looks for a program's DLLs first.
    pub fn folder(&self) -> Option<&Path> {
        self.executable.as_deref()?.parent()
    }

    /// The id of the emulator it runs in.
    pub fn emulator(&self) -> Option<&str> {
        self.rom.as_ref().map(|rom| rom.emulator.as_str())
    }

    pub fn source(&self) -> &'static str {
        if let Some(rom) = &self.rom {
            return rom.console;
        }
        match (&self.launcher, &self.sandbox) {
            (Launcher::Steam { .. }, Sandbox::None) => "Steam",
            (Launcher::Steam { .. }, Sandbox::Flatpak(_)) => "Steam (Flatpak)",
            (Launcher::Steam { .. }, Sandbox::Snap) => "Steam (Snap)",
            (Launcher::Heroic, _) => match self.id.split(':').nth(1) {
                Some("epic") => "Epic (Heroic)",
                Some("gog") => "GOG (Heroic)",
                Some("amazon") => "Amazon (Heroic)",
                _ => "Heroic",
            },
            (Launcher::Lutris, _) => "Lutris",
            (Launcher::Other { by, .. }, _) => by.name(),
            (Launcher::Own(_), _) if self.id.starts_with("gog:") => "GOG",
            (Launcher::Own(_), Sandbox::Flatpak(_)) => "Flatpak",
            (Launcher::Own(command), _) if self.kind == Kind::Emulator => {
                let image = |c: &String| c.to_ascii_lowercase().ends_with(".appimage");
                match command.first().is_some_and(image) {
                    true => "AppImage",
                    false => "Installed",
                }
            }
            (Launcher::Own(_), _) => "Added by you",
        }
    }

    /// Who starts it, as the user calls it.
    pub fn launcher_name(&self) -> &'static str {
        match self.launcher {
            Launcher::Steam { .. } => "Steam",
            Launcher::Heroic => "Heroic",
            Launcher::Lutris => "Lutris",
            Launcher::Other { by, .. } => by.name(),
            Launcher::Own(_) => "Parasol",
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Windows if matches!(self.launcher, Launcher::Steam { .. }) => "Proton",
            Kind::Windows => "Wine",
            Kind::Native => "Native",
            Kind::Emulator => self.rom.as_ref().map_or("Emulator", |rom| rom.by),
        }
    }
}
