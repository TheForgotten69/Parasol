# Troubleshooting

## The ReShade overlay won’t open

Start with **Game settings**. Check **Graphics API** and make sure **Launch executable** points to the program that draws the game. That’s the program to pick if you see **First choose the program this game starts**.

Next, check **Components**. If you use native ReShade, make sure the game or emulator is set to Vulkan. If the layer says **Needs repair**, click **Repair**.

Apply any pending [launch options](launch-options.md). If you want the native layer and see the following warning, remove `DISABLE_RESHADE` from the launch options.

> **The launch options set DISABLE_RESHADE, which overrides RESHADE_ENABLE**

If **Home** still does nothing, check **Settings** → **ReShade** → **Overlay key** and pick a key you have on your keyboard. To change it for existing games, review the other defaults first, then click **Write these to all games**. Restart the game and try the key you picked.

## A file blocks an install

> **Another change to this game is in progress**

Let the current change finish. If Parasol names a component that owns the file you want to replace, you’ll need to remove that component first.

> **Something other than Parasol changed `<file>`. Move the file somewhere else first**

Quit the game and make a copy of the file at the path shown in place of `<file>`. Check what changed before you move it. Keep the [original files and installation records](settings-backups-and-files.md#file-locations) intact.

> **Luma includes its own copy of ReShade. Remove the installed copy first**

Before removing ReShade, check which add-ons depend on it and [which components work together](mods-for-windows-games.md).

## Steam or Wine is still running

> **Steam must be closed first. Parasol can close Steam, set the launch options and reopen Steam.**

Quit any running Steam games, then click **Close Steam and apply**.

> **Steam is still open, so nothing changed. Close Steam manually and try again**

If Steam stays open, close it yourself and try again, or [copy the launch options](launch-options.md).

> **Wine is still running for this game. Close the game, wait a few seconds and try again**

Wine may still be using the game’s registry even after the window disappears. Give it a few seconds before trying again.

## Update check incomplete

When you see **Update check incomplete**, some checks got no response. You may still be looking at the last results. Check your connection first. If you hit a request limit, wait for it to clear before pressing **F5**.

> **GitHub is temporarily blocking further requests from this address. Try again in an hour**

Wait an hour or [add a GitHub token](settings-backups-and-files.md#accounts).

> **This is not a GitHub token**

Make sure you copied the GitHub token and pasted it into the right field.

> **GitHub no longer accepts your token. Checks still work without it, but you may reach the GitHub limit sooner. Add a new token in Settings › Accounts & Data.**

You can remove the rejected token if you’d rather keep checking without one, or replace it.

## The AppImage will not update

> **The AppImage was moved or renamed, so Parasol cannot update it. Start Parasol again from its new location.**

Quit Parasol, open the AppImage from its current location and check for updates again.

## A game stopped working

If you see an anti-cheat warning, stop and check the game’s rules. Safe mode doesn’t guarantee you won’t get banned. Read the [anti-cheat advice](mods-for-windows-games.md#before-you-install).

Otherwise, try [launching without mods](settings-backups-and-files.md#launch-without-mods). If the game works, undo your most recent change and try again.

> **This game is currently running without mods. Close it first**

Wait until the game has closed and Parasol has put the files back before you change any components.

## Report a bug

For the affected game, click **Game settings** → **Copy Report**. Paste the report into a text editor so you can check it before posting.

The report identifies your Parasol version, Linux distribution, game, source and game type. It may also include the executable filename, graphics API, engine and whether the game is 32-bit or 64-bit. Check the versions, shader packs, launch options and warnings it lists.

Parasol replaces your home path with `~`, but the launch options may still contain private values. Remove those before posting.

In your [GitHub issue](https://github.com/TheForgotten69/Parasol/issues), include the report and the exact error. Describe how to reproduce the problem, what you expected and what happened. Mention whether the game worked without mods.
