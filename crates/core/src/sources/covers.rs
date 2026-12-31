//! Pictures of what no launcher keeps any of: emulators, and the games they run. Asked for by the
//! game's own number, or by the name its file has in the collections.

use crate::base::web::{self, encoded};
use crate::games::art::Art;
use crate::games::roms::Rom;
use crate::games::{Game, emulators};
use std::path::Path;

/// Addresses, the best first.
#[derive(Debug, Default, PartialEq, Eq)]
struct Wanted {
    cover: Vec<String>,
    hero: Vec<String>,
    icon: Vec<String>,
}

/// RetroArch's pictures (`Named_Boxarts`, `Named_Snaps`), named as the discs are in Redump.
fn retro(system: &str, of: &str, file: &Path) -> Vec<String> {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let stem = stem.replace(
        ['&', '*', '/', ':', '`', '<', '>', '?', '\\', '|', '"'],
        "_",
    );
    let names = match stem.contains('(') {
        true => vec![stem],
        false => ["USA", "Europe"].map(|at| format!("{stem} ({at})")).into(),
    };
    let address = |name: String| {
        let (system, name) = (encoded(system), encoded(&name));
        format!("https://thumbnails.libretro.com/{system}/{of}/{name}.png")
    };
    names.into_iter().map(address).collect()
}

/// How GameTDB calls where a disc was sold, by the letter of its number that tells it.
fn sold_in(letter: Option<char>) -> &'static str {
    match letter {
        Some('E' | 'U') => "US",
        Some('J') => "JA",
        Some('K') => "KO",
        Some('D') => "DE",
        Some('F') => "FR",
        Some('S') => "ES",
        Some('I') => "IT",
        _ => "EN",
    }
}

fn of_rom(rom: &Rom) -> Wanted {
    const GAMETDB: &str = "https://art.gametdb.com";
    let number = rom.number.as_deref();
    let mut wanted = Wanted::default();
    let system = match rom.console {
        "GameCube" => Some("Nintendo - GameCube"),
        "Wii" => Some("Nintendo - Wii"),
        "PlayStation 2" => Some("Sony - PlayStation 2"),
        _ => None,
    };
    if let (Some(number), "PlayStation 2") = (number, rom.console) {
        wanted.cover.push(format!(
            "https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers/default/{number}.jpg"
        ));
    }
    if let Some(system) = system {
        wanted
            .cover
            .extend(retro(system, "Named_Boxarts", &rom.file));
        wanted.hero.extend(retro(system, "Named_Snaps", &rom.file));
    }
    let Some(number) = number.map(encoded) else {
        return wanted;
    };
    match rom.console {
        "GameCube" | "Wii" => {
            // The number is followed by which of its discs it is.
            let id = number.split('-').next().unwrap_or(&number);
            let at = sold_in(id.chars().nth(3));
            wanted
                .cover
                .push(format!("{GAMETDB}/wii/cover/{at}/{id}.png"));
        }
        "PlayStation 3" => {
            // `BLES` was sold in Europe, `BLUS` in the USA.
            let at = match number.chars().nth(2) {
                Some('E') => "EN",
                letter => sold_in(letter),
            };
            let sizes = ["coverHQ", "cover"];
            let sizes = sizes.map(|size| format!("{GAMETDB}/ps3/{size}/{at}/{number}.jpg"));
            wanted.cover.extend(sizes);
        }
        "Switch" => {
            let of = |what: &str| vec![format!("https://api.nlib.cc/nx/{number}/{what}")];
            (wanted.cover, wanted.hero) = (of("icon/512/512"), of("banner/1920/1080"));
        }
        _ => {}
    }
    wanted
}

fn wanted(game: &Game) -> Wanted {
    if let Some(rom) = &game.rom {
        return of_rom(rom);
    }
    let icon =
        |id: &&str| format!("https://dl.flathub.org/repo/appstream/x86_64/icons/128x128/{id}.png");
    Wanted {
        icon: emulators::flatpaks_of(game).iter().map(icon).collect(),
        ..Wanted::default()
    }
}

/// `pick` gives the picture to use of each list, if any.
fn art(game: &Game, pick: impl Fn(&[String]) -> Option<std::path::PathBuf>) -> Art {
    let wanted = wanted(game);
    let own = game.rom.as_ref().and_then(|rom| rom.picture.clone());
    Art {
        cover: pick(&wanted.cover),
        hero: own.or_else(|| pick(&wanted.hero)),
        icon: pick(&wanted.icon),
    }
}

/// Those that are here already.
pub fn kept(cache: &Path, game: &Game) -> Art {
    art(game, |urls| web::picture_kept(cache, urls))
}

/// All that can be had, from the network where they are not here yet.
pub fn fetch(cache: &Path, game: &Game) -> Art {
    art(game, |urls| web::first_picture(cache, urls))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(console: &'static str, number: Option<&str>, file: &str) -> Rom {
        Rom {
            emulator: "x".into(),
            by: "X",
            console,
            number: number.map(String::from),
            file: file.into(),
            picture: None,
        }
    }

    #[test]
    fn a_game_is_asked_for_by_its_number_and_its_files_name() {
        let cube = of_rom(&rom(
            "GameCube",
            Some("GGSEA4-1"),
            "/a/Q & A (USA) (Disc 2).rvz",
        ));
        assert_eq!(
            cube.cover,
            [
                "https://thumbnails.libretro.com/Nintendo%20-%20GameCube/Named_Boxarts/Q%20_%20A%20%28USA%29%20%28Disc%202%29.png",
                "https://art.gametdb.com/wii/cover/US/GGSEA4.png",
            ]
        );
        let hand = of_rom(&rom("PlayStation 2", Some("SLUS-21503"), "/a/God Hand.iso"));
        assert!(hand.cover[0].ends_with("/default/SLUS-21503.jpg"));
        assert!(hand.cover[1].ends_with("/God%20Hand%20%28USA%29.png"));
        let three = |number| of_rom(&rom("PlayStation 3", Some(number), "/a/b.iso")).cover;
        assert!(three("BLUS30359")[0].ends_with("/coverHQ/US/BLUS30359.jpg"));
        assert!(three("BCES00001")[1].ends_with("/cover/EN/BCES00001.jpg"));
        let kart = of_rom(&rom("Switch", Some("0100152000022000"), "/a/b.nsp"));
        assert_eq!(kart.cover.len() + kart.hero.len(), 2);
        assert_eq!(of_rom(&rom("Switch", None, "/a/b.nsp")), Wanted::default());
    }

    #[test]
    #[ignore = "downloads"]
    fn real_downloads_of_pictures_of_emulated_games() {
        let cache = tempfile::tempdir().unwrap();
        for one in [
            rom("GameCube", Some("GGSEA4-0"), "/a/b.rvz"),
            rom("Wii", Some("SOJP41-0"), "/a/b.rvz"),
            rom("PlayStation 2", Some("SLUS-21503"), "/a/God Hand.iso"),
            rom("PlayStation 3", Some("BLUS30359"), "/a/b.iso"),
            rom("Switch", Some("0100152000022000"), "/a/b.nsp"),
        ] {
            let wanted = of_rom(&one);
            let cover = web::first_picture(cache.path(), &wanted.cover);
            println!("{} {cover:?}", one.console);
            assert_eq!(cover, web::picture_kept(cache.path(), &wanted.cover));
            assert!(cover.is_some());
        }
    }
}
