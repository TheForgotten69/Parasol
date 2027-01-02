# Mods for Windows games

## Risk of a ban {#before-you-install}

Changing files can get you banned from online games. Parasol checks for Easy Anti-Cheat and BattlEye files and checks Steam information for Valve Anti-Cheat. A game can ship files it does not use. Even if you see no warning, mods may be forbidden. If you are unsure, leave the game unmodified.

Close the game. Open **Components** and read **Info** and any game-specific notes before installing.

## Set up a game in one click

Review **Settings** → **Tune Presets**. The usual setup adds [ReShade](https://reshade.me) and a matching [RenoDX](https://github.com/clshortfuse/renodx) mod. Where there is no RenoDX mod, it adds [Luma](https://github.com/Filoppi/Luma-Framework), which includes its own ReShade.

You can also select [OptiScaler](https://github.com/optiscaler/OptiScaler), [ReLimiter](https://github.com/RankFTW/ReLimiter) if no limiter is installed, compatible DLSS and Streamline updates, and **HDR on launch**.

Choose **Tune game** beside the game name.

Open the **Tuned** menu and choose **Remove tuning** to undo what tuning added. It tracks additions even if a later step failed.

## Choose components yourself

- **Windows ReShade** runs effects and Windows add-ons. It supports DirectX 8 through 12, OpenGL and Vulkan. Choose the latest release, a nightly build or an older version. For effects alone, [native ReShade](native-games-and-emulators.md) may also work.
- **RenoDX** adds HDR through Windows ReShade. Choose the mod for your game. Some entries link to the author's page for the download.
- **Luma** can improve scaling and image quality and add HDR. It includes its own Windows ReShade and, for DirectX 9 games that need it, [dgVoodoo](https://github.com/dege-diosg/dgVoodoo2).
- **DXVK HDR** runs [Lilium's DXVK](https://github.com/EndlesslyFlowering/dxvk) after ReShade for DirectX 8 through 11.
- [RE Framework](https://github.com/praydog/REFramework-nightly) supports scripts, plugins and VR in 64-bit Capcom RE Engine games.
- To cap the frame rate, choose one limiter, [Display Commander](https://github.com/pmnoxx/display-commander) or ReLimiter. Check **Add-ons** for the depth of field fix recommended for some Unreal Engine games.

<div class="towel red"><a href="img/close-reshade.webp"><picture><source media="(max-width: 700px)" srcset="img/phone-reshade.webp"><img src="img/close-reshade.webp" alt="ReShade set to Windows ReShade, above RenoDX and DOF Fix" width="1490" height="630"></picture></a></div>

## Which components cannot go together?

| Component | Cannot be installed with |
|---|---|
| **Windows ReShade** | **Native ReShade**, **Luma** or **OptiScaler** (Vulkan only) |
| **RenoDX** | **Native ReShade**, **Luma** or **DXVK HDR** |
| **Luma** | **Native ReShade**, separate **Windows ReShade**, **RenoDX**, **DXVK HDR** or **OptiScaler** |
| **DXVK HDR** | **Native ReShade**, **Luma**, **RenoDX** or **OptiScaler** |
| **OptiScaler** | **Luma**, **DXVK HDR** or **Windows ReShade** (Vulkan only) |

## Upscaling and frame generation

**OptiScaler** supports only 64-bit games that use DirectX 11, DirectX 12 or Vulkan. Choose **Newest**, **Nightly** or **Your own archive...** for a local `.7z` or `.zip`.

For the two DLSS frame generation presets from [RHI](https://github.com/RankFTW/RHI), choose **Nightly**, then **Ready settings** → **Use** beside the preset.

- **Real DLSS FG** uses NVIDIA frame generation with Reflex on for RTX 40 and 50 cards.
- **DLSS Enabler FG** is for cards without DLSS frame generation.

Parasol supplies the required Streamline and [DLSS Enabler files](https://github.com/RankFTW/rhi-repo/releases). For changes to files already in the game or to driver settings, see [HDR, DLSS and Proton](hdr-dlss-and-proton.md).

## Your own files

A DLL is a Windows library the game loads. Use **Add a DLL or ASI mod...** for a trusted file. Parasol uses [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader) for `.asi` mods. Use **Add a DLL under another name** if the mod requires a different filename. Apply any [launch option changes](launch-options.md).
