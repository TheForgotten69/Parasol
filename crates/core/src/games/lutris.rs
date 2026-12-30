use super::{Found, Kind, Launcher, Sandbox};
use crate::base::dirs::Dirs;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use yaml_rust2::YamlLoader;

pub fn games(dirs: &Dirs) -> Vec<Found> {
    const FLATPAK: &str = "net.lutris.Lutris";
    let inside = dirs.home.join(".var/app").join(FLATPAK);
    let mut out = read(
        &dirs.user_data.join("lutris"),
        &dirs.user_config.join("lutris"),
        &Sandbox::None,
    );
    out.extend(read(
        &inside.join("data/lutris"),
        &inside.join("config/lutris"),
        &Sandbox::Flatpak(FLATPAK.into()),
    ));
    out
}

struct Row {
    slug: String,
    name: String,
    runner: String,
    folder: Option<String>,
    config: String,
}

fn rows(database: &Path) -> rusqlite::Result<Vec<Row>> {
    let opened = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    opened
        .prepare(
            "SELECT slug, name, runner, directory, configpath FROM games \
             WHERE installed = 1 AND runner IN ('wine', 'linux') \
             AND slug IS NOT NULL AND name IS NOT NULL AND configpath IS NOT NULL",
        )?
        .query_map([], |row| {
            Ok(Row {
                slug: row.get(0)?,
                name: row.get(1)?,
                runner: row.get(2)?,
                folder: row.get(3)?,
                config: row.get(4)?,
            })
        })?
        .collect()
}

fn read(data: &Path, config: &Path, sandbox: &Sandbox) -> Vec<Found> {
    let database = data.join("pga.db");
    if !database.is_file() {
        return Vec::new();
    }
    rows(&database)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            let folder = row.folder.filter(|f| !f.is_empty()).map(PathBuf::from);
            // Lutris moved these from its settings to its data; both are read.
            let file = Path::new("games").join(format!("{}.yml", row.config));
            let text = [config, data]
                .iter()
                .find_map(|at| std::fs::read_to_string(at.join(&file)).ok());
            let executable = text
                .and_then(|text| executable(&text))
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
                kind: Some(match row.runner.as_str() {
                    "linux" => Kind::Native,
                    _ => Kind::Windows,
                }),
            })
        })
        .collect()
}

fn executable(config: &str) -> Option<PathBuf> {
    let read = YamlLoader::load_from_str(config).ok()?;
    Some(read.first()?["game"]["exe"].as_str()?.into())
}

#[cfg(test)]
mod tests {
    use super::super::steam::tests::put;
    use super::*;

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
        assert_eq!(found[1].kind, Some(Kind::Native));
        assert_eq!(found[1].root, game.join("bin"));
    }
}
