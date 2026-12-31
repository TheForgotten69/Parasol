//! Launchers that keep a game's launch options in a file of their own, and start one of their games
//! by a command.

use super::art::Art;
use super::proton::{self, Runner};
use super::{Found, Game, bottles, faugus, recomp};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::process;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Other {
    Recomp,
    Faugus,
    Bottles,
}

pub fn games(dirs: &Dirs) -> Vec<(Found, Art)> {
    [
        recomp::games(dirs),
        faugus::games(dirs),
        bottles::games(dirs),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Other {
    pub fn name(self) -> &'static str {
        match self {
            Other::Recomp => "RecompLauncher",
            Other::Faugus => "Faugus",
            Other::Bottles => "Bottles",
        }
    }

    pub fn is_open(self) -> bool {
        match self {
            Other::Recomp => process::named("recomplauncher"),
            Other::Faugus => ["faugus.launcher", "faugus.runner"]
                .iter()
                .any(|name| process::has_module(name)),
            Other::Bottles => ["bottles", "bottles-cli"]
                .iter()
                .any(|name| process::named(name)),
        }
    }

    pub fn runner(self, dirs: &Dirs, game: &Game) -> Option<Runner> {
        match self {
            // It takes the best it finds, and Proton writes down which that was.
            Other::Recomp => {
                let prefix = game.prefix.as_deref()?;
                let is_wines = prefix.ends_with("wine") && prefix.is_dir();
                proton::last_used(prefix)
                    .map(Runner::Folder)
                    .or_else(|| is_wines.then(|| Runner::Wine("Wine".into())))
            }
            Other::Faugus => faugus::runner(dirs, game),
            Other::Bottles => bottles::runner(game),
        }
    }

    /// What it starts a game with, as a line of launch options.
    pub fn launch_options(self, dirs: &Dirs, game: &Game) -> Result<String> {
        match self {
            Other::Recomp => recomp::launch_options(&recomp::library(dirs, &game.sandbox), game),
            Other::Faugus => faugus::launch_options(&faugus::list(dirs, &game.sandbox), game),
            Other::Bottles => bottles::launch_options(game),
        }
    }

    /// Each keeps its settings in memory and writes them whole, so it must not run.
    pub fn set_launch_options(self, dirs: &Dirs, game: &Game, line: &str) -> Result<()> {
        if self.is_open() {
            return Err(Error::refused(format!(
                "Close {} first. Otherwise, it will overwrite these settings with its own",
                self.name()
            )));
        }
        if self.launch_options(dirs, game)? == line {
            return Ok(());
        }
        match self {
            Other::Recomp => {
                recomp::set_launch_options(&recomp::library(dirs, &game.sandbox), game, line)
            }
            Other::Faugus => {
                faugus::set_launch_options(&faugus::list(dirs, &game.sandbox), game, line)
            }
            Other::Bottles => bottles::set_launch_options(game, line),
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::games::{Kind, Launcher};

    /// All that finding its launch options needs is its id.
    pub(in crate::games) fn game(id: &str) -> Game {
        let home = tempfile::tempdir().unwrap();
        let launcher = Launcher::Own(Vec::new());
        Game {
            id: id.into(),
            ..crate::parasol::tests::game(home.path(), Kind::Windows, launcher)
        }
    }
}
