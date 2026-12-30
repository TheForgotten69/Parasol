# Parasol

Rust core (`crates/core`, no UI) and a gpui-fast app (`crates/app`). Logic and its tests live in the core; the app shows it and forwards.

- `parasol::Parasol` is all the app calls. It reads the disk and the network, so the app runs it on the background executor (`Main::work`).
- Every path comes from `Dirs`, so a test runs on a scratch home. Never run an install against the real home while developing: `~/.local/lib/reshade` may hold a build of the user's own.
- A path from a manifest or an archive goes through `files::resolve`, which matches case as Wine does and refuses one that leaves the game.
- Files are put in a game only through `install::folder::Folder`, which backs up, records and undoes.
- `install::launch` refuses a launch line it cannot read for certain; it never guesses.
- gpui-fast is pinned exactly: its API changes between releases.
- Checks: `just ready`. `just test-downloads` installs every component for real in a scratch home; run it after changing a download or an archive reader. `just shot` draws the window to a file.
