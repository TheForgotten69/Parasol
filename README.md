# Parasol

Parasol is a Linux desktop app for changing how games look. It installs [ReShade](https://reshade.me), shaders for visual effects and add-ons for extra features. It also installs [RenoDX](https://github.com/clshortfuse/renodx), [Luma](https://github.com/Filoppi/Luma-Framework) and [OptiScaler](https://github.com/optiscaler/OptiScaler). Use it with Windows games on Proton, native Linux games and emulators.

Parasol does on Linux what [RHI](https://github.com/RankFTW/RHI) does on Windows. Both use the same game and shader lists.

[Install](#install) · [Build from source](#build-from-source) · [First steps](https://github.com/TheForgotten69/Parasol/wiki/First-Steps) · [Wiki](https://github.com/TheForgotten69/Parasol/wiki) · [Contribute](#contribute)

<p align="center">
  <a href="https://github.com/sponsors/TheForgotten69"><img src="https://img.shields.io/badge/GitHub_Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub"></a>
  <a href="https://ko-fi.com/theforgotten69"><img src="https://img.shields.io/badge/Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Support on Ko-fi"></a>
  <a href="https://www.patreon.com/theforgotten69"><img src="https://img.shields.io/badge/Patreon-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Support on Patreon"></a>
</p>

<p align="center">
  <img src="docs/images/spotlight.webp" width="100%" alt="Parasol in Spotlight layout with game covers on the left and the selected game’s page on the right">
</p>

> [!WARNING]
> Changing game files can get you banned from online games. Parasol warns you if it finds Easy Anti-Cheat or BattlEye, or if Steam lists the game as using Valve Anti-Cheat.

## Install

You need 64-bit x86 Linux, glibc 2.39 or later and a Vulkan driver.

Download the AppImage from [Releases](https://github.com/TheForgotten69/Parasol/releases). If there is no release yet, [build from source](#build-from-source).

Open a terminal in a folder with only one Parasol AppImage. Run these commands.

```sh
chmod +x Parasol-*.AppImage
./Parasol-*.AppImage
```

Select **Update** to update the AppImage. See [Install and update](https://github.com/TheForgotten69/Parasol/wiki/Install-and-Update).

## Where Parasol finds your games

| Source | Supported |
| --- | --- |
| Steam | Regular, Flatpak and Snap installations |
| Heroic | Epic, GOG and Amazon |
| Other launchers | Lutris, Bottles (65.0 or later), Faugus and [RecompLauncher](https://github.com/elripalda/RecompLauncher) |
| Other GOG installs | GOG installers and Minigalaxy |
| Emulators | RPCS3, PCSX2, Dolphin, Ryujinx, Eden, Cemu, Azahar, shadPS4, Vita3K, DuckStation, PPSSPP, Flycast, xemu and RetroArch |

You can also add games by hand or correct what Parasol found. See [Your games](https://github.com/TheForgotten69/Parasol/wiki/Your-Games).

## What you can do

**Choose mods for a game**

- [Windows games](https://github.com/TheForgotten69/Parasol/wiki/Mods-for-Windows-Games) — Install ReShade with RenoDX, or Luma with its own ReShade in one click, where available.
- Use OptiScaler for upscaling or frame generation, limit the frame rate or update DLSS files.
- [Native games and emulators](https://github.com/TheForgotten69/Parasol/wiki/Native-Games-and-Emulators) — Enable [Linux ReShade](https://github.com/TheForgotten69/reshade) for games that use Vulkan.
- [Shaders, add-ons and presets](https://github.com/TheForgotten69/Parasol/wiki/Shaders-Add-ons-and-Presets) — Load saved effect settings from a preset and add the packs it needs.

**Set up and launch games**

- [HDR, DLSS and Proton](https://github.com/TheForgotten69/Parasol/wiki/HDR-DLSS-and-Proton) — Enable HDR, choose DLSS settings or change Proton variables for each game.
- [Launch options](https://github.com/TheForgotten69/Parasol/wiki/Launch-Options) — Keep your existing options. Close the launcher so Parasol can write the changes, or copy the line yourself.
- [Troubleshooting](https://github.com/TheForgotten69/Parasol/wiki/Troubleshooting) — Start a Windows game without its mods. Parasol puts them back when you quit the game.

**Manage your setup**

- Search by game name or installed mods. Group games into collections.
- Update mods together or turn on automatic updates.
- [Settings, backups and files](https://github.com/TheForgotten69/Parasol/wiki/Settings-Backups-and-Files) — Back up settings and history when they change, up to once a day.

[How Parasol works](https://github.com/TheForgotten69/Parasol/wiki/How-Parasol-Works) — Parasol backs up files it replaces and puts them back when you remove a mod. It undoes failed installs and keeps settings you edited.

<table>
  <tr>
    <td width="50%"><img src="docs/images/tabs.webp" alt="The Overview tab for a game in the Tabs layout, with its components"></td>
    <td width="50%"><img src="docs/images/shaders.webp" alt="List of shader packs you can install"></td>
  </tr>
</table>

## Build from source

With Rust 1.100 or later, run this from the repository root.

```sh
cargo run --release -p parasol-app
```

Run `just desktop` to add Parasol and its icon to your applications menu. Run `just` to list other tasks.

## Contribute

See [how to contribute](CONTRIBUTING.md) to report bugs, translate Parasol, update lists or change code.

## Credits

Other people make the mods, and the authors listed here deserve your support too.

- [RHI](https://github.com/RankFTW/RHI) by RankFTW (GPL-3.0): the game compatibility data, read from its repository and bundled in `crates/core/assets`, its shader packs, the anti-cheat detection, the stores' icons, the window's layout and themes, and its words, with the translations by ds1s1s1, Claude, Chace2005, Guillaume0398, Ilithy, RankFTW, GS, Lagarto, evstouq, HuaHua-Technophile, Juij and DC1024.
- [TwoToneEddy's Linux port of RHI](https://github.com/TwoToneEddy/RHI) (GPL-3.0): the Linux logic this is ported from, among it the installation records, Steam detection and launch options.
- ReShade and its lists of effects and add-ons by crosire, RenoDX by clshortfuse and its mod authors, Luma by Filoppi and its contributors, OptiScaler by its contributors, RE Framework by praydog, and the shaders and add-ons by the authors named beside each. Parasol downloads them from their own projects and ships none of them.
- [LeShade](https://github.com/Ishidawg/LeShade) by Ishidawg: how ReShade is set up for DirectX 8 and Vulkan games under Wine.
- [d3d8to9](https://github.com/crosire/d3d8to9) by crosire and the [Vulkan runtime](https://vulkan.lunarg.com) by LunarG and Khronos, downloaded when a game needs them.
- [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader) by ThirteenAG, [DXVK with HDR](https://github.com/EndlesslyFlowering/dxvk) by Lilium (EndlesslyFlowering), and DLSS Enabler by artur-graniszewski, downloaded when you choose them.
- Times to beat are from [IGDB](https://www.igdb.com), as RHI gathers them.

## License

[GPL-3.0-or-later](LICENSE)
