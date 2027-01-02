# Parasol

Rust core (`crates/core`, no UI) and a gpui-fast app (`crates/app`). Logic and its tests live in the core; the app shows it and forwards. Linux only, with no `cfg` and no dependency for another system: `Kind::Windows` is a Windows game run through Proton or Wine.

## Rules

- `parasol::Parasol` is all the app calls. It reads the disk and the network, so the app runs it on the background executor (`Main::work`).
- Every path comes from `Dirs`, so tests and development run on a scratch home. The real home is off limits for installs: `~/.local/lib/reshade` may hold a build of the user's own.
- A test brings what it needs. It must pass offline, and with no game, launcher or emulator on the computer.
- A path from a manifest or an archive goes through `files::resolve`, and files go in a game through `install::folder::Folder` alone, which backs up, records and undoes.
- Every DLL, add-on and program downloaded goes through `Downloads` (`sources/sums.rs`), which holds it to a checksum. `checksums.json` is written by `tools/checksums.py`.
- Settings change through `Parasol::change`, which reads the file again under a lock: two Parasols may be open. Secrets are files of their own (`Parasol::keep_secret`).
- What is the user's is changed only once they said so: closing Steam, replacing a native ReShade that Parasol did not install, restoring a backup that runs programs.
- What cannot be read for certain (a launch line, a list in a new form) is refused, and what was there stays.
- Every text shown goes through `lang::l` or `lf`, on the window's own thread, in simple English with no apostrophes. Where RHI has the words, use its own, so its translations fit. A name that is looked up or kept (`Section::name`, `Card::name`) stays English.
- gpui-fast is pinned exactly: its API changes between releases.

## Read before you change

[docs/](docs/) has the facts no code tells. In [docs/design.md](docs/design.md), read the section of the area you touch:

- **Games and launchers**: finding games, Steam, Lutris, Bottles, emulators, scans, pictures.
- **ReShade and mods**: switching ReShade, add-ons, shader packs, presets, Luma, OptiScaler, DXVK, DLSS, Tune, safe mode.
- **Launch options and Proton**: writing a launcher's settings, HDR, Proton's variables.
- **Lists, versions and languages**: RHI's lists, GitHub, update checks, translations, tags.
- **The window**: layouts, sizes and colours, focus, text boxes, notices.

Before changing how a list is read, or how a DLL loads under Wine, read [docs/rhi-on-linux.md](docs/rhi-on-linux.md): where each list comes from, and what was measured of ReShade, DXVK and Vulkan layers under Wine.

[site/](site/) is the website and its guide, made with mdBook; its front page is `site/src/index.md`. It quotes the window's labels and messages, so change both.

## Checks

- `just ready`: formatting, Clippy and all tests.
- `just test-downloads` after changing a download or an archive reader: it installs every component for real in a scratch home.
- `just site` after changing the website: it opens it, and shows each change as it is saved.
- `just shot out.png Kenshi 1280x840 Shaders "" "" Tabs` after changing the window: it draws it to a file, with a section or a menu (`Launch`) open, then a theme, a language and a layout. It reads the real library, so such a picture is not for publishing.
