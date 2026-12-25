<div align="center">

<img src="assets/lone-shade-logo.png" alt="Lone Shade logo" width="160">

# Lone Shade

**Demon's Souls for PS5, on your PC**

Unofficial port for Windows with more fps, a launcher in four languages and improvements for 8 GB cards.

[![Download](https://img.shields.io/badge/Download-latest_version-d9743f?style=for-the-badge)](../../releases/latest)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10_and_11-1f4e5f?style=for-the-badge)](#requirements)
[![Vulkan 1.3](https://img.shields.io/badge/Vulkan-1.3-1f4e5f?style=for-the-badge)](#requirements)
[![License GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-1f4e5f?style=for-the-badge)](LICENSE)

**English** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

[News](#news) · [Requirements](#requirements) · [Getting started](#getting-started) · [Options](#options) · [Known issues](#known-issues) · [Documentation](#documentation)

<img src="docs/images/en/launcher-play.png" alt="The launcher's main page" width="820">

</div>

<br>

> [!IMPORTANT]
> **The game is not included.** You need your own dumped copy (PPSA01341 or PPSA01342).

Lone Shade runs the game's original program from your copy, without emulating the processor, and draws it with Vulkan. It is a modified version of [Regaliant](https://github.com/SulphurS16/Regaliant) 0.2.3, by SulphurS16.

## Performance

| Walking through level 1-1 | Regaliant 0.2.3 | Lone Shade 0.9.0 |
| :--- | :---: | :---: |
| Average fps | 48 | **54** |
| Fps in the worst stretch | 37 | **40** |
| Frames under 25 ms | 78% | **90%** |

<sub>Ryzen 7 5800X and 8 GB RTX 5060 Ti, at 1440p with DLSS Balanced, reduced textures and no Frame Generation. Average of three runs with Regaliant, built from its source, and four with Lone Shade.</sub>

## News

**Version 0.9.2:** the launcher no longer keeps 300 MB of the graphics card's memory from the game.

**Version 0.9.1:** the launcher and its documents in English, French and German too.

**Version 0.9.0**, with everything that has changed since 0.4.0:

- **Smoother with Frame Generation on NVIDIA cards:** the game's memory is copied to the card while it draws, and the shaders run faster.
- **No more sound cuts** like those in 0.4.0.
- **About 400 MB less video memory** at 1440p, with the same textures. In the 8 GB tests there are no more large fps drops when changing maps.
- **Give the game priority:** minimizes the other windows while you play to leave it the video memory.
- **Every PC option in the launcher**, and changing Frame Generation no longer means preparing the shaders again.
- **F10** shows and hides the performance figures during play.

All the changes are in the [changelog](CHANGELOG.md).

## Requirements

| | |
| :--- | :--- |
| **System** | 64-bit Windows 10 or 11, up to date |
| **Graphics card** | Vulkan 1.3 and 6 GB of memory or more |
| **Processor** | With AVX2: AMD Ryzen, or Intel from 2013 on |
| **RAM** | 32 GB recommended |
| **Disk** | About 5 GB for the shaders, plus the game |
| **Game** | Demon's Souls for PS5, version 01.007.000, decrypted ([details](docs/install.md)) |

## Getting started

1. **Download** `LoneShade-<version>.zip` from the [latest release](../../releases/latest) and extract it to a folder.
2. **Open** `LoneShade.exe`. If Windows warns you, click **More info** and **Run anyway**: the program is not signed.
3. **Choose** the game folder.
4. **Click Play.**

> [!NOTE]
> The first time, the shaders are prepared: about 25 minutes or more, depending on the PC. After that the game opens straight away.

## Options

<div align="center">
<img src="docs/images/en/launcher-graphics.png" alt="The launcher's Graphics page" width="49%">
<img src="docs/images/en/launcher-settings.png" alt="The launcher's Settings page" width="49%">
</div>

<br>

| Option | What it does | Default |
| :--- | :--- | :--- |
| **Launcher language** | English, Spanish, French or German | Windows' |
| **Anti-aliasing and upscaling** | DLSS, FSR, XeSS, the game's TAA or none | DLSS on RTX cards |
| **Frame Generation** | Adds generated frames. It looks smoother, but the controls do not respond any sooner | On: NVIDIA's on RTX 40 and 50, AMD's on the rest |
| **Textures** | Reduced for 6 to 10 GB, Full from 12 GB | Depends on your card |
| **Give the game priority** | Minimizes the other windows when you play and restores them when you quit | Off |
| **Skip the opening movies** | Skips the logos and cuts the opening movie | Off |

The DLSS files are not included: the launcher offers to download them from NVIDIA if you accept their license. The mouse and keys are changed in the game, in **SETTINGS > PC**.

| Key | In the game |
| :--- | :--- |
| **F10** | Shows or hides the performance figures |
| **Shift + F10** | Saves 60 frames, to report a picture fault |
| **Alt + Enter** | Switches between a window and fullscreen |

## Known issues

- 60 fps is not steady in the heaviest areas.
- There may be brief stutters the first time you reach an area.
- The fog may flicker on the loading screen and sometimes tint the picture. Restarting the game removes the tint.
- Not tested on AMD or Intel cards, nor through a whole playthrough.
- There is no online play.

There are more in the [full list](docs/known-issues.md). Found another? See [how to report it](docs/report-a-bug.md) and open it in this repository, not in Regaliant's.

## Documentation

| | |
| :--- | :--- |
| [Install, update and uninstall](docs/install.md) | [Build the project](docs/building.md) |
| [Controls](docs/controls.md) | [Settings](docs/settings.md) |
| [Detailed requirements](docs/requirements.md) | [How it works](docs/how-it-works.md) |

## Credits and license

The credit for the port goes to **SulphurS16** and those who contributed to Regaliant. Everyone involved, with their licenses, is in [CONTRIBUTORS.md](CONTRIBUTORS.md).

Lone Shade is free software under the [GNU GPL version 3](LICENSE) or later, with an additional permission for DLSS and XeSS ([details](docs/license.md)).

<sub>Not affiliated with or endorsed by Sony Interactive Entertainment, Bluepoint Games or FromSoftware. It has no connection with Lone Hunter either. Demon's Souls is a trademark of Sony Interactive Entertainment.</sub>
