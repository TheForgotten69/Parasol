use super::{Found, Launcher, Played, STEAM_FLATPAK, Sandbox};
use crate::base::dirs::Dirs;
use crate::base::error::{Error, Result};
use crate::base::{files, process, vdf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Every Steam installed, each once.
pub fn roots(dirs: &Dirs) -> Vec<(PathBuf, Sandbox)> {
    let flatpak = Sandbox::Flatpak(STEAM_FLATPAK.into());
    let known = [
        (dirs.user_data.join("Steam"), Sandbox::None),
        (dirs.home.join(".local/share/Steam"), Sandbox::None),
        (dirs.home.join(".steam/steam"), Sandbox::None),
        (dirs.home.join(".steam/root"), Sandbox::None),
        (flatpak.user_data(dirs).join("Steam"), flatpak),
        (Sandbox::Snap.user_data(dirs).join("Steam"), Sandbox::Snap),
    ];
    let mut seen = BTreeSet::new();
    known
        .into_iter()
        .filter_map(|(path, sandbox)| Some((std::fs::canonicalize(path).ok()?, sandbox)))
        .filter(|(path, _)| path.join("steamapps").is_dir() && seen.insert(path.clone()))
        .collect()
}

pub(super) fn libraries(root: &Path) -> Vec<PathBuf> {
    let listed = ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"]
        .iter()
        .find_map(|at| std::fs::read_to_string(root.join(at)).ok())
        .and_then(|text| vdf::parse(&text).ok())
        .unwrap_or_default();
    let mut out = vec![root.to_path_buf()];
    if let Some(folders) = listed.child("libraryfolders") {
        // Up to 2021 a library was its path alone, not a block.
        let paths = folders.children.iter().filter_map(|n| {
            n.text("path")
                .or_else(|| n.value.as_deref().filter(|_| n.key.parse::<u32>().is_ok()))
        });
        out.extend(paths.filter_map(|path| std::fs::canonicalize(path).ok()));
    }
    let mut seen = BTreeSet::new();
    out.retain(|path| seen.insert(path.clone()));
    out
}

const TOOLS: [&str; 4] = ["Proton", "Steam Linux Runtime", "Steamworks", "SteamVR"];

pub struct Library {
    pub games: Vec<Found>,
    /// The apps the user has set to run through a compatibility tool.
    pub to_proton: BTreeSet<String>,
}

pub fn games(root: &Path, sandbox: &Sandbox) -> Library {
    let played = played(root);
    let mut to_proton = set_to_proton(root);
    let mut games = Vec::new();
    for library in libraries(root) {
        let apps = library.join("steamapps");
        for entry in std::fs::read_dir(&apps).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Some((app, name, folder)) = std::fs::read_to_string(entry.path())
                .ok()
                .and_then(|text| manifest(&text))
            else {
                continue;
            };
            let folder = apps.join("common").join(folder);
            if TOOLS.iter().any(|tool| name.starts_with(tool)) || !folder.is_dir() {
                continue;
            }
            let prefix = apps.join("compatdata").join(&app);
            if prefix.join("pfx").is_dir() {
                to_proton.insert(app.clone());
            }
            games.push(Found {
                id: format!("steam:{app}"),
                name,
                played: played.get(&app).copied().unwrap_or_default(),
                launcher: Launcher::Steam {
                    root: root.to_path_buf(),
                    app,
                },
                sandbox: sandbox.clone(),
                root: folder,
                executable: None,
                kind: None,
                prefix: Some(prefix),
                rom: None,
            });
        }
    }
    Library { games, to_proton }
}

fn manifest(text: &str) -> Option<(String, String, String)> {
    let root = vdf::parse(text).ok()?;
    let app = root.child("AppState")?;
    let get = |key: &str| app.text(key).map(String::from);
    Some((get("appid")?, get("name")?, get("installdir")?))
}

