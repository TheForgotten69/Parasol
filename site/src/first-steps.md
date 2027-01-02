# First steps

Read the [anti-cheat warning](mods-for-windows-games.md#before-you-install) before trying ReShade on a Windows game you play offline. For Linux games or emulators, use the [native guide](native-games-and-emulators.md).

## 1. Find your game

Close the game, open Parasol and wait for **Looking for games…** to finish. Press **Ctrl+F** to search. If the game is missing, [add it by hand](your-games.md).

<div class="towel small"><a href="img/step-find.webp"><img src="img/step-find.webp" alt="Game list with a search box for games and installed mods." width="598" height="760"></a></div>

## 2. Check game settings

Select the game and check **Graphics API** in **Game settings**. For **Launch executable**, choose the program that draws the game. Parasol installs mods beside it.

<div class="towel orange wide"><a href="img/step-settings.webp"><img src="img/step-settings.webp" alt="Game settings showing Graphics API and Launch executable." width="1490" height="1330"></a></div>

## 3. Install Windows ReShade alone

Open **Components** (**Overview** in **Tabs**). Choose only **Windows ReShade**.

<div class="towel red"><a href="img/step-reshade.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-step-reshade.webp"><img src="img/step-reshade.webp" alt="ReShade set to Windows ReShade." width="1490" height="250"></picture></a></div>

## 4. Apply the launch options

If prompted, choose **Apply to Steam**. For other launchers, use the matching button or [copy the options](launch-options.md).

<div class="towel violet wide"><a href="img/step-options.webp"><img src="img/step-options.webp" alt="Reminder to set launch options in Steam, with the Apply to Steam button." width="1490" height="415"></a></div>

## 5. Launch and open the overlay

To change **Home**, set **Settings** → **ReShade** → **Overlay key**. Choose **Launch**, then press **Home** or your chosen key to open ReShade’s in-game menu. If it stays hidden, [check the key and launch options](troubleshooting.md).

<div class="towel small orange"><a href="img/step-launch.webp"><img src="img/step-launch.webp" alt="Launch button with the HDR on launch option." width="560" height="230"></a></div>

## 6. Test ReShade and add shader packs

Tick an effect in the overlay. If the picture changes, ReShade works. Now [add shader packs and presets](shaders-add-ons-and-presets.md).

## Undo the install

Exit the game and switch ReShade to **Off** in **Components**. Review removals and apply the updated launch options. **Remove from Parasol** only hides the game.
