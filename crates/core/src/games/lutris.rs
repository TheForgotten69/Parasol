use super::{Found, Kind, Launcher, Played, Sandbox};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::{files, process};
use crate::install::launch;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use yaml_rust2::yaml::Hash;
use yaml_rust2::{Yaml, YamlEmitter, YamlLoader};

const FLATPAK: &str = "net.lutris.Lutris";

/// Lutris' own folders, as its sandbox has them.
#[derive(Clone, Debug)]
pub struct Place {
    data: PathBuf,
    config: PathBuf,
}

impl Place {
    pub fn of(dirs: &Dirs, sandbox: &Sandbox) -> Self {
        let (data, config) = match sandbox {
            Sandbox::Flatpak(id) => {
                let inside = dirs.home.join(".var/app").join(id);
                (inside.join("data"), inside.join("config"))
            }
            _ => (dirs.user_data.clone(), dirs.user_config.clone()),
        };
        Self {
            data: data.join("lutris"),
            config: config.join("lutris"),
        }
    }

    fn rows(&self) -> Vec<Row> {
        let database = self.data.join("pga.db");
        match database.is_file() {
            true => rows(&database).unwrap_or_default(),
            false => Vec::new(),
        }
    }

    /// Lutris moved these from its settings to its data; both are read.
    fn file(&self, relative: &str) -> Option<PathBuf> {
        let places = [&self.config, &self.data].map(|at| at.join(relative));
        places.into_iter().find(|at| at.is_file())
    }
}

pub fn games(dirs: &Dirs) -> Vec<Found> {
    [Sandbox::None, Sandbox::Flatpak(FLATPAK.into())]
        .iter()
        .flat_map(|sandbox| read(&Place::of(dirs, sandbox), sandbox))
        .collect()
}

const OVERRIDES: &str = "WINEDLLOVERRIDES";

/// What Lutris keeps of a game that Parasol may change.
struct Kept {
    file: PathBuf,
    all: Hash,
    /// Its variables, which add to those every game has.
    variables: Vec<(String, String)>,
    /// Wine's DLLs by a list of their own: Lutris writes it over a variable of that name.
    dlls: Vec<(String, String)>,
    arguments: String,
    is_wine: bool,
}

fn yaml(path: &Path) -> Result<Hash> {
    let failed = |what: String| Error::format(format!("{}: {what}", path.display()));
    let mut read = YamlLoader::load_from_str(&files::read_text(path)?)
        .map_err(|e| failed(e.to_string()))?
        .into_iter();
    match read.next() {
        Some(Yaml::Hash(all)) if read.next().is_none() => Ok(all),
        None => Ok(Hash::new()),
        _ => Err(failed("not as Lutris writes it".into())),
    }
}

fn key(name: &str) -> Yaml {
    Yaml::String(name.into())
}

fn written(value: &Yaml) -> Option<String> {
    match value {
        Yaml::String(text) | Yaml::Real(text) => Some(text.clone()),
        Yaml::Integer(number) => Some(number.to_string()),
        Yaml::Boolean(is) => Some(is.to_string()),
        Yaml::Null => Some(String::new()),
        _ => None,
    }
}

fn pairs(list: Option<&Yaml>) -> Option<Vec<(String, String)>> {
    let list = list?.as_hash()?.iter();
    let pair = |(name, value): (&Yaml, &Yaml)| Some((written(name)?, written(value)?));
    Some(list.filter_map(pair).collect())
}

impl Kept {
    fn read(place: &Place, slug: &str) -> Result<Self> {
        let row = place.rows().into_iter().find(|row| row.slug == slug);
        let row = row.ok_or_else(|| Error::refused("Lutris no longer has this game"))?;
        let file = place.file(&format!("games/{}.yml", row.config));
        let file = file.ok_or_else(|| Error::refused("Lutris has no settings of this game"))?;
        let all = yaml(&file)?;
        let of = |section: &str, name: &str| all.get(&key(section))?.as_hash()?.get(&key(name));
        // A game's own list stands in place of the one all of Wine's games have.
        let every = || {
            let every = yaml(&place.file("runners/wine.yml")?).ok()?;
            pairs(every.get(&key("wine"))?.as_hash()?.get(&key("overrides")))
        };
        Ok(Self {
            variables: pairs(of("system", "env")).unwrap_or_default(),
            dlls: pairs(of("wine", "overrides"))
                .or_else(every)
                .unwrap_or_default(),
            arguments: of("game", "args").and_then(written).unwrap_or_default(),
            is_wine: row.runner == "wine",
            file,
            all,
        })
    }

