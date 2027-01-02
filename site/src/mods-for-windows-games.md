# Mods for Windows games

## Risk of a ban {#before-you-install}

You can get banned for changing files in an online game. If you’re unsure whether the game allows mods, leave it as it is.

Parasol looks for Easy Anti-Cheat and BattlEye files and checks Steam for Valve Anti-Cheat. Some games ship anti-cheat files they don’t use. Others may forbid mods even if Parasol shows no warning.

Before installing anything, close the game and read **Info** and any notes for your game in **Components**.

## Set up a game in one click

Check **Settings** → **Tune Presets** first. The usual setup pairs [ReShade](https://reshade.me) with the [RenoDX](https://github.com/clshortfuse/renodx) mod for your game. If there’s no matching mod, Parasol uses [Luma](https://github.com/Filoppi/Luma-Framework) instead. Luma comes with its own ReShade.

You can include [OptiScaler](https://github.com/optiscaler/OptiScaler), compatible DLSS and Streamline updates and **HDR on launch**. If you don’t already have a frame limiter installed, you can add [ReLimiter](https://github.com/RankFTW/ReLimiter) too.

Once you’re happy with the preset, click **Tune game** beside the game’s name.

To undo those additions, open **Tuned** → **Remove tuning**. This works even if tuning failed partway through.

## Choose components yourself

**Windows ReShade** runs effects and Windows add-ons in DirectX 8 through 12, OpenGL and Vulkan games. You can install the latest release, an older version or a nightly build. If you only want effects, [native ReShade](native-games-and-emulators.md) may work too.

For HDR, check which of these options fits your game.

- **RenoDX** adds HDR through Windows ReShade. Pick the mod for your game. Some entries take you to the author’s page to download it.
- **Luma** can add HDR and improve scaling and image quality. Along with Windows ReShade, it includes [dgVoodoo](https://github.com/dege-diosg/dgVoodoo2) for DirectX 9 games that need it.
- **DXVK HDR** runs [Lilium's DXVK](https://github.com/EndlesslyFlowering/dxvk) after ReShade in DirectX 8 through 11 games.

In 64-bit Capcom RE Engine games, [RE Framework](https://github.com/praydog/REFramework-nightly) supports scripts, plugins and VR. For some Unreal Engine games, there’s a recommended depth of field fix under **Add-ons**.

If you want a frame rate cap, use just one limiter. Pick either [Display Commander](https://github.com/pmnoxx/display-commander) or ReLimiter.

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

**OptiScaler** needs a 64-bit game that uses DirectX 11, DirectX 12 or Vulkan. Pick **Newest** or **Nightly** for a download. If you already have a local `.7z` or `.zip` file, select **Your own archive...**.

Both DLSS frame generation presets from [RHI](https://github.com/RankFTW/RHI) need **Nightly**. Open **Ready settings** and click **Use** beside the preset for your card.

- On an RTX 40 or 50 card, **Real DLSS FG** uses NVIDIA frame generation with Reflex enabled.
- For cards without DLSS frame generation, pick **DLSS Enabler FG**.

Parasol provides the required Streamline and [DLSS Enabler files](https://github.com/RankFTW/rhi-repo/releases). To replace files the game already has or change driver settings, see [HDR, DLSS and Proton](hdr-dlss-and-proton.md).

## Your own files

If you have a file you trust, select **Add a DLL or ASI mod...**. A DLL is a Windows library the game loads. If the mod needs the DLL to have a different filename, use **Add a DLL under another name**.

Parasol loads `.asi` mods with [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader). After adding your mod, apply any [changes to the launch options](launch-options.md).
