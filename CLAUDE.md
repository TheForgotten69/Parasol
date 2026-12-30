# Parasol

Rust core (`crates/core`, no UI) and a gpui-fast app (`crates/app`). Logic and its tests live in the core; the app shows it and forwards.

- Linux only: no `cfg` for another system, and no dependency for one. `Kind::Windows` is a Windows game run through Proton or Wine.
- `parasol::Parasol` is all the app calls. It reads the disk and the network, so the app runs it on the background executor (`Main::work`).
- Every path comes from `Dirs`, so a test runs on a scratch home. Never run an install against the real home while developing: `~/.local/lib/reshade` may hold a build of the user's own.
- A path from a manifest or an archive goes through `files::resolve`, which matches case as Wine does and refuses one that leaves the game.
- Files are put in a game only through `install::folder::Folder`, which backs up, records and undoes.
- Shader packs are kept once (`install::shaders::Store`) and linked into a game. A pack needs its own search paths in `ReShade.ini`: ReShade does not look into linked folders (docs/rhi-on-linux.md).
- Windows and native add-ons never mix: `install::addons::platform` reads the file itself, whatever a list says.
- `assets/lists/packs.json` is written by `tools/rhi_packs.py`, not by hand.
- `install::launch` refuses a launch line it cannot read for certain; it never guesses. Every launcher's settings are read as one Steam line (`VARS %command% args`) and written back in its own form, after a backup, and only while it is closed.
- Lutris overwrites `WINEDLLOVERRIDES`: its DLL overrides go in the game's yml, under `wine: overrides:`.
- Every text shown goes through `lang::l` or `lf`, on the window's own thread. Use RHI's own English where it has the words, so its translations fit; `just strings` writes `assets/languages` from RHI and lists what only Parasol says. A name that is looked up or kept (`Section::name`, `Card::name`) stays English.
- What is put back when a game closes (mods left aside, the screen) is written to `pending.json` before anything is changed (`play.rs`).
- gpui-fast is pinned exactly: its API changes between releases.
- The window has two of RHI's layouts, chosen in the bar above (`Look::layout`): Spotlight, the usual one, and Tabs (`tabs.rs`). Both show the same sections: in Spotlight they open in the panel (`Main::open`), in Tabs on the page (`Main::tab`), and `open_section` tells which.
- Sizes and colours come from RHI's `TabsTheme.cs` and `DetailLayoutHost*.cs` (`theme.rs`, `page.rs`, `panel.rs`, `tabs.rs`), dark only; its other themes are made in `theme.rs`. An icon is a file in `crates/app/assets/icons`, named in `assets.rs`.
- What is shown beside a game's mods (`cards.rs`, `about`, `achievements`, `sessions`, `beat`) is only ever read: Steam's files here, its public addresses, and RHI's list. A card says so when it has nothing.
- Text is in the desktop's own font (`theme.rs`), never one built in. The colours are the desktop's too unless a theme is chosen (`base::desktop`), RHI's where it tells none or is light.
- The window itself holds the focus when nothing in it does (`Main::ground`): with none, gpui sends keys nowhere.
- Nothing the window observes by itself (its size, the desktop's colours) starts in `Main::new`, only in `start_refresh`: `just shot` runs on the real home and must write nothing there.
- Checks: `just ready`. `just test-downloads` installs every component for real in a scratch home; run it after changing a download or an archive reader. `just shot out.png Kenshi 1280x840 Shaders "" "" Tabs` draws the window to a file, with a section or a menu (`Launch`) open, then a theme, a language and a layout; RHI's own picture of itself is 3440x1369.
