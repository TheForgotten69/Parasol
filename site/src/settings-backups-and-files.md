# Settings, backups and files

Press **Ctrl+,** to open **Settings**. Search for a setting or choose a section.

- **General** includes **Language** and [updates](install-and-update.md). There are eleven languages including English.
- In **Appearance & Theme**, choose **System** to follow desktop colours or pick one of nine themes from [RHI](https://github.com/RankFTW/RHI). Parasol follows dark colours and accent changes on Plasma and GNOME. It uses your desktop font and file dialogs and remembers the window.
- Under **ReShade**, set **Overlay key**, **Screenshot key**, **Screenshot folder** and **Peak brightness (RenoDX)** in nits. Use **Folder per game** for separate screenshot folders. Review all values before choosing **Write these to all games**.
- Under **OptiScaler**, set **Overlay key** and choose **Write key to all OptiScaler games**.

<div class="towel red wide"><a href="img/settings-reshade.webp"><img src="img/settings-reshade.webp" alt="ReShade settings with the overlay key, screenshot folder and peak brightness." width="1600" height="975"></a></div>

## Accounts

Open **Accounts & Data**. Both credentials are optional.

- Under **GitHub token**, choose **Create a token**. The app asks for no extra permissions. Paste the token and choose **Save**. This raises the GitHub request limit from 60 to 5,000 per hour.
- For artwork, choose **Get a key** and copy your [SteamGridDB API key](https://www.steamgriddb.com/profile/preferences/api). Paste it and choose **Save**.

Choose **Remove** to clear a stored credential. Each has a separate file readable only by your user. Neither goes into the settings backup.

## Back up and restore

Open **Backup, Data & Tools**. Choose **Backup folder** → **Choose folder...**. Use **Back up now** for a copy before making changes.

Turn on **Automatic backups** to save changed settings and history at most once a day. Parasol keeps the newest five matching backups in that folder. Keep any permanent copy elsewhere.

Choose **Restore from a backup...** and select the JSON file. If the backup adds programs or launch settings, Parasol asks whether you want to restore it. The question lists what would change, including executable paths, arguments and local archives. Choose **Dismiss** if you do not trust the source of the backup.

Before restoring, Parasol saves your current setup in its data folder. The backup covers settings, play sessions and change history. Keep separate copies of games, mods and presets.

## Launch without mods

Close the modded Windows game. Open its menu and choose **Launch in safe mode (no mods)**. Parasol temporarily moves aside the mod files it tracks and puts original files in their place where available. Leave Parasol open until the game exits and the mods return. For the native layer, switch ReShade **Off** instead.

For a running game, use **Suspend game** and **Resume game** in the game menu.

## File locations

Open **Parasol data**, **Settings** or **Downloads** under **Backup, Data & Tools**. These are the default locations. Your XDG directories can differ.

| Location | Contents |
|---|---|
| `~/.config/parasol/` | `settings.json`, `github-token`, `steamgriddb-key` |
| `~/.local/share/parasol/` | `sessions.json`, `changes.json`, `pending.json` for changes still to undo, pre-restore backups, `artwork/` for pictures you chose, `packs/` and `native-reshade/` records |
| `parasol/packs/` in the launcher's data directory | Shader packs for games you run through a Flatpak or Snap launcher |
| `~/.cache/parasol/` | Last scan in `games.json` and cached files including `downloads/` |
| Beside the Windows game executable | `ReShade.ini`, links in `reshade-shaders/Packs/` and `.parasol/` with `installed.json`, original files in `backups/` and recovery files |
| Game install root | `.parasol-dlss/` for DLSS and Streamline swaps |
| `~/.local/lib/reshade/ReShade64.so` | Native library |
| `~/.local/share/vulkan/implicit_layer.d/ReShade64.json` | Vulkan layer description |
| `~/.local/share/reshade/` | `configurations/<profile>/` and `logs/<profile>/` |

For sandboxed games, look for native profiles under `reshade/` in the launcher's data directory. Steam Flatpak uses `~/.var/app/com.valvesoftware.Steam/.local/share/`, other Flatpaks use `~/.var/app/<id>/data/`, and Steam Snap uses `~/snap/steam/common/.local/share/`.

Keep installation records until you have [removed the mods](install-and-update.md#remove-parasol).
