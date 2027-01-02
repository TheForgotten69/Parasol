# How Parasol works

Parasol reads the compatibility lists from RankFTW’s [RHI](https://github.com/RankFTW/RHI) without running the Windows app. [The Linux build measurements](https://github.com/TheForgotten69/Parasol/blob/main/docs/rhi-on-linux.md) explain why.

## Where the files come from

The lists come with Parasol so you can use them offline. Parasol gets current versions from GitHub and can fall back to the last good copy. It downloads the mods separately.

| What you choose | Source |
|---|---|
| Game matches, component links, DLSS versions and OptiScaler presets | [RHI manifests](https://github.com/RankFTW/RHI) and [rhi-repo](https://github.com/RankFTW/rhi-repo) releases |
| Windows [ReShade](https://reshade.me) | Add-on installer from ReShade or [nightly build artifacts](https://github.com/crosire/reshade/actions) via nightly.link |
| [Native ReShade](https://github.com/TheForgotten69/reshade/releases) | Linux release archives, including optional add-ons |
| [RenoDX](https://github.com/clshortfuse/renodx) | [Game database](https://github.com/RankFTW/rhi-repo/tree/main/database), author downloads and engine-specific builds |
| [Luma](https://github.com/Filoppi/Luma-Framework) | Framework releases and game matches, with [dgVoodoo](https://github.com/dege-diosg/dgVoodoo2) where required |
| [OptiScaler](https://github.com/optiscaler/OptiScaler) | Releases, [nightlies](https://github.com/optiscaler/OptiScaler-nightly) or your archive. The frame generation presets use Streamline and artur-graniszewski's DLSS Enabler from the RHI release collection |
| Other Windows components | [RE Framework nightly](https://github.com/praydog/REFramework-nightly), [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader), [Lilium's DXVK](https://github.com/EndlesslyFlowering/dxvk), [ReLimiter](https://github.com/RankFTW/ReLimiter) and [Display Commander](https://github.com/pmnoxx/display-commander) |
| Shader packs | [RHI's shader list](https://github.com/RankFTW/RHI/blob/main/RenoDXCommander/Services/ShaderPackService.cs) and [crosire's effect packages](https://github.com/crosire/reshade-shaders/blob/list/EffectPackages.ini) |
| Add-ons | [Windows installer list](https://github.com/crosire/reshade-shaders/blob/list/Addons.ini), RHI entries and [Parasol's Linux list](https://github.com/TheForgotten69/Parasol/blob/main/crates/core/assets/lists/native-addons.json) |

Some games need extra files. Depending on the game, Parasol downloads [d3d8to9](https://github.com/crosire/d3d8to9) by crosire, the [Vulkan runtime](https://vulkan.lunarg.com) from LunarG and Khronos, or compiler files from Mozilla’s Firefox archives.

The DirectX 8 and Vulkan setup under Wine draws on [LeShade](https://github.com/Ishidawg/LeShade) by Ishidawg.

## Game details and artwork

The game cards use your local Steam files and public information from Steam. They don’t change your Steam achievements or play history. RHI provides time estimates from [IGDB](https://www.igdb.com).

[Flathub](https://flathub.org) supplies emulator icons. For game covers, Parasol uses [RetroArch thumbnails](https://thumbnails.libretro.com/), [GameTDB](https://art.gametdb.com), [ps2-covers](https://github.com/xlenore/ps2-covers) and [Nlib](https://api.nlib.cc). To use [SteamGridDB](https://www.steamgriddb.com), you’ll need your own key.

For the [Proton page](hdr-dlss-and-proton.md), Parasol reads the scripts in your installed build and the developers’ README for that release. It also has its own descriptions to fall back on.

## What Parasol checks

Parasol checks downloaded programs, Windows libraries (DLLs) and add-ons against SHA-256 checksums from GitHub or its own [checksum list](https://github.com/TheForgotten69/Parasol/blob/main/crates/core/assets/lists/checksums.json). Shader archives downloaded from a branch have no published checksum. If you supply local files, use sources you trust.

If a mod has no version number, you may see `snapshot` followed by a checksum. A different checksum tells you the download has changed.

Parasol rejects paths in archives and manifests that lead outside the game folder. It won’t load Windows add-ons as Linux add-ons or edit [launch options](launch-options.md) it can’t change safely. It asks before closing Steam and won’t close it while a Steam game is running.

## What happens to the original files

Parasol records each file change and saves the originals so it can undo a failed install. When you remove a mod, it restores the originals and keeps settings you edited. If a game update has replaced an original file in the meantime, Parasol saves the newer file instead of putting the old one back.

## Contribute

To report bugs, help with translations, update lists or change code, see the [contribution guide](https://github.com/TheForgotten69/Parasol/blob/main/CONTRIBUTING.md).

If you’re looking through the source, the interface is in `crates/app` and uses [gpui-fast](https://crates.io/crates/gpui-fast). Game detection and installation are in `crates/core`. Parasol’s licence is [GPL-3.0-or-later](https://github.com/TheForgotten69/Parasol/blob/main/LICENSE).

## Credits

RHI and [TwoToneEddy's Linux port](https://github.com/TwoToneEddy/RHI) both use GPL-3.0. The compatibility data, shader lists, anti-cheat detection, store icons, layouts, themes and wording came from RHI. The Linux port helped shape how Parasol records installations, detects Steam and handles launch options.

RHI translation credits go to ds1s1s1, Claude, Chace2005, Guillaume0398, Ilithy, RankFTW, GS, Lagarto, evstouq, HuaHua-Technophile, Juij and DC1024. The pack and add-on lists credit their authors.
