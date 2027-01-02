# First steps

For your first try, pick a Windows game you play offline and read the [anti-cheat warning](mods-for-windows-games.md#before-you-install). If you’re setting up a Linux game or an emulator, follow the [native guide](native-games-and-emulators.md).

## 1. Find your game

Close the game before you open Parasol. Once **Looking for games…** finishes, press **Ctrl+F** and type the game’s name. If it’s missing, you can [add it by hand](your-games.md).

<div class="towel small"><a href="img/step-find.webp"><img src="img/step-find.webp" alt="Game list with a search box for games and installed mods." width="598" height="760"></a></div>

## 2. Check which program runs the game

Select the game and open **Game settings**. Check **Graphics API**, then look at **Launch executable**. This needs to be the program that draws the game, because Parasol puts the mods in the same folder.

<div class="towel orange wide"><a href="img/step-settings.webp"><img src="img/step-settings.webp" alt="Game settings showing Graphics API and Launch executable." width="1490" height="1330"></a></div>

## 3. Start with Windows ReShade

In **Components**, select just **Windows ReShade** for now. If you use the **Tabs** layout, you’ll find it under **Overview**.

<div class="towel red"><a href="img/step-reshade.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-step-reshade.webp"><img src="img/step-reshade.webp" alt="ReShade set to Windows ReShade." width="1490" height="250"></picture></a></div>

## 4. Apply the launch options

If Parasol asks you to change the launch options, click **Apply to Steam**. With another launcher, use its button or [copy the options yourself](launch-options.md).

<div class="towel violet wide"><a href="img/step-options.webp"><img src="img/step-options.webp" alt="Reminder to set launch options in Steam, with the Apply to Steam button." width="1490" height="415"></a></div>

## 5. Open ReShade in the game

Click **Launch** and press **Home** in the game to open the ReShade overlay. If your keyboard has no **Home** key, pick another one under **Settings** → **ReShade** → **Overlay key** before you launch.

If the overlay doesn’t open, [check the key and launch options](troubleshooting.md).

<div class="towel small orange"><a href="img/step-launch.webp"><img src="img/step-launch.webp" alt="Launch button with the HDR on launch option." width="560" height="230"></a></div>

## 6. Try an effect

Tick an effect in the overlay and watch the picture. Once you see it change, you’re ready to [add shader packs and presets](shaders-add-ons-and-presets.md).

## Undo the install

**Remove from Parasol** only hides the game. To uninstall ReShade, quit the game and set ReShade to **Off** in **Components**. Check what Parasol will remove, then apply the updated launch options.
