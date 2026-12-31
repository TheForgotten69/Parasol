# Why RHI is a source of data, not a submodule

Measured on 2026-12-30, on RHI `c70ace19` (v2.9.7.7), with .NET SDK 11.0.101 and a plain `net10.0` project (issue #1).

| | Files |
|---|---|
| Services and models | 457 |
| With no direct Windows or UI reference | 386 |
| Of those, compile unmodified and without stubs | 94 (5,877 lines) |

The 94 are nearly all records and interfaces. `ManifestService`, `AuxInstallService` (ReShade), `ModInstallService` (RenoDX), `OptiScalerService`, `GameDetectionService` and `PeHeaderService` are not among them.

**What is missing.** Forty files fail at once, mostly for want of `GameCardViewModel`, `SettingsViewModel` and `MainViewModel`; the rest fall with them. With those three stubbed as empty classes, 13 files still fail on Windows-only types (`WinSqliteDb`, `HdrToggleService`, `DisplayLayoutService`'s native structs, `GpuFamily`), and the compiler has not yet checked any method body. The services use about 160 members of the view models, so a stub would have to be written again whenever RHI changes them.

**Decision.** No submodule. Parasol reads RHI's JSON files at runtime, and its Linux logic is ported to Rust from TwoToneEddy's branch. There is nothing to update automatically when RHI releases (issue #8): the data arrives by itself.

## Where each list comes from

| List | Source | Reaches Parasol |
|---|---|---|
| Games, notes, DLL names, DLSS versions | RHI's JSON files | at each start |
| RenoDX mods | `RankFTW/rhi-repo`; its Unreal and Unity mods for a game that has none of its own | at each start |
| Shader packs | RHI's C# source, plus its manifest | at each start |
| Checksums of what is published without one, ReShade's versions | `checksums.json`, written daily by `.github/workflows/lists.yml` | at each start |
| Effects in each pack, Windows add-ons | the lists of ReShade's own installer (`crosire/reshade-shaders`, branch `list`) | at each start |
| DOF Fix | all releases of `RankFTW/rhi-repo` tagged `ue-dof-fix-`, the highest version of them | when shown or installed |
| DLSS Fix, DevKit | RenoDX's snapshot release | when installed |
| Native add-ons | `crates/core/assets/lists/native-addons.json` | at each start |
| ReShade nightly | `nightly.link`, from the builds of `crosire/reshade` | when installed |
| Older ReShades, and the games that need one | RHI's manifest | at each start |
| OptiScaler nightly | the newest release of `optiscaler/OptiScaler-nightly` | at each start once a game uses it |
| OptiScaler presets | RHI's `optiscaler_presets.json` | at each start |
| DLSS Enabler | the releases of `RankFTW/rhi-repo` tagged `DLSS-Enabler-` | when a preset needs it |
| DXVK HDR, ASI Loader | their latest releases | at each start once installed |
| Variables of a Proton | the README of its release, from the repository ProtonPlus noted or its version tells; CachyOS' branch for its own | when a game is shown, once a release |
| Valve Anti-Cheat | Steam's own `appinfo` files | at each scan |
| Luma mods | the names in its latest release; dgVoodoo's address from RHI's manifest | at each start |

Every list has a copy in Parasol or on disk, which is used when a download fails or no longer reads. RHI's shader packs are the one list in its source: when that changes form it is not read, and the last good list stays.

To add a native add-on, put it in `native-addons.json` with either `file`, its path in the native ReShade's release, or `repository`, whose latest release has an `.addon64`. With `"effects": true` the release's `.zip` is taken instead: its effects and preset go to the game's profile with the add-on.

## Links to shader packs

ReShade does not enter linked folders when it searches one (`recursive_directory_iterator` without `follow_directory_symlink`), but follows a link that a search path goes through. So a game has one link for each pack, `reshade-shaders/Packs/<pack>`, and a search path for each in `ReShade.ini`. Checked on 2026-12-30 with ReShade 6.9.1 under Wine 11.23 with DXVK, and with the native ReShade 6.8.0-beta.3.

## Lilium's DXVK with ReShade

RHI loads ReShade as a Vulkan layer there. Under Wine DXVK opens Wine's Vulkan driver itself, so no layer is seen. ReShade can hand on to another DLL instead: `[PROXY] EnableProxyLibrary=1`, `ProxyLibrary=dxvk_dxgi.dll`, with ReShade as `dxgi.dll` and Lilium's `d3d11.dll` beside it. DirectX 9 has the same with `d3d9.dll` and `dxvk_d3d9.dll`. Checked on 2026-12-30 with ReShade 6.9.1 and DXVK v3.2.1-HDR-mod-v0.3.4 under Wine 11.23, in test programs: both had ReShade and an scRGB swapchain. DirectX 8 and 10 use the same files and were not tried.

## DLSS settings

RHI writes them to NVIDIA's driver profile, which Linux does not have. DXVK-NVAPI takes the same settings from `DXVK_NVAPI_DRS_*` variables. Games that have DLSS through Streamline follow them only with `SL_DLSS_OVERRIDE` on, which needs DXVK-NVAPI 0.9.3 or later. The names were checked against its documentation, not in a game.

## ReShade in Vulkan games run through Proton

There ReShade is a Vulkan layer, and three things are needed, all checked on 2026-12-30 with ReShade 6.9.1 under Proton-GE:

- **Khronos' loader.** Wine's `vulkan-1.dll` loads no layers. The one of the Vulkan runtime does, and still draws through Wine's driver. It lies beside the game and is chosen with `WINEDLLOVERRIDES=vulkan-1=n,b`.
- **One value in the prefix's registry**, under `Software\Khronos\Vulkan\ImplicitLayers` of the local machine. `VK_ADD_IMPLICIT_LAYER_PATH` and the user's own registry are ignored: Wine runs programs as administrator, and the loader does not trust either then.
- **A `ReShade.ini` beside the game**, without which ReShade refuses to load as a layer.

[LeShade](https://github.com/Ishidawg/LeShade) does this with `wine regedit` and files in the prefix's `system32`. Parasol edits `system.reg` itself while nothing runs in the prefix (`base::registry`), since a Wine other than the game's converts the prefix to its own version. When Proton makes the prefix anew the value is gone, and Parasol says to reinstall.

DirectX 8 games get crosire's `d3d8to9` as `d3d8.dll` and ReShade as `d3d9.dll`, as in LeShade.
