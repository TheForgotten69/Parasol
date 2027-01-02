# Install and update

Use a 64-bit x86 Linux system with glibc 2.39 or later and a Vulkan driver.

## Run the AppImage

Download the AppImage from [Parasol releases](https://github.com/TheForgotten69/Parasol/releases). If there is no release yet, [build from source](#build-from-source).

Keep only one Parasol AppImage in the folder. Open a terminal there and run these commands.

```sh
chmod +x Parasol-*.AppImage
./Parasol-*.AppImage
```

Continue with [First steps](first-steps.md).

## Update

Press **F5** to check for updates and scan for games. Choose **Update** for the AppImage. For a source build, get the updated source and build again.

Choose **Update All** to apply available component updates together. In **Settings** → **General**, use **Components to check**, **Background checks** and **Automatic updates** to control what gets checked and updated.

## Build from source

Get the [source](https://github.com/TheForgotten69/Parasol). With Rust 1.100 or later, run this from the project folder.

```sh
cargo run --release -p parasol-app
```

Run `just desktop` to build and add Parasol and its icon to your applications menu. The entry points to `target/release/parasol` in this checkout. Run `just` to list other tasks.

## Remove Parasol

1. Close your games.
2. For each game, remove mods, restore replaced DLSS files and turn ReShade off.
3. Apply any [launch option changes](launch-options.md).
4. For each [native ReShade](native-games-and-emulators.md) installation, select a game that uses it and choose **Remove for all games**. Regular launchers share one installation. Each Flatpak has its own copy, as does Steam Snap.
5. Quit Parasol. Delete the AppImage or your build. If you ran `just desktop`, remove `~/.local/share/applications/parasol.desktop` and `~/.local/share/icons/hicolor/scalable/apps/parasol.svg`.
6. To discard your settings, data and downloads, review the [folder list](settings-backups-and-files.md#file-locations) first. Keep any backups and profiles you want.
