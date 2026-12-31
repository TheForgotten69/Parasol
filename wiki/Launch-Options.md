Close the launcher before Parasol writes settings. An open launcher can overwrite them when it exits. Finish any Steam games first. Choose **Close Steam and apply** to let Parasol close Steam, make the change and reopen Steam. Close other launchers yourself.

When the game page shows a remaining step, choose the button for your launcher, for example **Apply to Steam**. Parasol backs up the launcher file before writing.

## Keep the launcher open

Open **Launch options** beside **Launch** and choose **Copy launch options**. You can also choose **Copy** in the reminder. Enter the result in that game's launcher settings.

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

The overrides tell Wine which DLLs to load. Use the line for your game. Native ReShade uses `RESHADE_ENABLE=1` and may set `RESHADE_PROFILE`. [HDR, DLSS and Proton](HDR-DLSS-and-Proton) can add more variables.

## When Parasol refuses a line

Keep a custom Steam command on one line with one standalone `%command%`. Close all quotes. Set each variable once, before wrappers such as `mangohud`. Keep game arguments after the command.

Edit complex commands yourself. Parasol cannot safely change several commands, a wrapper that clears the environment, or a value calculated by the shell. It also refuses conflicting ReShade settings. Remove `DISABLE_RESHADE` before enabling the native layer and avoid loading both versions together.
