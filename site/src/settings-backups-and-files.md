# Settings, backups and files

**Ctrl+,** opens **Settings**, where you can search or browse by section.

In **General**, you’ll find [update options](install-and-update.md) and **Language**. There are eleven languages to choose from, including English.

To match your desktop colours, select **System** in **Appearance & Theme**. On Plasma and GNOME, Parasol follows changes to dark colours and accents. You can also pick one of nine themes from [RHI](https://github.com/RankFTW/RHI). Parasol uses your desktop font and file dialogs and remembers the window.

## Overlay keys and screenshots

Under **ReShade**, you can change **Overlay key** and **Screenshot key**. Pick a **Screenshot folder** and turn on **Folder per game** if you want to keep each game’s pictures separate. **Peak brightness (RenoDX)** is in nits.

Before using **Write these to all games**, check every value here, even if you only changed one key.

OptiScaler has its own **Overlay key** under **OptiScaler**. To apply it everywhere you use OptiScaler, click **Write key to all OptiScaler games**.

<div class="towel red wide"><a href="img/settings-reshade.webp"><img src="img/settings-reshade.webp" alt="ReShade settings with the overlay key, screenshot folder and peak brightness." width="1600" height="975"></a></div>

## Accounts

You can use Parasol without either of the credentials in **Accounts & Data**.

A GitHub token raises the request limit from 60 to 5,000 per hour. Click **Create a token** under **GitHub token**. Parasol asks for no extra permissions. Paste the token back into Parasol and click **Save**.

For artwork, click **Get a key** and copy your [SteamGridDB API key](https://www.steamgriddb.com/profile/preferences/api). Paste it into Parasol and click **Save**.

Parasol stores each credential in a separate file that only your user can read. Neither file goes into a settings backup. Click **Remove** to clear a credential.

## Back up and restore

A backup includes your settings, play sessions and change history. Keep separate copies of your games, mods and presets.

In **Backup, Data & Tools**, set **Backup folder** → **Choose folder...**. If you’re about to change something, click **Back up now** first.

With **Automatic backups** on, Parasol saves changed settings and history at most once a day. It keeps the five newest matching backups in that folder, so put any copy you want to keep permanently somewhere else.

To go back to an earlier setup, click **Restore from a backup...** and open the JSON file. If it adds programs or launch settings, Parasol asks for confirmation. Check the listed changes, including executable paths, arguments and local archives. If you don’t trust the source, click **Dismiss**.

Parasol saves your current setup in its data folder before restoring the backup.

## Launch without mods

For native ReShade, switch it **Off**.

For a modded Windows game, quit the game first. Then open its menu in Parasol and choose **Launch in safe mode (no mods)**. Parasol moves the mod files it tracks out of the way and puts back the originals where it has them.

Leave Parasol open until you’ve quit the game and the mods are back in place.

If you just want to pause a running game, its menu has **Suspend game** and **Resume game**.

## File locations

You can open **Parasol data**, **Settings** and **Downloads** directly from **Backup, Data & Tools**. The paths below are the defaults. Yours may differ if you use other XDG directories.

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

For sandboxed games, look for native profiles in `reshade/` inside the launcher’s data directory.

- Steam Flatpak uses `~/.var/app/com.valvesoftware.Steam/.local/share/`.
- Other Flatpaks use `~/.var/app/<id>/data/`.
- Steam Snap uses `~/snap/steam/common/.local/share/`.

Keep installation records until you have [removed the mods](install-and-update.md#remove-parasol).
