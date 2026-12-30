pub mod anticheat;
pub mod art;
pub mod emulators;
pub mod heroic;
pub mod lutris;
pub mod programs;
pub mod scan;
pub mod steam;

use crate::base::dirs::Dirs;
use crate::base::pe::{Api, Arch};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// A Windows program, run through Proton or Wine on Linux.
    Windows,
    Native,
    Emulator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launcher {
    Steam {
        root: PathBuf,
        app: String,
    },
    Heroic,
    Lutris,
    /// Started by Parasol: the program and its arguments.
    Own(Vec<String>),
}

/// What a launcher's programs can see of the home folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

#[derive(Clone, Debug)]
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
    pub anticheat: Vec<&'static str>,
    pub art: art::Art,
}

impl Game {
    /// Beside the executable, where Windows looks for a program's DLLs first.
    pub fn folder(&self) -> Option<&Path> {
        self.executable.as_deref()?.parent()
    }

    pub fn source(&self) -> &'static str {
        match (&self.launcher, &self.sandbox) {
            (Launcher::Steam { .. }, Sandbox::None) => "Steam",
            (Launcher::Steam { .. }, Sandbox::Flatpak(_)) => "Steam (Flatpak)",
            (Launcher::Steam { .. }, Sandbox::Snap) => "Steam (Snap)",
            (Launcher::Heroic, _) => "Heroic",
            (Launcher::Lutris, _) => "Lutris",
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

    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Windows if cfg!(windows) => "Windows",
            Kind::Windows if matches!(self.launcher, Launcher::Steam { .. }) => "Proton",
            Kind::Windows => "Wine",
            Kind::Native => "Native",
            Kind::Emulator => "Emulator",
        }
    }
}
