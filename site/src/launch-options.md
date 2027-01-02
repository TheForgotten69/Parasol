# Launch options

## Let Parasol apply the changes

For Steam, quit any running Steam games. For other launchers, close the launcher itself first. Otherwise it can overwrite your changes when it exits.

On the game page, click the button for your launcher, such as **Apply to Steam**. If Steam is still open, choose **Close Steam and apply**. Parasol will close Steam and reopen it once the changes are in place.

Parasol saves a backup of the launcher file before it writes to it.

<div class="towel violet wide"><a href="img/step-options.webp"><img src="img/step-options.webp" alt="Reminder to set launch options in Steam, with the Apply to Steam button." width="1490" height="415"></a></div>

## Keep the launcher open

To enter the options by hand, open **Launch options** beside **Launch** and select **Copy launch options**. The **Copy** button in the reminder works too.

Open the game’s settings in your launcher. Some launchers have separate fields for DLL overrides. These tell Wine which copy of a Windows library to load.

<div class="towel small"><a href="img/launch-menu.webp"><img src="img/launch-menu.webp" alt="Menu beside Launch with the launch options entries." width="680" height="470"></a></div>

| Launcher | Where settings live | What to copy |
|---|---|---|
| Steam | `userdata/<account>/config/localconfig.vdf` | Paste the full line. **Launch options in Steam…** opens the Steam settings |
| Heroic | `GamesConfig/<app>.json` | Enter each variable and its value, then any game arguments separately |
| Lutris | `games/<config>.yml` | For Windows games, put each **DLL overrides** entry in the DLL list. Enter other variables and arguments separately |
| Bottles | Program entry in `bottle.yml` | Use the program's variables and arguments |
| Faugus | `faugus-launcher/games.json` | Use the game's variables and arguments |
| [RecompLauncher](https://github.com/elripalda/RecompLauncher) | `com.recomplauncher.app/library.json` | Paste the converted text. This launcher reads double quotes |

If you don’t use a launcher for a Windows game, Parasol runs it with `umu-run` or Wine. Only put arguments for the game itself in **Game settings** → **Launch arguments**.

## How to read a Steam launch line

Steam uses `%command%` for the game. Say you already launch it with `mangohud %command% -dx12`. After adding DLL overrides, the line might look like this.

```sh
WINEDLLOVERRIDES='dxgi=n,b;d3dcompiler_47=n,b' mangohud %command% -dx12
```

Copy the line Parasol gives you for your game. With native ReShade, you’ll see `RESHADE_ENABLE=1` and possibly `RESHADE_PROFILE`. [HDR, DLSS and Proton](hdr-dlss-and-proton.md) can add other variables.

## When Parasol refuses a line

If you write your own Steam launch options, follow the order in the example above. Set each variable once at the start of the line. Next comes any wrapper you use to start the game, such as `mangohud`, then a single standalone `%command%`. Game arguments go last. Keep everything on one line and close all quotes.

You’ll need to edit the line yourself if it runs several commands, uses a wrapper that clears the environment or lets the shell calculate a value. Parasol can’t safely edit those lines.

Parasol also refuses conflicting ReShade settings. Remove `DISABLE_RESHADE` before enabling the native layer and avoid loading both versions at once.
