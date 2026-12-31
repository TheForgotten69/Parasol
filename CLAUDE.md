# Parasol

Rust core (`crates/core`, no UI) and a gpui-fast app (`crates/app`). Logic and its tests live in the core; the app shows it and forwards.

- Linux only: no `cfg` for another system, and no dependency for one. `Kind::Windows` is a Windows game run through Proton or Wine.
- `parasol::Parasol` is all the app calls. It reads the disk and the network, so the app runs it on the background executor (`Main::work`).
- Every path comes from `Dirs`, so a test runs on a scratch home. Never run an install against the real home while developing: `~/.local/lib/reshade` may hold a build of the user's own.
- A path from a manifest or an archive goes through `files::resolve`, which matches case as Wine does and refuses one that leaves the game.
- Files are put in a game only through `install::folder::Folder`, which backs up, records and undoes.
- Shader packs are kept once (`install::shaders::Store`) and linked into a game. A pack needs its own search paths in `ReShade.ini`: ReShade does not look into linked folders (docs/rhi-on-linux.md).
- Windows and native add-ons never mix: `install::addons::platform` reads the file itself, whatever a list says.
- What a shader pack or an add-on is for (`sources/tags.rs`) is told by the words of its name and description, as no list says it: a new tag is a line of words there, and nothing is tagged by hand.
- `assets/lists/packs.json` is written by `tools/rhi_packs.py`, not by hand.
- `install::launch` refuses a launch line it cannot read for certain; it never guesses. Every launcher's settings are read as one Steam line (`VARS %command% args`) and written back in its own form, after a backup, and only while it is closed.
- Steam is closed and opened again only once the user says so (`steam::while_closed`, asked for by `Error::SteamOpen`), and never while a game runs in it.
- The games of RPCS3, PCSX2, Dolphin and Eden are read from what each keeps itself (`games/roms.rs`) and shown under it (`side::tree`); `Game::rom` tells one from its emulator. Each has the profile the native ReShade would name itself (`native::emulated`). Until that is there it shows its emulator's, and what first changes or starts it makes a copy.
- Pictures of emulators and their games come from the network (`sources/covers.rs`), after a scan and only once `start_refresh` ran; a scan itself shows those kept. One that is not there is not asked for again for a month.
- RecompLauncher, Faugus and Bottles are one kind of launcher (`Launcher::Other`, `games/others.rs`): a file that holds a game's options, and a command that starts it. The next such launcher goes there. RecompLauncher reads double quotes only, so its line is rewritten both ways (`recomp::text_of`).
- Lutris overwrites `WINEDLLOVERRIDES`: its DLL overrides go in the game's yml, under `wine: overrides:`.
- Every text shown goes through `lang::l` or `lf`, on the window's own thread. Use RHI's own English where it has the words, so its translations fit; `just strings` writes `assets/languages` from RHI, keeps the translations RHI does not have, and tells how many texts each language lacks. A text said in other words than RHI, with the same meaning, goes in `tools/reworded.json`, so its translations stay. Texts are in simple English, with no apostrophes. A name that is looked up or kept (`Section::name`, `Card::name`) stays English.
- A version chosen over the newest is in `Choice::builds` (`Parasol::build_of`), and the native ReShade's in `Options::native_reshade`, as one install serves every game of a launcher. What the user picks beyond the usual is in `extras.rs`, in the core and in the app.
- OptiScaler's nightly (10) has its files in `OptiScaler/`, the release has them beside the game. RHI's presets (`optiscaler_presets.json`) write keys only the nightly has; one that installs something Parasol does not is left out (`optiscaler::presets`).
- Lilium's DXVK lies behind ReShade, which hands on to it (`wrappers::chain`), so it goes with nothing else that needs ReShade's DLL name.
- DLSS settings are variables in the launch options (`install/nvapi.rs`), not files: DXVK-NVAPI reads them.
- A native ReShade that Parasol did not install (`native::Status::Theirs`) is replaced only once the user says so, and is put back when Parasol's is removed.
- Secrets (the GitHub token, SteamGridDB's key) are files of their own that only the user may read (`Parasol::keep_secret`), never in `settings.json`.
- What a Proton build can be told is never taken for granted: builds add, rename and drop variables. It is read from the build's scripts (`games/proton.rs`) and from its makers' README at the installed release (`games/proton_docs.rs`); `assets/lists/proton.json` is Parasol's own words for what those leave out, and for when there is no network. A variable neither names is shown as that, not as a mistake.
- Which Proton or Wine a game runs with is read from its launcher (`proton_of`, each launcher's `runner`). The Proton section is for Windows games only: a native game or an emulator has none.
- Proton takes a variable from the launch options first, then `~/.config/proton/config.ini` (Proton-Wineland: the game's section, then `[global]`), then the build's `user_settings.py`. Parasol reads all of them and writes the launch options alone (`Choice::variables`).
- `PROTON_ENABLE_HDR` is for older builds only; newer ones have HDR once `PROTON_ENABLE_WAYLAND` is set, and Valve's has neither.
- A scan walks every file of every game, which takes seconds when the system has not read them lately. So the window shows the last one first (`Parasol::kept_games`, `Main::show_kept`), and only a window that refreshes keeps a new one.
- What is put back when a game closes (mods left aside, the screen) is written to `pending.json` before anything is changed (`play.rs`).
- gpui-fast is pinned exactly: its API changes between releases.
- The window has two of RHI's layouts, chosen in the bar above (`Look::layout`): Spotlight, the usual one, and Tabs (`tabs.rs`). Tabs' artwork, behind the list's lines and a game's head, is Parasol's own; a line's is cut small first (`art.rs`), as a whole one takes 5 MB. Both show the same sections: in Spotlight they open in the panel (`Main::open`), in Tabs on the page (`Main::tab`), and `open_section` tells which.
- Sizes and colours come from RHI's `TabsTheme.cs` and `DetailLayoutHost*.cs` (`theme.rs`, `page.rs`, `panel.rs`, `tabs.rs`), dark only; its other themes are made in `theme.rs`. An icon is a file in `crates/app/assets/icons`, named in `assets.rs`.
- What is shown beside a game's mods (`cards.rs`, `about`, `achievements`, `sessions`, `beat`) is only ever read: Steam's files here, its public addresses, and RHI's list. A card says so when it has nothing.
- Text is in the desktop's own font (`theme.rs`), never one built in. The colours are the desktop's too unless a theme is chosen (`base::desktop`), RHI's where it tells none or is light.
- The window itself holds the focus when nothing in it does (`Main::ground`): with none, gpui sends keys nowhere.
- Nothing the window observes by itself (its size, the desktop's colours) starts in `Main::new`, only in `start_refresh`: `just shot` runs on the real home and must write nothing there.
- Checks: `just ready`. `just test-downloads` installs every component for real in a scratch home; run it after changing a download or an archive reader. `just shot out.png Kenshi 1280x840 Shaders "" "" Tabs` draws the window to a file, with a section or a menu (`Launch`) open, then a theme, a language and a layout; RHI's own picture of itself is 3440x1369.
