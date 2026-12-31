## ReShade does not show

1. Open **Game settings**. Check **Launch executable** and **Graphics API**. If you see **First choose the program this game starts**, select the executable that runs the game.
2. Check **Components**. For native ReShade, select Vulkan in the game or emulator. Use **Repair** if the layer shows **Needs repair**.
3. Apply any remaining [launch options](Launch-Options). Check for **The launch options set DISABLE_RESHADE, which overrides RESHADE_ENABLE**. Remove the disabling variable if you want the native layer.
4. Check **Settings** → **ReShade** → **Overlay key**. If **Home** does nothing, assign a key your keyboard has. To apply it to existing games, review the other defaults before using **Write these to all games**. Restart the game and press the assigned key.

## A file blocks an install

> **Another change to this game is in progress**

Wait for the other change to finish. If a message names a component that owns the file, remove that component first if you want to replace it.

> **Something other than Parasol changed `<file>`. Move the file somewhere else first**

The message shows the path in place of `<file>`. Close the game. Keep a copy and check what changed before moving it. Leave the [original files and installation records](Settings-Backups-and-Files#file-locations) intact.

> **Luma includes its own copy of ReShade. Remove the installed copy first**

Follow the [component choices](Mods-for-Windows-Games) and review any dependent add-ons before removal.

## Steam or Wine is still running

> **Steam must be closed first. Parasol can close Steam, set the launch options and reopen Steam.**

Exit running Steam games. Choose **Close Steam and apply**. If that fails, follow the message below or [copy the options yourself](Launch-Options).

> **Steam is still open, so nothing changed. Close Steam manually and try again**

> **Wine is still running for this game. Close the game, wait a few seconds and try again**

Wine can still be using the game's registry after its window closes. Wait before retrying.

## Update check incomplete

**Update check incomplete** means some checks did not return an answer. The last known information may still be visible. Check the connection and press **F5** after any request limit clears.

> **GitHub is temporarily blocking further requests from this address. Try again in an hour**

Wait an hour or [add a GitHub token](Settings-Backups-and-Files#accounts).

> **This is not a GitHub token**

Check that you pasted the GitHub token into the correct field.

> **GitHub no longer accepts your token. Checks still work without it, but you may reach the GitHub limit sooner. Add a new token in Settings › Accounts & Data.**

Remove the rejected token or replace it. Checks without a token have a lower limit.

## The AppImage will not update

> **The AppImage was moved or renamed, so Parasol cannot update it. Start Parasol again from its new location.**

Quit the running copy. Open the file at its current path and check for updates again.

## A game stopped working

Try [launching without mods](Settings-Backups-and-Files#launch-without-mods). If the game works, remove the most recent change and try again.

> **This game is currently running without mods. Close it first**

Wait for the game to exit and the files to return before changing components.

If you see an anti-cheat warning, stop and check the game's rules. Safe mode gives no guarantee against a ban. See [anti-cheat advice](Mods-for-Windows-Games#before-you-install).

## Report a bug

Select the game and open **Game settings** → **Copy Report**. Paste the report into a text editor before posting it.

It includes the Parasol version, Linux distribution, game, source and game type. Where available, it adds the executable filename, graphics API, bitness, engine, component, add-on and DLSS file versions, enabled shader packs, current launch options and warnings.

Parasol replaces your home path with `~`. Review the launch options for private values and remove them. In a [GitHub issue](https://github.com/TheForgotten69/Parasol/issues), include the report, exact error, steps to reproduce, what you expected, what happened and whether the game worked without mods.
