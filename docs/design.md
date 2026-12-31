# Design notes

What the code does not tell by itself: decisions, traps, and what other programs do. The rules for every change are in [AGENTS.md](../AGENTS.md).

## Games and launchers

- A scan walks every file of every game, which takes seconds when the system has not read them lately. So the window shows the last one first (`Parasol::kept_games`, `Main::show_kept`), and only a window that refreshes keeps a new one.
- RecompLauncher, Faugus and Bottles are one kind of launcher (`Launcher::Other`, `games/others.rs`): a file that holds a game's options, and a command that starts it. The next such launcher goes there.
- RecompLauncher reads double quotes only, so its line is rewritten both ways (`recomp::text_of`).
- Lutris is a Python script, so it is looked for by its script (`process::script`), not by the name of the program. A game installed twice has one slug: the second is `lutris:<slug>#<number>`.
- Lutris overwrites `WINEDLLOVERRIDES`: its DLL overrides go in the game's yml, under `wine: overrides:`.
- Steam is closed only through `steam::while_closed`, asked for by `Error::SteamOpen`, and never while a game runs in it.
- The games of RPCS3, PCSX2, Dolphin and Eden are read from what each keeps itself (`games/roms.rs`) and shown under it (`side::tree`); `Game::rom` tells one from its emulator. Each has the profile the native ReShade would name itself (`native::emulated`). Until that is there it shows its emulator's, and what first changes or starts it makes a copy.
- Pictures of emulators and their games come from the network (`sources/covers.rs`), after a scan and only once `start_refresh` ran. One that is not there is not asked for again for a month.

## ReShade and mods

- A game has one ReShade or none (`Status::reshade`), and only `Parasol::switch_reshade` changes which. It checks all that can stop it before it takes anything out, removes what needs the Windows one (`windows::on_reshade`), and carries packs and presets over (`presets::carry`, which never loses a preset). The app has one control for it (`reshade.rs`).
- Which add-ons, shaders and profile a game takes follows `Parasol::uses_native`, not `Game::kind`. A game whose launch options already switch the native one on counts as using it.
- The native ReShade is one install for all launchers of the system, and one for each Flatpak and for Steam's Snap (`Sandbox`). One that Parasol did not install (`Status::Theirs`) is put back when Parasol's is removed. Its own add-ons are to be of the version installed.
- Windows and native add-ons never mix: `install::addons::platform` reads the file itself, whatever a list says.
- Shader packs are kept once (`install::shaders::Store`) and linked into a game. Each needs its own search path in `ReShade.ini`: ReShade does not look into linked folders.
- A game's own file that is newer than its copy (the game was updated) is backed up anew, and never put back to the old one.
- Luma brings its own ReShade and is refused beside another, so Tune gives a game that gets Luma no other (`tunes_reshade`).
- Lilium's DXVK lies behind ReShade, which hands on to it (`wrappers::chain`), so it goes with nothing else that needs ReShade's DLL name.
- OptiScaler's nightly (10) has its files in `OptiScaler/`, the release has them beside the game. RHI's presets (`optiscaler_presets.json`) write keys only the nightly has; one that installs something Parasol does not is left out (`optiscaler::presets`).
- DLSS settings are variables in the launch options (`install/nvapi.rs`), not files: DXVK-NVAPI reads them. DLSS files that a mod brought are not the game's, and are not offered for a swap.
- What is put back when a game closes (mods left aside, the screen) is written to `pending.json` before anything is changed, and taken out of it only once all is back (`play.rs`). While mods are aside, the game's own files they stand in for are put in their place.

## Launch options and Proton

- Every launcher's settings are read as one Steam line (`VARS %command% args`) and written back in its own form, after a backup, and only while it is closed.
- Which Proton or Wine a game runs with is read from its launcher (`proton_of`, each launcher's `runner`). A native game or an emulator has no Proton section.
- What a build can be told is read from its scripts (`games/proton.rs`) and from its makers' README at the installed release (`games/proton_docs.rs`); `assets/lists/proton.json` is Parasol's own words for what those leave out, and for when there is no network. A variable neither names is shown as that, not as a mistake.
- Proton takes a variable from the launch options first, then `~/.config/proton/config.ini` (Proton-Wineland: the game's section, then `[global]`), then the build's `user_settings.py`. Parasol reads all of them and writes the launch options alone (`Choice::variables`).
- `PROTON_ENABLE_HDR` is for older builds only; newer ones have HDR once `PROTON_ENABLE_WAYLAND` is set, and Valve's has neither. HDR on launch wins over a Wayland variable set to `0`.

## Lists, versions and languages

- Every list is read live from GitHub's raw files, and has a copy in `assets` for when there is no network (`just lists` renews them). RHI's shader packs are read from its C# source (`sources/pack_source.rs`).
- `checksums.json` holds only what GitHub has no checksum for, and what would cost too many questions; it also tells which ReShade is the newest. Shader packs from a branch have no checksum anywhere.
- GitHub answers 60 questions an hour without a token. A check that did not get every answer says so (`web::ask`, `Main::unread`); everything else uses what was last heard (`web::answer`). A token GitHub refuses is left out of the next questions.
- A repository of many things (`RankFTW/rhi-repo`) is read to its last page (`web::all_releases_of`), and the highest version under a tag is taken: GitHub goes by date.
- A mod with no version is called `snapshot <checksum>`, so a newer one is told by the checksum of its release.
- A version chosen over the newest is in `Choice::builds` (`Parasol::build_of`), and the native ReShade's in `Options::native_reshade`. What the user picks beyond the usual is in `extras.rs`, in the core and in the app.
- What a pack or an add-on is for (`sources/tags.rs`) is told by the words of its name and description: a new tag is a line of words there, and nothing is tagged by hand.
- `just strings` writes `assets/languages` from RHI, keeps the translations RHI does not have, and tells how many texts each language lacks. A text said in other words than RHI, with the same meaning, goes in `tools/reworded.json`, so its translations stay.

## The window

- It has two of RHI's layouts (`Look::layout`): Spotlight, the usual one, and Tabs (`tabs.rs`). Both show the same sections: in Spotlight they open in the panel (`Main::open`), in Tabs on the page (`Main::tab`), and `open_section` tells which.
- Sizes and colours come from RHI's `TabsTheme.cs` and `DetailLayoutHost*.cs`, dark only; its other themes are made in `theme.rs`. RHI's own picture of itself is 3440x1369. The artwork in Tabs is Parasol's own; a line's is cut small first (`art.rs`), as a whole one takes 5 MB.
- Text is in the desktop's own font, never one built in. The colours are the desktop's too unless a theme is chosen (`base::desktop`), RHI's where it tells none or is light.
- An icon is a file in `crates/app/assets/icons`, named in `assets.rs`.
- What is shown beside a game's mods (`cards.rs`) is only ever read. A card says so when it has nothing.
- The window itself holds the focus when nothing in it does (`Main::ground`): with none, gpui sends keys nowhere.
- A text box follows what is so (`Field::follow`) only until the user types in it; `Field::settle` gives it back once that is being kept.
- A notice's buttons are for the game it was about: `choose_game` drops one that asks something of another.
- Nothing the window observes by itself (its size, the desktop's colours) starts in `Main::new`, only in `start_refresh`: `just shot` runs on the real home and must write nothing there.
