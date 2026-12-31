# Parasol

Installs [ReShade](https://reshade.me), its shaders and add-ons, [RenoDX](https://github.com/clshortfuse/renodx), [Luma](https://github.com/Filoppi/Luma-Framework), [OptiScaler](https://github.com/optiscaler/OptiScaler) and more for games on Linux: Windows games run through Proton, native games, and emulators. It does on Linux what [RHI](https://github.com/RankFTW/RHI) does on Windows, from the same lists.

## What it does

- **Finds your games** in Steam (also its Flatpak and Snap), Heroic (Epic, GOG and Amazon), Lutris, Bottles, Faugus and [RecompLauncher](https://github.com/elripalda/RecompLauncher), GOG games installed by their own installer or Minigalaxy, and 14 emulators: RPCS3, PCSX2, Dolphin, Ryujinx, Eden, Cemu, Azahar, shadPS4, Vita3K, DuckStation, PPSSPP, Flycast, xemu and RetroArch. Anything else can be added by hand, and anything detected wrongly can be corrected.
- **Lists them as you play them**, or by name, time played or platform, with your favourites, the ones with mods and your own collections a click away. Filters combine.
- **Has two of RHI's layouts**, chosen in the bar above: Spotlight, with covers, a banner and cards, and Tabs, with your games in a list on their own artwork and a tab for each section.
- **Shows a game as RHI does:** its achievements, screenshots and news, when you played it, how long it takes to beat, and what its store says. Each card can be moved, or taken off the page. Your own notes and what Parasol changed in the game have cards too.
- **Fits your desktop:** its font, its file dialogs, and on Plasma and GNOME its dark colours and accent, which change with it. RHI's nine colour themes are there too. The window opens as you left it.
- **Works from the keyboard:** arrows go through the games, Ctrl+Tab and Ctrl+Shift+Tab through the sections, Alt+Left and Alt+Right back and forward, Ctrl+F searches, F5 checks for updates, Ctrl+, opens the settings and Ctrl+Q quits.
- **Speaks eleven languages**, by RHI's translators. What only Parasol says was translated by Claude; corrections are welcome.
- **Tunes a game in one click:** ReShade, and the RenoDX or Luma mod where there is one. What else a click does, such as OptiScaler or the newest DLSS files, is yours to choose. **HDR on launch** has Proton give a game HDR (`PROTON_ENABLE_HDR`, with Proton's Wayland driver).
- **Updates everything at once** when newer versions are out, or by itself if you let it.
- **Sets every game at once:** ReShade's keys, screenshot folder and peak brightness, OptiScaler's key, and the newest DLSS files.
- **Launches a game without its mods** to see whether one of them is at fault; they come back when it closes. On Plasma, the screen's HDR and resolution can change while a game runs. A game that runs can be suspended.
- **Backs your setup up** once a day in a folder you choose, and restores it.
- **Tells native games from Windows ones**, and offers each what works in it.
- **Windows games:** ReShade with add-on support for DirectX 8 to 12, OpenGL and Vulkan, the RenoDX or Luma mod made for the game (with dgVoodoo where Luma needs it), OptiScaler, RE Framework for Capcom's games, a frame limiter (ReLimiter or Display Commander), and the depth of field fix some Unreal games need. ReShade and OptiScaler work together in one game. The DLSS and Streamline files a game ships can be swapped for newer ones and put back.
- **Native games and emulators:** installs the [native Linux ReShade](https://github.com/TheForgotten69/reshade), a Vulkan layer, and switches it on per game. Each game has its own shaders, add-ons and preset.
- **Either ReShade for a Windows game:** the native one works through Proton too, in 64-bit games that draw with Vulkan, DXVK or VKD3D-Proton. One switch chooses between off, Windows and native, and your shader packs and presets come along. The native one does not load Windows add-ons, so RenoDX and Luma need the Windows one; Parasol tells you what it will remove first.
- **Games in emulators:** those of RPCS3, PCSX2, Dolphin and Eden are listed under their emulator and started from there. Each starts from the emulator's ReShade settings and can have its own. Games you open inside the emulator itself all use the emulator's. Their covers come from RetroArch's thumbnails, GameTDB, ps2-covers and Nlib, and the emulators' icons from Flathub.
- **Shaders:** about 80 packs, for both ReShades. A pack is downloaded once and linked into the games that use it, so an update reaches all of them.
- **Add-ons:** Windows and Linux ones are listed apart, and a file you add yourself, or drop on the window, is read to tell which it is.
- **Presets:** adds a preset to a game, and the packs it needs.
- **Launch options:** adds what is needed to the ones you have in your launcher, and shows the line to copy. A Windows game of no launcher is started with `umu-run`, or with Wine.

- **Versions:** ReShade's newest, its nightly or an older one; OptiScaler's newest, its nightly or an archive of yours; and any release of the native ReShade.
- **OptiScaler presets:** RHI's two for DLSS frame generation, with the Streamline and DLSS Enabler files they need. They need OptiScaler Nightly.
- **DLSS settings:** the DLSS and ray reconstruction models, the render scale and the number of generated frames, for each game. They are set in its launch options, as [DXVK-NVAPI](https://github.com/jp7677/dxvk-nvapi/wiki/Passing-driver-settings) reads them.
- **Proton:** shows which one a Windows game runs with, in any launcher, and every variable that version can be told: what it does, what it takes, what is set now and where. They are read from the build's scripts and its makers' own page for that release, so they follow your updates. Change them there, or open [ProtonPlus](https://github.com/Vysp3r/ProtonPlus) to get another Proton and [Protontricks](https://github.com/Matoking/protontricks) on a Steam game.
- **Your own DLLs and `.asi` mods**, with [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader) for the latter.
- **DXVK HDR:** [Lilium's DXVK](https://github.com/EndlesslyFlowering/dxvk) behind ReShade, for DirectX 8 to 11 games.
- **Artwork from [SteamGridDB](https://www.steamgriddb.com)**, once you add your own key: for games that have none, or chosen from a game's menu.
- **Search** finds games by name, or by what is installed in them.

Files that were in a game's folder are backed up and put back when you remove a component, and an install that fails is undone. Settings you edited are kept.

> **Anti-cheat:** changing a game's files can get you banned from online games. Parasol warns when a game ships Easy Anti-Cheat or BattlEye, or is on Steam's list for Valve Anti-Cheat.

## Install

Download the AppImage from the [releases](https://github.com/TheForgotten69/Parasol/releases), make it executable and run it:

```sh
chmod +x Parasol-*.AppImage
./Parasol-*.AppImage
```

It needs a 64-bit x86 system with glibc 2.39 or later and a Vulkan driver. It updates itself when you choose Update.

A launcher must be closed while Parasol writes launch options, or it would write its own over them. Parasol offers to close Steam and open it again; close any other yourself. Bottles needs to be 65.0 or later. If you would rather leave it open, copy them into the game's settings there.

## Build

With Rust 1.100 or later:

```sh
cargo run --release -p parasol-app
```

`just desktop` adds that build to your applications menu, with its icon. `just` lists the other tasks. The core has no interface (`crates/core`); the window is [gpui-fast](https://crates.io/crates/gpui-fast) (`crates/app`).

## Credits

- [RHI](https://github.com/RankFTW/RHI) by RankFTW (GPL-3.0): the game compatibility data, read from its repository and bundled in `crates/core/assets`, its shader packs, the anti-cheat detection, the stores' icons, the window's layout and themes, and its words, with the translations by ds1s1s1, Claude, Chace2005, Guillaume0398, Ilithy, RankFTW, GS, Lagarto, evstouq, HuaHua-Technophile, Juij and DC1024.
- [TwoToneEddy's Linux port of RHI](https://github.com/TwoToneEddy/RHI) (GPL-3.0): the Linux logic this is ported from, among it the installation records, Steam detection and launch options.
- ReShade and its lists of effects and add-ons by crosire, RenoDX by clshortfuse and its mod authors, Luma by Filoppi and its contributors, OptiScaler by its contributors, RE Framework by praydog, and the shaders and add-ons by the authors named beside each. Parasol downloads them from their own projects and ships none of them.

- [LeShade](https://github.com/Ishidawg/LeShade) by Ishidawg: how ReShade is set up for DirectX 8 and Vulkan games under Wine.
- [d3d8to9](https://github.com/crosire/d3d8to9) by crosire and the [Vulkan runtime](https://vulkan.lunarg.com) by LunarG and Khronos, downloaded when a game needs them.
- Ultimate ASI Loader by ThirteenAG, DXVK with HDR by Lilium (EndlesslyFlowering), and DLSS Enabler by artur-graniszewski, downloaded when you choose them.
- Times to beat are from [IGDB](https://www.igdb.com), as RHI gathers them.

## License

[GPL-3.0-or-later](LICENSE)
