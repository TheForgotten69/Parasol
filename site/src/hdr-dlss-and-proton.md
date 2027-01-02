# HDR, DLSS and Proton

## Enable HDR on launch

Turn on HDR for your display. Then enable **HDR on launch** for the Windows game and apply its [launch options](launch-options.md).

<div class="towel small orange"><a href="img/phone-launch.webp"><img src="img/phone-launch.webp" alt="Launch button with the HDR on launch option." width="640" height="480"></a></div>

Parasol sets `PROTON_ENABLE_WAYLAND=1` and `PROTON_ENABLE_HDR=1`. Support varies by build. Valve's own Proton has neither switch. If **Proton** does not list them, choose another build for this game, such as GE-Proton.

Parasol warns you when your build does not support HDR on launch.

> **HDR on launch does not work with the Proton version this game uses. Choose GE-Proton or Proton-CachyOS for this game. You can install either with ProtonPlus.**

Turning the option off removes the Wayland switch if Parasol added it. An existing Wayland setting of `1` stays. To convert the game image to HDR, see [Windows HDR mods](mods-for-windows-games.md).

On Plasma, **Settings** → **Launch & Display Modes** lets you use **HDR auto-toggle** and **Change resolution** while a game runs. The desktop settings return when it exits.

## Change files or change settings?

**DLSS & Streamline** changes files the game already ships. Choose a version per file or use **Quick Apply** for the latest compatible versions. If only the original is compatible, leave it in place. Select the original game version to undo a swap. For several games use **Settings** → **DLSS & Streamline** → **Batch deploy**.

**DLSS settings** changes what [DXVK-NVAPI](https://github.com/jp7677/dxvk-nvapi/wiki/Passing-driver-settings) reads from the launch options. Choose the DLSS and ray reconstruction models, render scale and number of generated frames per game. Use **Let the game decide** to drop an override. This does not restore swapped files.

## Find the setting that wins

Open **Proton** on a Windows game to check which Proton or Wine it uses. Look up a variable to see its purpose, accepted values, current value and source where known. Choose **Save** to set it in launch options.

The first applicable value wins.

1. The game's launch options.
2. The game section in `~/.config/proton/config.ini` for Proton-Wineland.
3. The `[global]` section of that file.
4. The build's `user_settings.py`.

Parasol writes only the first location. Removing a value there can reveal a lower-priority setting.

Open [ProtonPlus](https://github.com/Vysp3r/ProtonPlus) to get another build or [Protontricks](https://github.com/Matoking/protontricks) to install Windows components and fonts in a Steam game's Wine prefix, the folder that holds its Windows environment.
