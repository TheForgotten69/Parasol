# Your games

If a game seems to be missing, clear your filters and press **F5** to scan again. Give the scan time to finish before adding the game yourself. Parasol may still be showing the results of the last scan.

## Where Parasol looks for games

| Source | What Parasol looks for |
|---|---|
| Steam | Installed games in Steam libraries, including Flatpak and Snap installations |
| Heroic | Epic, GOG, Amazon and games added to Heroic by hand |
| Lutris | Installed games and their game configurations |
| Bottles | Programs listed in bottles. Use Bottles 65.0 or later |
| Faugus | Entries in its games list |
| [RecompLauncher](https://github.com/elripalda/RecompLauncher) | Installed games in its library |
| GOG installers and Minigalaxy | Game folders under `~/GOG Games` or the Minigalaxy install location. Parasol reads `goggame-*.info` on Windows installs or `gameinfo` and `start.sh` on Linux |

Parasol also looks for known emulators, including Flatpaks and AppImages. It checks these folders for AppImages.

- `~/Applications`, `~/Applications/publish` and `~/Applications/Vita3K`
- `~/AppImages`, `~/.local/bin` and `~/Downloads`

For four emulators you can pick individual games in Parasol.

| Emulator | Where the game list comes from |
|---|---|
| RPCS3 | Disc entries in `games.yml` and installed PS3 games |
| PCSX2 | Game folders in `inis/PCSX2.ini` |
| Dolphin | GameCube and Wii folders in `Dolphin.ini` |
| Eden | Switch folders in `qt-config.ini` |

For Ryujinx, Cemu, Azahar, shadPS4, Vita3K, DuckStation, PPSSPP, Flycast, xemu and RetroArch, select the emulator itself. See [emulator profiles](native-games-and-emulators.md).

## Add or correct a game

To add one game, click **Add Game** (the plus button above the list) and select the executable. If you have a folder of games, go to **Settings** → **Library & Folders** → **Add folder** and run **Scan now**.

If Parasol suggests a mod for the wrong game, check **Game name** in **Game settings**. While you’re there, check **Game type**, **Graphics API** and **Launch executable**. Where available, **Automatic** switches back to detection. Click **Save** after editing text.

For a game you play often, try **Create Desktop Shortcut**. To hide one from the list, use **Remove from Parasol**. You can bring it back under **Settings** → **Library & Folders** → **Removed games** → **Restore**.

## Organise the list

You can search by the name of a game or a mod you’ve installed. In **Game list options**, sort by recent play, name, play time or platform. You can also combine filters for favourites, games with mods and your collections.

To group games, open the game menu and click **New collection…**. You can change the groups later in **Manage collections…**.

The top bar lets you switch layouts. **Spotlight** uses covers, a banner and cards. **Tabs** gives you a list with artwork and a separate tab for each section.

<div class="towel"><a href="img/spotlight.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-main.webp"><img src="img/spotlight.webp" alt="Parasol in the Spotlight layout" width="2080" height="1520"></picture></a></div>

The game page keeps your notes and a record of what Parasol changed. Depending on the information available, you may also see achievements, screenshots, news, play history, time to beat and store details. With **Edit layout** you can move, resize or hide cards.

If artwork is missing, choose your own from the game menu or add a [SteamGridDB](https://www.steamgriddb.com) key in [account settings](settings-backups-and-files.md).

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
