# Native games and emulators

[Native Linux ReShade](https://github.com/TheForgotten69/reshade) works with 64-bit games that use Vulkan. It runs as a Vulkan layer, applying effects between the game and the graphics driver. If you play through an emulator, set its graphics backend to Vulkan.

## Enable it for one game

Select the game or emulator and open **Components**. If the Vulkan layer isn’t installed yet, click **Install**. Several games can share the same installation.

Switch ReShade **On** for this game and apply the [launch options](launch-options.md) if prompted. You can now pick [shaders, Linux add-ons and a preset](shaders-add-ons-and-presets.md).

Click **Launch** to play. Afterwards, the log will tell you whether the layer loaded.

<div class="towel"><a href="img/emulator.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-emulator.webp"><img src="img/emulator.webp" alt="ReShade switch for the emulator." width="1490" height="250"></picture></a></div>

## Turn it off

To stop using ReShade in just this game, switch it **Off**. **Remove for all games** uninstalls the shared layer and leaves the profiles in place.

## Windows games through Proton

**Native ReShade** also works under Proton if the game is 64-bit and uses Vulkan, either directly or through DXVK or VKD3D-Proton. OpenGL games can’t use the layer.

Windows add-ons such as [RenoDX](https://github.com/clshortfuse/renodx) need **Windows ReShade**. [Luma](https://github.com/Filoppi/Luma-Framework) comes with its own copy. See [component conflicts](mods-for-windows-games.md).

Only one version of ReShade can load at a time. Before switching, read the list of files Parasol will remove. Your shader packs and presets carry over, but Windows add-ons won’t run in the Linux layer.

## Profiles and emulators

A game’s profile stores its settings, shaders, add-ons and preset. You can check which profile you’re using under **Profile name** and find it on disk in [file locations](settings-backups-and-files.md#file-locations).

With RPCS3, PCSX2, Dolphin and Eden, the way you start a game matters. Set up the emulator first.

- If you open a game inside the emulator, it uses the emulator’s profile.
- For separate settings, select the [game under the emulator](your-games.md) and launch it from Parasol. The first time you launch or edit that game, Parasol copies the emulator’s profile. Changes you make to the copy affect only that game.

## If you already installed the layer

If you installed the layer yourself, Parasol may show **In use**. It asks before replacing your installation and puts it back when you remove Parasol’s copy.

If files are missing from a layer Parasol installed, click **Repair**.