/// The tools Steam runs games with, by app; `0` is that of every other.
fn tools(root: &Path) -> Vec<(String, String)> {
    let steam = ["InstallConfigStore", "Software", "Valve", "Steam"];
    std::fs::read_to_string(root.join("config/config.vdf"))
        .ok()
        .and_then(|text| vdf::parse(&text).ok())
        .and_then(|root| {
            let apps = root.at(&steam)?.child("CompatToolMapping")?;
            let set = apps.children.iter().filter_map(|app| {
                let tool = app.text("name").filter(|tool| !tool.is_empty())?;
                Some((app.key.clone(), tool.to_string()))
            });
            Some(set.collect())
        })
        .unwrap_or_default()
}

pub(super) fn tool_of(root: &Path, app: &str) -> Option<String> {
    let tools = tools(root);
    let of = |app: &str| tools.iter().find(|(one, _)| one == app);
    of(app).or_else(|| of("0")).map(|(_, tool)| tool.clone())
}

fn set_to_proton(root: &Path) -> BTreeSet<String> {
    let tools = tools(root).into_iter();
    // The Linux runtimes are listed here too, and run native games.
    let set = tools.filter(|(_, tool)| !tool.starts_with("steamlinuxruntime"));
    set.map(|(app, _)| app).collect()
}

const APPS: [&str; 5] = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"];

/// The settings of the account last signed in.
fn local_config(root: &Path) -> Result<PathBuf> {
    let users = root.join("userdata");
    let config = |account: &str| users.join(account).join("config/localconfig.vdf");
    let recent = std::fs::read_to_string(root.join("config/loginusers.vdf"))
        .ok()
        .and_then(|text| vdf::parse(&text).ok())
        .and_then(|root| {
            let users = &root.child("users")?.children;
            let user = users.iter().find(|u| u.text("MostRecent") == Some("1"))?;
            // The account number is the lower half of the 64-bit Steam ID.
            Some((user.key.parse::<u64>().ok()? & 0xffff_ffff).to_string())
        });
    if let Some(path) = recent
        .map(|account| config(&account))
        .filter(|p| p.is_file())
    {
        return Ok(path);
    }
    std::fs::read_dir(&users)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| config(&e.file_name().to_string_lossy()))
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
        .max()
        .map(|(_, path)| path)
        .ok_or_else(|| Error::refused("No Steam account has signed in on this computer yet"))
}

/// The number of the account last signed in.
pub fn account(root: &Path) -> Option<String> {
    let config = local_config(root).ok()?;
    let user = config.parent()?.parent()?;
    Some(user.file_name()?.to_string_lossy().into_owned())
}

pub fn launch_options(root: &Path, app: &str) -> Result<String> {
    let text = files::read_text(&local_config(root)?)?;
    let config = vdf::parse(&text)?;
    Ok(config
        .at(&APPS)
        .and_then(|apps| apps.child(app)?.text("LaunchOptions"))
        .unwrap_or_default()
        .to_string())
}

/// When each app was played, and for how long, by the account last signed in.
fn played(root: &Path) -> BTreeMap<String, Played> {
    // Steam opened in 2003, and writes one day after 1970 for a date it does not know.
    const OLDEST: u64 = 1_063_000_000;
    let config = local_config(root)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| vdf::parse(&text).ok());
    let apps = config.as_ref().and_then(|config| config.at(&APPS));
    let of_app = |app: &vdf::Node| {
        let number = |key: &str| app.text(key).and_then(|n| n.parse::<u64>().ok());
        let last = number("LastPlayed").filter(|last| *last > OLDEST);
        let played = Played {
            last: last.map(|last| SystemTime::UNIX_EPOCH + Duration::from_secs(last)),
            minutes: number("Playtime").unwrap_or_default(),
            lately: number("Playtime2wks").unwrap_or_default(),
        };
        (app.key.clone(), played)
    };
    apps.into_iter()
        .flat_map(|apps| &apps.children)
        .map(of_app)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screenshot {
    pub picture: PathBuf,
    pub small: PathBuf,
}

