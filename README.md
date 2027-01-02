# Parasol

Parasol is a free Linux desktop app that installs [ReShade](https://reshade.me), shaders and add-ons for your games. You can use it with Windows games on Proton, native Linux games and emulators.

For Windows games, Parasol can also install [RenoDX](https://github.com/clshortfuse/renodx) or [Luma](https://github.com/Filoppi/Luma-Framework) for HDR and [OptiScaler](https://github.com/optiscaler/OptiScaler) for upscaling or frame generation.

If you’ve used [RHI](https://github.com/RankFTW/RHI) on Windows, Parasol does the same job on Linux. They share the same game and shader lists.

[Install](#install) · [Build from source](#build-from-source) · [First steps](https://theforgotten69.github.io/Parasol/first-steps.html) · [Guide](https://theforgotten69.github.io/Parasol/) · [Contribute](#contribute)

<p align="center">
  <a href="https://github.com/sponsors/TheForgotten69"><img src="https://img.shields.io/badge/GitHub_Sponsors-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub"></a>
  <a href="https://ko-fi.com/theforgotten69"><img src="https://img.shields.io/badge/Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Support on Ko-fi"></a>
  <a href="https://www.patreon.com/theforgotten69"><img src="https://img.shields.io/badge/Patreon-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Support on Patreon"></a>
</p>

<p align="center">
  <img src="site/src/img/spotlight.webp" width="100%" alt="Parasol in Spotlight layout with game covers on the left and the selected game’s page on the right">
</p>

> [!WARNING]
> Changing game files can get you banned from online games, even if you see no warning. Parasol warns you when it finds Easy Anti-Cheat or BattlEye, or when Steam lists Valve Anti-Cheat for the game.

## Install

Parasol needs 64-bit x86 Linux with glibc 2.39 or later and a Vulkan driver.

Get the AppImage from [Releases](https://github.com/TheForgotten69/Parasol/releases). If there’s no release yet, [build from source](#build-from-source).

Open a terminal in the folder where you saved the AppImage. Make sure there’s only one Parasol AppImage in that folder before you run these commands.

```sh
chmod +x Parasol-*.AppImage
./Parasol-*.AppImage
```

To get a newer AppImage, select **Update** in Parasol. The [install and update guide](https://theforgotten69.github.io/Parasol/install-and-update.html) has more details.

## Where Parasol finds your games

| Source | Supported |
| --- | --- |
| Steam | Regular, Flatpak and Snap installations |
| Heroic | Epic, GOG and Amazon |
| Other launchers | Lutris, Bottles (65.0 or later), Faugus and [RecompLauncher](https://github.com/elripalda/RecompLauncher) |
| Other GOG installs | GOG installers and Minigalaxy |
| Individual games | RPCS3, PCSX2, Dolphin and Eden |
| Emulator only | Ryujinx, Cemu, Azahar, shadPS4, Vita3K, DuckStation, PPSSPP, Flycast, xemu and RetroArch |

If a game is missing or Parasol got it wrong, you can [add it or correct the details](https://theforgotten69.github.io/Parasol/your-games.html).

## What you can do

For [Windows games](https://theforgotten69.github.io/Parasol/mods-for-windows-games.html), you can install ReShade with RenoDX or, where available, install Luma with its own ReShade in one click. You can also limit the frame rate or update the game’s DLSS files.

For [native Linux games and emulators](https://theforgotten69.github.io/Parasol/native-games-and-emulators.html) that use Vulkan, enable [Linux ReShade](https://github.com/TheForgotten69/reshade).

Already have a [preset](https://theforgotten69.github.io/Parasol/shaders-add-ons-and-presets.html)? Load it to use the saved effect settings and add the shader packs it needs.

**Launching a game**

Each game can have its own [HDR, DLSS and Proton settings](https://theforgotten69.github.io/Parasol/hdr-dlss-and-proton.html). You can enable HDR, adjust DLSS or change Proton variables without losing your existing [launch options](https://theforgotten69.github.io/Parasol/launch-options.html). Close the launcher so Parasol can write the changes, or copy the line yourself.

If a Windows game gives you trouble, try [running it without mods](https://theforgotten69.github.io/Parasol/troubleshooting.html). Parasol puts them back when you quit.

**Looking after your library**

You can search by game name or installed mod and group games into collections. To keep mods up to date, update them together or turn on automatic updates.

Parasol can [back up your settings and history](https://theforgotten69.github.io/Parasol/settings-backups-and-files.html) when they change, up to once a day.

Parasol also backs up the files it replaces. When you remove a mod, you get the original files back. Parasol undoes failed installs and keeps settings you’ve edited. See [How Parasol works](https://theforgotten69.github.io/Parasol/how-parasol-works.html).

<table>
  <tr>
    <td width="50%"><img src="site/src/img/tabs.webp" alt="The Overview tab for a game in the Tabs layout, with its components"></td>
    <td width="50%"><img src="site/src/img/shaders.webp" alt="List of shader packs you can install"></td>
  </tr>
</table>

## Build from source

You’ll need Rust 1.100 or later. From the repository root, run this command.

```sh
cargo run --release -p parasol-app
```

To add Parasol and its icon to your applications menu, run `just desktop`. You can list the other tasks with `just`.

## Contribute

The [contributor guide](CONTRIBUTING.md) covers bug reports, translations, list updates and code changes.

## Credits

If you use these mods, please consider supporting the people who make them too.

**What came from RHI**

RankFTW’s [RHI](https://github.com/RankFTW/RHI) (GPL-3.0) is the source of Parasol’s game compatibility data. Parasol reads it from the RHI repository and bundles it in `crates/core/assets`. The shader packs, anti-cheat detection, store icons, window layout, themes and wording also come from RHI.

Thanks to ds1s1s1, Claude, Chace2005, Guillaume0398, Ilithy, RankFTW, GS, Lagarto, evstouq, HuaHua-Technophile, Juij and DC1024 for the RHI translations Parasol uses.

RHI collects the times to beat each game from [IGDB](https://www.igdb.com).

Parasol took its Linux logic from [TwoToneEddy's Linux port of RHI](https://github.com/TwoToneEddy/RHI) (GPL-3.0). That includes how Parasol records installations, finds Steam and handles launch options.

**Mods and tools**

Parasol downloads the mods, shaders and add-ons below directly from their projects. None come bundled with the app.

| Project | Authors |
| --- | --- |
| ReShade and its lists of effects and add-ons | crosire |
| RenoDX | clshortfuse and the RenoDX mod authors |
| Luma | Filoppi and the Luma contributors |
| OptiScaler | The OptiScaler contributors |
| RE Framework | praydog |
| Shaders and add-ons | The authors listed beside each one |

Ishidawg’s [LeShade](https://github.com/Ishidawg/LeShade) shows how to set up ReShade for DirectX 8 and Vulkan games under Wine.

If a game needs [d3d8to9](https://github.com/crosire/d3d8to9) by crosire or the [Vulkan runtime](https://vulkan.lunarg.com) by LunarG and Khronos, Parasol downloads it.

Parasol downloads the following only when you choose them.

- [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader) by ThirteenAG
- [DXVK with HDR](https://github.com/EndlesslyFlowering/dxvk) by Lilium (EndlesslyFlowering)
- DLSS Enabler by artur-graniszewski

## License

[GPL-3.0-or-later](LICENSE)
