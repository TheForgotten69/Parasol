# Launch options

## Let Parasol apply the changes

1. Exit running Steam games. For other launchers, close the launcher so it cannot overwrite your changes on exit.
2. On the game page, choose the button for your launcher, such as **Apply to Steam**.
3. If Steam is open, choose **Close Steam and apply**. Parasol closes Steam, applies the changes and reopens it.

Parasol backs up the launcher file before writing.

<div class="towel violet wide"><a href="img/step-options.webp"><img src="img/step-options.webp" alt="Reminder to set launch options in Steam, with the Apply to Steam button." width="1490" height="415"></a></div>

## Keep the launcher open

Open **Launch options** beside **Launch** and choose **Copy launch options**. You can also choose **Copy** in the reminder. Enter the result in the game's launcher settings. A DLL is a Windows library a game loads. Overrides tell Wine which copy to use.

<div class="towel small"><a href="img/launch-menu.webp"><img src="img/launch-menu.webp" alt="Menu beside Launch with the launch options entries." width="680" height="470"></a></div>

| Launcher | Where settings live | What to copy |
|---|---|---|
| Steam | `userdata/<account>/config/localconfig.vdf` | Paste the full line. **Launch options in Steam…** opens the Steam settings |
| Heroic | `GamesConfig/<app>.json` | Enter each variable and its value, then any game arguments separately |
| Lutris | `games/<config>.yml` | For Windows games, put each **DLL overrides** entry in the DLL list. Enter other variables and arguments separately |
| Bottles | Program entry in `bottle.yml` | Use the program's variables and arguments |
| Faugus | `faugus-launcher/games.json` | Use the game's variables and arguments |
| [RecompLauncher](https://github.com/elripalda/RecompLauncher) | `com.recomplauncher.app/library.json` | Paste the converted text. This launcher reads double quotes |

For a Windows game without a launcher, Parasol uses `umu-run` or Wine. **Game settings** → **Launch arguments** takes only arguments for the game.

## What changes

In Steam, `%command%` stands for the game. For example, an existing `mangohud %command% -dx12` can become

```sh
WINEDLLOVERRIDES='dxgi=n,b;d3dcompiler_47=n,b' mangohud %command% -dx12
```

Use the line Parasol gives you for your game. Native ReShade uses `RESHADE_ENABLE=1` and may set `RESHADE_PROFILE`. [HDR, DLSS and Proton](hdr-dlss-and-proton.md) can add more variables.

## When Parasol refuses a line

Keep a custom Steam command on one line with one standalone `%command%`. Close all quotes. A wrapper such as `mangohud` starts the game. Set each variable once, before the wrapper. Keep game arguments after the command.

Edit complex commands yourself. Parasol cannot safely change several commands, a wrapper that clears the environment, or a value calculated by the shell. It also refuses conflicting ReShade settings. Remove `DISABLE_RESHADE` before enabling the native layer and avoid loading both versions together.