/// Those the account last signed in took of an app, the newest first.
pub fn screenshots(root: &Path, app: &str) -> Vec<Screenshot> {
    let user = local_config(root).ok();
    let user = user.as_deref().and_then(|config| config.parent()?.parent());
    let Some(folder) = user.map(|at| at.join("760/remote").join(app).join("screenshots")) else {
        return Vec::new();
    };
    let taken = std::fs::read_dir(&folder).into_iter().flatten().flatten();
    // Steam names them by when they were taken.
    let mut names: Vec<_> = taken
        .map(|entry| entry.file_name())
        .filter(|name| name.to_string_lossy().ends_with(".jpg"))
        .collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    let of = |name: std::ffi::OsString| {
        let picture = folder.join(&name);
        let small = folder.join("thumbnails").join(&name);
        Screenshot {
            small: if small.is_file() {
                small
            } else {
                picture.clone()
            },
            picture,
        }
    };
    names.into_iter().map(of).collect()
}

pub fn running() -> bool {
    process::named("steam")
}

/// What closing Steam for a moment takes, apart from the real one for a test.
trait Client {
    fn is_open(&self) -> bool;
    /// A game it started runs, and would be closed with it.
    fn is_playing(&self) -> bool;
    fn ask(&self, to: Ask) -> Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Close,
    Open,
}

struct Real<'a>(&'a Sandbox);

impl Client for Real<'_> {
    fn is_open(&self) -> bool {
        running()
    }

    fn is_playing(&self) -> bool {
        // Each game runs under one of these: `reaper SteamLaunch AppId=… -- …`.
        process::named_with("reaper", "SteamLaunch")
    }

    fn ask(&self, to: Ask) -> Result<()> {
        use std::os::unix::process::CommandExt;
        let words: &[&str] = match self.0 {
            Sandbox::None => &["steam"],
            Sandbox::Flatpak(id) => &["flatpak", "run", id],
            Sandbox::Snap => &["snap", "run", "steam"],
        };
        let mut command = std::process::Command::new(words[0]);
        command.args(&words[1..]);
        if to == Ask::Close {
            command.arg("-shutdown");
        }
        // Parasol's own AppImage sets these.
        for name in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
            command.env_remove(name);
        }
        // Steam goes on when Parasol is stopped from a terminal.
        let started = command.process_group(0).spawn();
        let mut child = started.map_err(|e| Error::file(Path::new(words[0]), e))?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

/// Does `work` with Steam closed, and opens it again if it was open.
pub fn while_closed(sandbox: &Sandbox, work: impl FnOnce() -> Result<()>) -> Result<()> {
    // It may sync a game's saves first.
    while_closed_in(&Real(sandbox), Duration::from_secs(60), work)
}

fn while_closed_in(
    steam: &impl Client,
    patience: Duration,
    work: impl FnOnce() -> Result<()>,
) -> Result<()> {
    const LOOK: Duration = Duration::from_millis(250);
    if !steam.is_open() {
        return work();
    }
    if steam.is_playing() {
        return Err(Error::refused(
            "Closing Steam would also close a running game. Close the game first",
        ));
    }
    steam.ask(Ask::Close)?;
    let asked = std::time::Instant::now();
    let mut gone = 0;
    // Its own script may start it once more for an update.
    while gone < 3 {
        if asked.elapsed() > patience {
            return Err(Error::refused(
                "Steam is still open, so nothing changed. Close Steam manually and try again",
            ));
        }
        std::thread::sleep(LOOK.min(patience / 10));
        gone = if steam.is_open() { 0 } else { gone + 1 };
    }
    let done = work();
    let opened = steam.ask(Ask::Open);
    done.and(opened)
}

