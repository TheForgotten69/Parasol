# Your games

Parasol can show the last scan while it looks for changes. Press **F5** to scan again. Clear filters before you add a missing game.

## Where to look

| Source | What Parasol looks for |
|---|---|
| Steam | Installed games in Steam libraries, including Flatpak and Snap installations |
| Heroic | Epic, GOG, Amazon and games added to Heroic by hand |
| Lutris | Installed games and their game configurations |
| Bottles | Programs listed in bottles. Use Bottles 65.0 or later |
| Faugus | Entries in its games list |
| [RecompLauncher](https://github.com/elripalda/RecompLauncher) | Installed games in its library |
| GOG installers and Minigalaxy | Game folders under `~/GOG Games` or the Minigalaxy install location. Parasol reads `goggame-*.info` on Windows installs or `gameinfo` and `start.sh` on Linux |

Parasol looks for known emulator programs, Flatpaks and AppImages. It checks `~/Applications`, `~/Applications/publish`, `~/Applications/Vita3K`, `~/AppImages`, `~/.local/bin` and `~/Downloads` for AppImages. Parasol lists individual games for these four emulators.

| Emulator | Where the game list comes from |
|---|---|
| RPCS3 | Disc entries in `games.yml` and installed PS3 games |
| PCSX2 | Game folders in `inis/PCSX2.ini` |
| Dolphin | GameCube and Wii folders in `Dolphin.ini` |
| Eden | Switch folders in `qt-config.ini` |

For Ryujinx, Cemu, Azahar, shadPS4, Vita3K, DuckStation, PPSSPP, Flycast, xemu and RetroArch, select the emulator itself. See [emulator profiles](native-games-and-emulators.md).

## Add or correct a game

- Choose **Add Game** (the plus button) above the list and select the executable.
- For several games, open **Settings** → **Library & Folders** → **Add folder**, then use **Scan now**.
- In **Game settings**, correct **Game name** if the mod match is wrong. Check **Game type**, **Graphics API** and **Launch executable**. Use **Automatic** to return to detection where offered. Use **Save** for text changes.
- Use **Create Desktop Shortcut** for a game you start often.
- To hide a game, choose **Remove from Parasol**. Bring it back under **Settings** → **Library & Folders** → **Removed games** → **Restore**.

## Organise the list

Open **Game list options** to sort by recent play, name, play time or platform. Combine filters for favourites, games with mods and your collections. Search by game name or installed mod. Use **New collection…** in the game menu to make a group and **Manage collections…** to edit groups.

Choose **Spotlight** in the top bar for covers, a banner and cards. Choose **Tabs** for a list with artwork and a tab for each section.

<div class="towel"><a href="img/spotlight.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-main.webp"><img src="img/spotlight.webp" alt="Parasol in the Spotlight layout" width="2080" height="1520"></picture></a></div>

Where data is available, the game page shows achievements, screenshots, news, play history, time to beat and store details. You can also see your notes and the changes Parasol made. Use **Edit layout** to move, resize or hide cards.

For missing artwork, add a [SteamGridDB](https://www.steamgriddb.com) key in [account settings](settings-backups-and-files.md). You can also choose artwork from the game menu.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Arrow keys | Move between games |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous section |
| Alt+Left / Alt+Right | Back / forward |
| Ctrl+F | Search |
| F5 | Check for updates and scan |
| Ctrl+, | Open settings |
| Ctrl+Q | Quit |
