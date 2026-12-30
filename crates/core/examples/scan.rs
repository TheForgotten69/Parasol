//! What Parasol finds on this computer, changing nothing: `cargo run --example scan`.

use parasol_core::base::dirs::Dirs;
use parasol_core::parasol::Parasol;

fn main() {
    let dirs = Dirs::from_environment().expect("a home folder");
    let parasol = Parasol::new(dirs).expect("readable settings");
    let started = std::time::Instant::now();
    let games = parasol.games();
    println!("{} games in {:?}", games.len(), started.elapsed());
    for game in games {
        println!("\n{} [{} · {}]", game.name, game.source(), game.kind_name());
        println!(
            "  {:?} {:?} vulkan: {:?} {:?}",
            game.api, game.arch, game.vulkan, game.anticheat
        );
        println!("  {:?}", game.executable);
        match parasol.status(&game) {
            Ok(status) => println!(
                "  native: {:?} on: {} loaded: {} {:?}",
                status.native, status.native_on, status.has_loaded, status.launch
            ),
            Err(e) => println!("  {e}"),
        }
    }
}