/// Steam keeps its settings in memory and writes them over the file when it closes, so it must
/// not run. The file as it was is kept beside it.
pub fn set_launch_options(root: &Path, app: &str, options: &str) -> Result<()> {
    if running() {
        return Err(Error::SteamOpen);
    }
    let path = local_config(root)?;
    let text = files::read_text(&path)?;
    let changed = with_options(&text, app, options)?;
    if changed == text {
        return Ok(());
    }
    files::write(&path.with_extension("vdf.parasol-backup"), text.as_bytes())?;
    files::write(&path, changed.as_bytes())
}

fn with_options(text: &str, app: &str, options: &str) -> Result<String> {
    let config = vdf::parse(text)?;
    let apps = config.at(&APPS).ok_or_else(|| {
        Error::refused("Steam settings do not list any games yet. Set the launch options in Steam")
    })?;
    let value = vdf::quoted(options);
    let known = apps.child(app);
    let (at, new) = match (known, known.and_then(|app| app.child("LaunchOptions"))) {
        (_, Some(set)) => (set.at.clone(), value),
        (_, None) if options.is_empty() => return Ok(text.to_string()),
        (Some(app), None) => (
            app.at.start..app.at.start,
            format!("\t\"LaunchOptions\"\t\t{value}\n\t\t\t\t\t"),
        ),
        (None, None) => (
            apps.at.start..apps.at.start,
            format!(
                "\t{}\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t{value}\n\t\t\t\t\t}}\n\t\t\t\t",
                vdf::quoted(app)
            ),
        ),
    };
    let mut out = text.to_string();
    out.replace_range(at, &new);
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    const CONFIG: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"10\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-w \\\"a b\\\"\"\n\t\t\t\t\t\t\"Playtime\"\t\t\"5\"\n\t\t\t\t\t}\n\t\t\t\t\t\"20\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"7\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    fn options(text: &str, app: &str) -> Option<String> {
        let root = vdf::parse(text).unwrap();
        let app = root.at(&APPS)?.child(app)?;
        app.text("LaunchOptions").map(String::from)
    }

    #[test]
    fn options_are_set_and_nothing_else_moves() {
        assert_eq!(options(CONFIG, "10").as_deref(), Some("-w \"a b\""));
        for app in ["10", "20", "30"] {
            let wanted = "A='x y' %command% -say \"hi\" C:\\x";
            let changed = with_options(CONFIG, app, wanted).unwrap();
            assert_eq!(options(&changed, app).as_deref(), Some(wanted), "{app}");
            let root = vdf::parse(&changed).unwrap();
            let apps = root.at(&APPS).unwrap();
            assert_eq!(apps.child("10").unwrap().text("Playtime"), Some("5"));
            assert_eq!(apps.child("20").unwrap().text("Playtime"), Some("7"));
        }
        assert_eq!(with_options(CONFIG, "20", "").unwrap(), CONFIG);
    }

    /// A Steam that is closed once it was asked for this long.
    struct Made {
        open: std::cell::Cell<bool>,
        plays: bool,
        obeys: bool,
        asked: std::cell::RefCell<Vec<Ask>>,
    }

    impl Client for Made {
        fn is_open(&self) -> bool {
            self.open.get()
        }
        fn is_playing(&self) -> bool {
            self.plays
        }
        fn ask(&self, to: Ask) -> Result<()> {
            self.asked.borrow_mut().push(to);
            if self.obeys {
                self.open.set(to == Ask::Open);
            }
            Ok(())
        }
    }

    #[test]
    fn steam_is_closed_for_the_work_and_opened_again() {
        let run = |open, plays, obeys, fails: bool| {
            let steam = Made {
                open: std::cell::Cell::new(open),
                plays,
                obeys,
                asked: Default::default(),
            };
            let mut worked = false;
            let done = while_closed_in(&steam, Duration::from_millis(100), || {
                assert!(!steam.is_open());
                worked = true;
                match fails {
                    true => Err(Error::refused("no")),
                    false => Ok(()),
                }
            });
            (done.is_ok(), worked, steam.asked.take())
        };
        let both = vec![Ask::Close, Ask::Open];
        assert_eq!(run(true, false, true, false), (true, true, both.clone()));
        // It comes back whatever became of the work.
        assert_eq!(run(true, false, true, true), (false, true, both));
        assert_eq!(run(false, false, true, false), (true, true, vec![]));
        assert_eq!(run(true, true, true, false), (false, false, vec![]));
        let stays = run(true, false, false, false);
        assert_eq!(stays, (false, false, vec![Ask::Close]));
    }

    #[test]
    fn games_are_read_from_every_library() {
        let (steam, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let library = vdf::quoted(&other.path().to_string_lossy());
        put(
            steam.path().join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"/none\" }} \"1\" {{ \"path\" {library} }} }}"
            ),
        );
        put(
            steam.path().join("config/config.vdf"),
            "\"InstallConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"CompatToolMapping\" { \"1\" { \"name\" \"proton_10\" } \"3\" { \"name\" \"steamlinuxruntime_4\" } } } } } }",
        );
        for (nth, name) in [(1, "One"), (2, "Two"), (9, "Proton 10")] {
            let apps = other.path().join("steamapps");
            put(
                apps.join(format!("appmanifest_{nth}.acf")),
                &format!(
                    "\"AppState\" {{ \"appid\" \"{nth}\" \"name\" \"{name}\" \"installdir\" \"{name}\" }}"
                ),
            );
            std::fs::create_dir_all(apps.join("common").join(name)).unwrap();
        }
        std::fs::create_dir_all(other.path().join("steamapps/compatdata/2/pfx")).unwrap();
        let library = games(steam.path(), &Sandbox::None);
        let mut names: Vec<_> = library.games.iter().map(|g| g.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["One", "Two"]);
        assert_eq!(library.to_proton, BTreeSet::from(["1".into(), "2".into()]));
    }

    #[test]
    fn the_account_last_signed_in_is_used() {
        let steam = tempfile::tempdir().unwrap();
        for account in ["5", "6"] {
            put(
                steam
                    .path()
                    .join(format!("userdata/{account}/config/localconfig.vdf")),
                &CONFIG.replace("-w", account),
            );
        }
        put(
            steam.path().join("config/loginusers.vdf"),
            "\"users\" { \"76561197960265733\" { \"MostRecent\" \"1\" } \"76561197960265734\" { \"MostRecent\" \"0\" } }",
        );
        assert_eq!(launch_options(steam.path(), "10").unwrap(), "5 \"a b\"");
        assert_eq!(played(steam.path())["20"].minutes, 7);
    }

    #[test]
    fn screenshots_are_the_newest_first() {
        let steam = tempfile::tempdir().unwrap();
        let user = steam.path().join("userdata/5");
        put(user.join("config/localconfig.vdf"), CONFIG);
        let at = user.join("760/remote/20/screenshots");
        for name in [
            "20250101_1.jpg",
            "20260101_1.jpg",
            "thumbnails/20260101_1.jpg",
            "x.vr",
        ] {
            put(at.join(name), "");
        }
        let found = screenshots(steam.path(), "20");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].small, at.join("thumbnails/20260101_1.jpg"));
        assert_eq!(found[1].small, at.join("20250101_1.jpg"));
        assert!(screenshots(steam.path(), "10").is_empty());
    }

    #[test]
    fn a_date_steam_does_not_know_is_none() {
        let steam = tempfile::tempdir().unwrap();
        for (written, known) in [("86400", None), ("1790000000", Some(1_790_000_000))] {
            put(
                steam.path().join("userdata/5/config/localconfig.vdf"),
                &CONFIG.replace("\"7\"", &format!("\"7\" \"LastPlayed\" \"{written}\"")),
            );
            let last = played(steam.path())["20"].last;
            let known = known.map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s));
            assert_eq!(last, known, "{written}");
        }
    }
}
