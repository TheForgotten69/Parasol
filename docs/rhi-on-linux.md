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
