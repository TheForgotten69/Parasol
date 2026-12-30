#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use parasol_core::base::dirs::Dirs;
use parasol_core::parasol::Parasol;
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().any(|a| a == "--version") {
        println!("Parasol {}", parasol_core::update::VERSION);
        return ExitCode::SUCCESS;
    }
    let Some(dirs) = Dirs::from_environment() else {
        eprintln!("Parasol needs a home folder (HOME is not set)");
        return ExitCode::FAILURE;
    };
    match Parasol::new(dirs) {
        Ok(parasol) => parasol_app::run(parasol),
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
