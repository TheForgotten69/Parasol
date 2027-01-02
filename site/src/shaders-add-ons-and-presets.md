# Shaders, <nobr>add-ons</nobr> and presets {#shaders-add-ons-and-presets}

First, choose [Windows ReShade](mods-for-windows-games.md) or [native ReShade](native-games-and-emulators.md) for your game.

## Start with a preset

A preset tells ReShade which effects to use and how to set them up. You may still need the shader files for those effects.

In **Presets** → **Add preset**, open the preset file. Parasol selects it for you.

If any effects are missing, click **Add these packs** to get the ones Parasol found. For files listed after **Not in any known pack:**, check the preset author’s instructions.

**Chosen** marks the active preset. To switch, click **Choose** beside another one. To add the same preset to several games, go to **Settings** → **ReShade** → **Add preset**.

## Pick individual effects

If you’d rather pick your own effects, start in **Shaders**. Browse **Recommended** or **More packs** and add the packs with the shader files you want. You’ll pick the effects themselves in the [in-game overlay](first-steps.md).

Look for **Installed** to see what the current game uses. **Downloaded** just means you have a local copy. Games in the same environment link to that copy, so updating a pack affects every game that uses it.

To start new games with the same packs, click **Use for new games**.

<div class="towel violet"><a href="img/close-shaders.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-shaders.webp"><img src="img/close-shaders.webp" alt="The list of shader packs, with two installed" width="1490" height="900"></picture></a></div>

## Install an add-on

Under **Add-ons**, Parasol lists extensions for the version of ReShade you picked. Click **Add** beside one, or use **Choose...** or drag the file onto the window if you already have it.

Parasol reads the file itself to identify Windows and Linux builds. Renaming the extension won’t make one work on the other platform.

<div class="towel wide"><a href="img/add-ons.webp"><img src="img/add-ons.webp" alt="Add-ons section with Add buttons for listed add-ons." width="1490" height="800"></a></div>

Before changing an add-on, check whether it’s under **Yours, shared by all native games**. See [contributing](how-parasol-works.md#contribute) if you’d like to suggest a Linux add-on for the list.
