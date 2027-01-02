# Shaders, <nobr>add-ons</nobr> and presets {#shaders-add-ons-and-presets}

Select a game and choose [Windows ReShade](mods-for-windows-games.md) or [native ReShade](native-games-and-emulators.md).

## Start with a preset

A preset selects effects and their settings. It may refer to shader files you do not have.

1. Open **Presets** → **Add preset** and select the preset file. Parasol adds it and selects it.
2. Choose **Add these packs** if Parasol finds missing effects in known packs.
3. If you see **Not in any known pack:** followed by filenames, check the preset author's instructions for those files.
4. Use **Choose** to switch presets. **Chosen** marks the active one.

To add a preset to several games, use **Settings** → **ReShade** → **Add preset**.

## Pick individual effects

Open **Shaders** to see **Recommended** packs first, followed by **More packs**. Each pack contains shader files that create visual effects. Add the packs you want, then open the [in-game overlay](first-steps.md) to choose effects.

**Downloaded** means the pack is available locally. Check **Installed** for the selected game. Parasol links games to one downloaded copy within the same environment. Updating it changes every game using that copy. Choose **Use for new games** to start new games with your selection.

<div class="towel violet"><a href="img/close-shaders.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-shaders.webp"><img src="img/close-shaders.webp" alt="The list of shader packs, with two installed" width="1490" height="900"></picture></a></div>

## Install an add-on

An add-on extends what ReShade can do. Open **Add-ons**. The list follows the version of ReShade you selected. Use **Add** for a listed add-on. For your own file, use **Choose...** or drop it on the window. Parasol reads the file to tell Windows and Linux builds apart. Changing the extension cannot convert one to the other.

<div class="towel wide"><a href="img/add-ons.webp"><img src="img/add-ons.webp" alt="Add-ons section with Add buttons for listed add-ons." width="1490" height="800"></a></div>

Check **Yours, shared by all native games** before changing a shared add-on. To suggest a Linux add-on for the list, see [contributing](how-parasol-works.md#contribute).
