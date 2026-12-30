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
| RenoDX mods | `RankFTW/rhi-repo` | at each start |
| Shader packs | RHI's C# source, plus its manifest | `packs.json`, written weekly by `.github/workflows/lists.yml`; the manifest's part at each start |
| Effects in each pack, Windows add-ons | the lists of ReShade's own installer (`crosire/reshade-shaders`, branch `list`) | at each start |
| Native add-ons | `crates/core/assets/lists/native-addons.json` | at each start |
| Luma mods | the names in its latest release; dgVoodoo's address from RHI's manifest | at each start |

Every list has a copy in Parasol or on disk, which is used when a download fails or no longer reads. RHI's shader packs are the one list in its source: `tools/rhi_packs.py` fails when that changes form, and the last good list stays.

To add a native add-on, put it in `native-addons.json` with either `file`, its path in the native ReShade's release, or `repository`, whose latest release has an `.addon64`. With `"effects": true` the release's `.zip` is taken instead: its effects and preset go to the game's profile with the add-on.

## Links to shader packs

ReShade does not enter linked folders when it searches one (`recursive_directory_iterator` without `follow_directory_symlink`), but follows a link that a search path goes through. So a game has one link for each pack, `reshade-shaders/Packs/<pack>`, and a search path for each in `ReShade.ini`. Checked on 2026-12-30 with ReShade 6.9.1 under Wine 11.23 with DXVK, and with the native ReShade 6.8.0-beta.3.
