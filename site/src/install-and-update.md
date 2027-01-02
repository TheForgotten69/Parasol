# Install and update

Parasol needs 64-bit x86 Linux, glibc 2.39 or later and a Vulkan driver.

## Run the AppImage

Get the AppImage from [Parasol releases](https://github.com/TheForgotten69/Parasol/releases). If there’s no release yet, you can [build from source](#build-from-source).

Keep just one Parasol AppImage in the folder. Run both commands in a terminal in that folder.

```sh
chmod +x Parasol-*.AppImage
./Parasol-*.AppImage
```

Once Parasol opens, follow [First steps](first-steps.md).

## Update

**F5** checks for updates and scans for games. To update Parasol itself, click **Update** if you use the AppImage. If you built it yourself, get the latest source and rebuild.

**Update All** applies all available component updates together. To control which components Parasol checks and updates, open **Settings** → **General** and look for **Components to check**, **Background checks** and **Automatic updates**.

## Build from source

You’ll need Rust 1.100 or later. Download the [source](https://github.com/TheForgotten69/Parasol) and run this in the project folder.

```sh
cargo run --release -p parasol-app
```

To build Parasol and add it to your applications menu with its icon, run `just desktop`. The menu entry points to `target/release/parasol` in this checkout. For the other tasks, run `just`.

## Remove Parasol

Close all your games and leave Parasol open while you undo the changes.

1. In each game, remove the mods, restore any DLSS files you replaced and turn off ReShade. Apply any [changes to the launch options](launch-options.md).
2. Remove each [native ReShade](native-games-and-emulators.md) installation separately. Regular launchers share one copy, each Flatpak has its own and Steam Snap has another. For each copy, select a game that uses it and click **Remove for all games**.
3. Quit Parasol and delete the AppImage or your build. If you used `just desktop`, also delete `~/.local/share/applications/parasol.desktop` and `~/.local/share/icons/hicolor/scalable/apps/parasol.svg`.

If you want to delete your settings, data and downloads too, check the [folder list](settings-backups-and-files.md#file-locations) first. Save any profiles and backups you want to keep.
