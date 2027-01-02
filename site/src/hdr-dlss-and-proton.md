# HDR, DLSS and Proton

## Enable HDR on launch

Start by turning on HDR for your display. In Parasol, select your Windows game, turn on **HDR on launch** and apply the [launch options](launch-options.md).

<div class="towel small orange"><a href="img/phone-launch.webp"><img src="img/phone-launch.webp" alt="Launch button with the HDR on launch option." width="640" height="480"></a></div>

Parasol adds `PROTON_ENABLE_WAYLAND=1` and `PROTON_ENABLE_HDR=1`. Check **Proton** for both switches. Valve’s own Proton has neither. If they’re missing, switch this game to a build that supports them, such as GE-Proton.

If your build doesn’t support HDR on launch, you’ll see this warning.

> **HDR on launch does not work with the Proton version this game uses. Choose GE-Proton or Proton-CachyOS for this game. You can install either with ProtonPlus.**

When you turn **HDR on launch** off, Parasol removes the Wayland switch if it added it. If you already had Wayland set to `1`, it stays that way.

For help converting the game’s picture to HDR, see [Windows HDR mods](mods-for-windows-games.md).

On Plasma, you can also use **HDR auto-toggle** and **Change resolution** under **Settings** → **Launch & Display Modes**. These changes last until you quit the game, when your desktop settings return.

## Which DLSS option do I need?

To replace files that came with the game, open **DLSS & Streamline**. Pick a version for each file or use **Quick Apply** for the latest compatible versions. If the original is the only compatible version, keep it. You can also select the original game version later to undo a swap.

For several games at once, use **Settings** → **DLSS & Streamline** → **Batch deploy**.

To change how DLSS runs in one game, open **DLSS settings**. You can pick the DLSS and ray reconstruction models, set the render scale and choose how many frames to generate. [DXVK-NVAPI](https://github.com/jp7677/dxvk-nvapi/wiki/Passing-driver-settings) reads these choices from the launch options.

**Let the game decide** clears an override. Any files you swapped stay in place.

## Where a Proton setting comes from

Open **Proton** for a Windows game to see which build of Proton or Wine it uses. Look up a variable to find out what it does and which values it accepts. Where known, Parasol also shows the current value and where it came from.

If you’ve set the same variable in several places, the first value found in this order takes effect.

1. The game's launch options.
2. The game section in `~/.config/proton/config.ini` for Proton-Wineland.
3. The `[global]` section of that file.
4. The build's `user_settings.py`.

**Save** writes only to the game’s launch options. If you remove a value there, one further down the list can take effect again.

You can get another build with [ProtonPlus](https://github.com/Vysp3r/ProtonPlus). To install Windows components or fonts for a Steam game, use [Protontricks](https://github.com/Matoking/protontricks). It installs them in the game’s Wine prefix, the folder that holds its Windows environment.