    fn line(&self) -> String {
        let mut set = self.variables.clone();
        if self.is_wine {
            set.retain(|(name, _)| name != OVERRIDES);
            let dlls = self.dlls.iter().map(|(name, how)| format!("{name}={how}"));
            let dlls = dlls.collect::<Vec<_>>().join(";");
            if !dlls.is_empty() {
                set.push((OVERRIDES.into(), dlls));
            }
        }
        launch::line_of(&set, &self.arguments)
    }

    fn set(&mut self, section: &str, name: &str, value: Yaml) {
        let section = self
            .all
            .entry(key(section))
            .or_insert_with(|| Yaml::Hash(Hash::new()));
        if !matches!(section, Yaml::Hash(_)) {
            *section = Yaml::Hash(Hash::new());
        }
        let Yaml::Hash(section) = section else { return };
        let is_empty = match &value {
            Yaml::Hash(list) => list.is_empty(),
            Yaml::String(text) => text.is_empty(),
            _ => false,
        };
        // An empty list of DLLs is kept: it stands in place of every game's.
        if is_empty && name != "overrides" {
            section.remove(&key(name));
        } else {
            section.insert(key(name), value);
        }
    }
}

fn list(pairs: impl IntoIterator<Item = (String, String)>) -> Yaml {
    let pairs = pairs.into_iter();
    Yaml::Hash(
        pairs
            .map(|(name, value)| (Yaml::String(name), Yaml::String(value)))
            .collect(),
    )
}

/// What Lutris starts a game with, as a line of launch options.
pub fn launch_options(place: &Place, slug: &str) -> Result<String> {
    Ok(Kept::read(place, slug)?.line())
}

/// Lutris writes a game's settings whole when they are changed there, so it must not run. The
/// file as it was is kept beside it.
pub fn set_launch_options(place: &Place, slug: &str, line: &str) -> Result<()> {
    if process::named("lutris") {
        return Err(Error::refused(
            "Close Lutris first: it would write its own settings over these",
        ));
    }
    let mut kept = Kept::read(place, slug)?;
    if kept.line() == line {
        return Ok(());
    }
    let mut set = launch::variables_in(line)?;
    if kept.is_wine {
        let at = set.iter().position(|(name, _)| name == OVERRIDES);
        let dlls = at.map(|at| set.remove(at).1).unwrap_or_default();
        kept.set("wine", "overrides", list(launch::overrides(&dlls)));
    }
    kept.set("system", "env", list(set));
    let arguments = launch::arguments(line).unwrap_or_default();
    kept.set("game", "args", Yaml::String(arguments));
    let mut text = String::new();
    YamlEmitter::new(&mut text)
        .dump(&Yaml::Hash(kept.all))
        .map_err(|e| Error::format(format!("{}: {e}", kept.file.display())))?;
    let before = files::read(&kept.file)?;
    files::write(&kept.file.with_extension("yml.parasol-backup"), &before)?;
    files::write(&kept.file, format!("{text}\n").as_bytes())
}

struct Row {
    slug: String,
    name: String,
    runner: String,
    folder: Option<String>,
    config: String,
    played: Played,
}

fn rows(database: &Path) -> rusqlite::Result<Vec<Row>> {
    let opened = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    opened
        .prepare(
            "SELECT * FROM games \
             WHERE installed = 1 AND runner IN ('wine', 'linux') \
             AND slug IS NOT NULL AND name IS NOT NULL AND configpath IS NOT NULL",
        )?
        .query_map([], |row| {
            // An older Lutris counts neither.
            let last: Option<i64> = row.get("lastplayed").unwrap_or_default();
            let hours: Option<f64> = row.get("playtime").unwrap_or_default();
            let last = last.and_then(|last| u64::try_from(last).ok());
            let last = last.filter(|last| *last > 0);
            Ok(Row {
                slug: row.get("slug")?,
                name: row.get("name")?,
                runner: row.get("runner")?,
                folder: row.get("directory")?,
                config: row.get("configpath")?,
                played: Played {
                    last: last.map(|at| SystemTime::UNIX_EPOCH + Duration::from_secs(at)),
                    minutes: hours.map_or(0, |hours| (hours * 60.).round() as u64),
                    lately: 0,
                },
            })
        })?
        .collect()
}

fn read(place: &Place, sandbox: &Sandbox) -> Vec<Found> {
    place
        .rows()
        .into_iter()
        .filter_map(|row| {
            let folder = row.folder.filter(|f| !f.is_empty()).map(PathBuf::from);
            let file = place.file(&format!("games/{}.yml", row.config));
            let text = file.and_then(|at| std::fs::read_to_string(at).ok());
            let set = |key: &str| set(text.as_deref()?, key);
            let executable = set("exe")
                .map(|exe| folder.as_ref().map_or(exe.clone(), |f| f.join(&exe)))
                .filter(|exe| exe.is_file());
            let root = folder
                .filter(|f| f.is_dir())
                .or_else(|| Some(executable.as_ref()?.parent()?.to_path_buf()))?;
            Some(Found {
                id: format!("lutris:{}", row.slug),
                name: row.name,
                launcher: Launcher::Lutris,
                sandbox: sandbox.clone(),
                root,
                executable,
                prefix: set("prefix"),
                played: row.played,
                kind: Some(match row.runner.as_str() {
                    "linux" => Kind::Native,
                    _ => Kind::Windows,
                }),
            })
        })
        .collect()
}

