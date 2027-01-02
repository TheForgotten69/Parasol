# How Parasol works

Parasol uses compatibility data from [RHI](https://github.com/RankFTW/RHI) by RankFTW. It reads the lists without running the Windows app. See [the Linux build measurements](https://github.com/TheForgotten69/Parasol/blob/main/docs/rhi-on-linux.md) for why.

## Where the files come from

Parasol ships copies of lists for offline use. It reads current lists from GitHub and can fall back to the last good copy. The mods themselves are separate downloads.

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

For games that need them, Parasol downloads [d3d8to9](https://github.com/crosire/d3d8to9) by crosire, the [Vulkan runtime](https://vulkan.lunarg.com) from LunarG and Khronos, or compiler files from Mozilla's Firefox archives. [LeShade](https://github.com/Ishidawg/LeShade) by Ishidawg informed the DirectX 8 and Vulkan setup under Wine.

## Game details and artwork

Parasol reads local Steam files and public Steam information for game details. Time estimates come from [IGDB](https://www.igdb.com) through RHI. The information cards do not change Steam achievements or play history.

Emulator icons come from [Flathub](https://flathub.org). Game covers come from [RetroArch thumbnails](https://thumbnails.libretro.com/), [GameTDB](https://art.gametdb.com), [ps2-covers](https://github.com/xlenore/ps2-covers) and [Nlib](https://api.nlib.cc). [SteamGridDB](https://www.steamgriddb.com) uses your own key.

The [Proton page](hdr-dlss-and-proton.md) uses the installed build's scripts, its developers' README for that release and Parasol's own fallback descriptions.

## Checks and undo

- Parasol checks downloaded programs, Windows libraries (DLLs) and add-ons against SHA-256 checksums from GitHub or its [checksum list](https://github.com/TheForgotten69/Parasol/blob/main/crates/core/assets/lists/checksums.json). Shader archives from a branch lack a published checksum. Choose local files from sources you trust.
- A mod without a version can appear as `snapshot` followed by a checksum. A changed checksum distinguishes a new download.
- Parasol rejects archive and manifest paths that escape the game folder. It records file changes and saves originals. A failed install is rolled back. Removal restores originals and keeps settings you edited. If a game update replaced an original, Parasol saves the newer file instead of restoring an obsolete copy.
- Parasol never loads Windows add-ons as Linux add-ons. It never closes Steam without asking or while a Steam game runs. It refuses [launch options](launch-options.md) it cannot safely edit.

## Contribute

You can report bugs, help with translations, update lists or change code. See [how to contribute](https://github.com/TheForgotten69/Parasol/blob/main/CONTRIBUTING.md).

The interface uses [gpui-fast](https://crates.io/crates/gpui-fast) in `crates/app`. Game detection and installation logic live in `crates/core`. Parasol uses [GPL-3.0-or-later](https://github.com/TheForgotten69/Parasol/blob/main/LICENSE).

RHI and [TwoToneEddy's Linux port](https://github.com/TwoToneEddy/RHI) use GPL-3.0. RHI supplied the compatibility data, shader lists, anti-cheat detection, store icons, layouts, themes and wording. The port informed install records, Steam detection and launch options.

RHI translation credits go to ds1s1s1, Claude, Chace2005, Guillaume0398, Ilithy, RankFTW, GS, Lagarto, evstouq, HuaHua-Technophile, Juij and DC1024. The pack and add-on lists credit their authors.
