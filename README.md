# Parasol

Installs [ReShade](https://reshade.me), its shaders and add-ons, [RenoDX](https://github.com/clshortfuse/renodx), [Luma](https://github.com/Filoppi/Luma-Framework), [OptiScaler](https://github.com/optiscaler/OptiScaler) and more for games on Linux: Windows games run through Proton, native games, and emulators. It does on Linux what [RHI](https://github.com/RankFTW/RHI) does on Windows, from the same lists.

## What it does

- **Finds your games** in Steam (also its Flatpak and Snap), Heroic and Lutris, and finds RPCS3, PCSX2, Dolphin and Ryujinx. Anything else can be added by hand, and anything detected wrongly can be corrected.
- **Tells native games from Windows ones**, and offers each what works in it.
- **Windows games:** ReShade with add-on support, the RenoDX or Luma mod made for the game (with dgVoodoo where Luma needs it), OptiScaler, and RE Framework for Capcom's games. ReShade and OptiScaler work together in one game. The DLSS and Streamline files a game ships can be swapped for newer ones and put back.
- **Native games and emulators:** installs the [native Linux ReShade](https://github.com/TheForgotten69/reshade), a Vulkan layer, and switches it on per game. Each game has its own shaders, add-ons and preset.
- **Shaders:** about 80 packs, for both ReShades. A pack is downloaded once and linked into the games that use it, so an update reaches all of them.
- **Add-ons:** Windows and Linux ones are listed apart, and a file you add yourself is read to tell which it is.
- **Presets:** adds a preset to a game, and the packs it needs.
- **Launch options:** adds what is needed to the ones you have in Steam. For other launchers it shows the variables to copy.

Files that were in a game's folder are backed up and put back when you remove a component, and an install that fails is undone. Settings you edited are kept.

> **Anti-cheat:** changing a game's files can get you banned from online games. Parasol warns when a game ships Easy Anti-Cheat or BattlEye.

## Install

Download the AppImage from the [releases](https://github.com/TheForgotten69/Parasol/releases), make it executable and run it:

```sh
chmod +x Parasol-*.AppImage
./Parasol-*.AppImage
```

It needs a 64-bit x86 system with glibc 2.39 or later and a Vulkan driver. It updates itself when you choose Update.

Steam must be closed while Parasol writes launch options. If you would rather leave it open, copy them into the game's Properties in Steam.

## Build

With Rust 1.98 or later:

```sh
cargo run --release -p parasol-app
```

`just` lists the other tasks. The core has no interface (`crates/core`); the window is [gpui-fast](https://crates.io/crates/gpui-fast) (`crates/app`). Both are meant to build on Windows and macOS too, but only Linux is packaged.

## Credits

- [RHI](https://github.com/RankFTW/RHI) by RankFTW (GPL-3.0): the game compatibility data, read from its repository and bundled in `crates/core/assets`, its shader packs, and the anti-cheat detection.
- [TwoToneEddy's Linux port of RHI](https://github.com/TwoToneEddy/RHI) (GPL-3.0): the Linux logic this is ported from, among it the installation records, Steam detection and launch options.
- ReShade and its lists of effects and add-ons by crosire, RenoDX by clshortfuse and its mod authors, Luma by Filoppi and its contributors, OptiScaler by its contributors, RE Framework by praydog, and the shaders and add-ons by the authors named beside each. Parasol downloads them from their own projects and ships none of them.

## License

[GPL-3.0-or-later](LICENSE)