fn set(config: &str, key: &str) -> Option<PathBuf> {
    let read = YamlLoader::load_from_str(config).ok()?;
    Some(read.first()?["game"][key].as_str()?.into())
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

    #[test]
    fn dlls_go_to_wines_own_list_and_variables_to_theirs() {
        let home = tempfile::tempdir().unwrap();
        let place = Place::of(&Dirs::under(home.path()), &Sandbox::None);
        std::fs::create_dir_all(&place.data).unwrap();
        let file = place.data.join("games/one-1.yml");
        put(
            file.clone(),
            "game:\n  args: -a\n  exe: one.exe\nsystem:\n  env:\n    A: 1\nwine:\n  version: ge\n",
        );
        put(
            place.data.join("runners/wine.yml"),
            "wine:\n  overrides:\n    x: b\n",
        );
        let made = Connection::open(place.data.join("pga.db")).unwrap();
        made.execute_batch(
            "CREATE TABLE games (slug TEXT, name TEXT, runner TEXT, directory TEXT, \
             configpath TEXT, installed INTEGER, lastplayed INTEGER, playtime REAL); \
             INSERT INTO games VALUES ('one', 'One', 'wine', '/', 'one-1', 1, 7, 1.5);",
        )
        .unwrap();
        let played = place.rows()[0].played;
        assert_eq!((played.minutes, played.last.is_some()), (90, true));
        let before = "A=1 WINEDLLOVERRIDES=x=b %command% -a";
        assert_eq!(launch_options(&place, "one").unwrap(), before);
        assert!(launch_options(&place, "two").is_err());
        let line = "B=2 A=1 WINEDLLOVERRIDES='x=b;dxgi=n,b' %command%";
        if process::named("lutris") {
            assert!(set_launch_options(&place, "one", line).is_err());
            return;
        }
        set_launch_options(&place, "one", line).unwrap();
        let read = YamlLoader::load_from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(read[0]["wine"]["overrides"]["dxgi"].as_str(), Some("n,b"));
        assert_eq!(read[0]["wine"]["version"].as_str(), Some("ge"));
        assert_eq!(read[0]["system"]["env"]["A"].as_str(), Some("1"));
        assert_eq!(read[0]["game"]["exe"].as_str(), Some("one.exe"));
        assert!(read[0]["game"]["args"].is_badvalue());
        assert_eq!(launch_options(&place, "one").unwrap(), line);
        set_launch_options(&place, "one", "").unwrap();
        assert_eq!(launch_options(&place, "one").unwrap(), "");
    }

    #[test]
    fn installed_games_are_read_with_their_programs() {
        let home = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(home.path());
        let lutris = home.path().join(".local/share/lutris");
        std::fs::create_dir_all(&lutris).unwrap();
        let game = home.path().join("Games/one");
        put(game.join("bin/one.exe"), "");
        put(
            lutris.join("games/one-1.yml"),
            "game:\n  exe: bin/one.exe\n  prefix: /p\nsystem: {}\n",
        );
        put(
            home.path().join(".config/lutris/games/two-2.yml"),
            &format!("game:\n  exe: '{}'\n", game.join("bin/one.exe").display()),
        );
        let made = Connection::open(lutris.join("pga.db")).unwrap();
        made.execute_batch(&format!(
            "CREATE TABLE games (slug TEXT, name TEXT, runner TEXT, directory TEXT, \
             configpath TEXT, installed INTEGER); \
             INSERT INTO games VALUES ('one', 'One', 'wine', '{}', 'one-1', 1), \
             ('two', 'Two', 'linux', '', 'two-2', 1), \
             ('steam', 'Steam game', 'steam', '', 'x', 1), \
             ('gone', 'Gone', 'wine', '/none', 'gone', 1), \
             ('three', 'Three', 'wine', '', 'three', 0);",
            game.display()
        ))
        .unwrap();
        let found = games(&dirs);
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].id.as_str(), found[0].kind),
            ("lutris:one", Some(Kind::Windows))
        );
        assert_eq!(found[0].root, game);
        assert_eq!(found[0].prefix.as_deref(), Some(Path::new("/p")));
        assert_eq!(found[1].kind, Some(Kind::Native));
        assert_eq!(found[1].root, game.join("bin"));
    }
}
