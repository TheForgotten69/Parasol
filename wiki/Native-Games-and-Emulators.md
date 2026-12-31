Use [native Linux ReShade](https://github.com/TheForgotten69/reshade) for a 64-bit game that draws with Vulkan. It works as a Vulkan layer, software that applies effects between the game and the graphics driver. In an emulator, choose Vulkan for graphics.

## Enable it for one game

1. Select the game or emulator and open **Components**.
2. If the layer is missing, choose **Install**. Games can share this installation.
3. Switch ReShade **On** for the game. Apply the [launch options](Launch-Options) if prompted.
4. Choose [shaders, Linux add-ons and a preset](Shaders-Add-ons-and-Presets).
5. Choose **Launch**. After playing, check the log to see whether the layer loaded.

## Turn it off

Choose **Off** for one game. **Remove for all games** removes the shared installation but keeps profiles.

## Windows games through Proton

Choose **Native ReShade** for a 64-bit game that uses Vulkan directly or through DXVK or VKD3D-Proton. OpenGL games cannot use this layer.

Choose **Windows ReShade** for Windows add-ons, including [RenoDX](https://github.com/clshortfuse/renodx). [Luma](https://github.com/Filoppi/Luma-Framework) supplies its own Windows copy. See [component conflicts](Mods-for-Windows-Games).

Only one ReShade can load. Read the removal list before switching. Shader packs and presets carry over. Windows add-ons cannot run in the Linux layer.

## Profiles and emulators

A profile holds the settings, shaders, add-ons and preset for a game. Check **Profile name** if you need to use a specific profile. See [file locations](Settings-Backups-and-Files#file-locations).

For RPCS3, PCSX2, Dolphin and Eden, set up the emulator first. Then select a [game under the emulator](Your-Games) and launch it from Parasol. The first launch or edit copies the emulator profile. You can now change that game independently.

If you open a game inside the emulator, it uses the emulator profile instead.

## If you already installed the layer

**In use** can mean Parasol found your own installation. Parasol asks before replacing it and restores it when you remove its copy. If files from a Parasol installation are missing, use **Repair**.
