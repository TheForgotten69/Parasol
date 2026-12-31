Select a game and choose [Windows ReShade](Mods-for-Windows-Games) or [native ReShade](Native-Games-and-Emulators).

## Start with a preset

A preset selects effects and their settings. It may refer to shader files you do not have.

1. Open **Presets** → **Add preset** and select the preset file. Parasol adds it and selects it.
2. Choose **Add these packs** if Parasol finds missing effects in known packs.
3. If you see **Not in any known pack:** followed by filenames, check the preset author's instructions for those files.
4. Use **Choose** to switch presets. **Chosen** marks the active one.

To add a preset to several games, use **Settings** → **ReShade** → **Add preset**.

## Pick individual effects

Open **Shaders** and look under **More packs**. Each pack contains shader files that create visual effects. Add the packs you want, then open the [in-game overlay](First-Steps) to choose effects.

**Downloaded** means the pack is available locally. Check **Installed** for the selected game. Parasol links games to one downloaded copy within the same environment. Updating it changes every game using that copy. Choose **Use for new games** to start new games with your selection.

![The list of shader packs, with two installed](https://raw.githubusercontent.com/TheForgotten69/Parasol/main/docs/images/shaders.webp)

## Install an add-on

An add-on extends what ReShade can do. Open **Add-ons**. The list follows the version of ReShade you selected. Use **Add** for a listed add-on. For your own file, use **Choose...** or drop it on the window. Parasol reads the file to tell Windows and Linux builds apart. Changing the extension cannot convert one to the other.

Check **Yours, shared by all native games** before changing a shared add-on. To suggest a Linux add-on for the list, see [contributing](How-Parasol-Works#contribute).
