# Install, update and uninstall

[Back to the main page](../README.md) · [Español](install.es.md)

## The game folder

You need your own copy of Demon's Souls for PS5 (PPSA01341, or the United States version, PPSA01342), updated to 01.007.000. The folder must contain:

- `eboot.bin`, decrypted.
- `sce_module`, with `libc.prx` and `libSceNpCppWebApi.prx` decrypted.
- `sce_sys` and the game's data folders.

The decrypted files can also be in a subfolder called `decrypted`. The launcher checks all this when you choose the folder and says what is missing.

## Install

1. Download `LoneShade-<version>.zip` from the [latest release](../../../releases/latest).
2. Right-click the zip, choose **Extract All...** and pick a folder, for example `C:\Games\LoneShade`. Do not use "Program Files": Windows does not let the launcher write there.
3. Open `LoneShade.exe`. If Windows shows a warning, click **More info** and **Run anyway**: the program is not signed.
4. Click **Choose...** and select the game folder.
5. Click **Play**.

The first time, the shaders are prepared before the game opens. On the test PC (Ryzen 7 5800X and RTX 5060 Ti) this takes about 25 minutes. You can stop it: next time it picks up where it left off. On a laptop running on battery the game opens without preparing them, so plug it in the first time.

The shaders are prepared again if you change cards, update its driver or install another version of Lone Shade.

## If you already use Regaliant

Lone Shade uses the same folders, so it keeps your saves and settings. The shaders are different: every time you switch from one to the other they are prepared again.

To keep them apart, create an empty file called `portable.txt` beside `LoneShade.exe` before opening it. Everything is then kept in a `user` folder next to it.

## Update

Close the game and the launcher, and extract the new version over the old one. Saves and settings are kept. The launcher does not look for updates by itself.

## Where everything is kept

- Saves and settings: `%APPDATA%\Regaliant`.
- Shaders and logs: `%LOCALAPPDATA%\Regaliant`.
- NVIDIA's files: beside the program, in `upscalers`, with a copy in `%APPDATA%\Regaliant\nvidia` so they are not downloaded again with every version.

The game copies each save to `%APPDATA%\Regaliant\save-backups` before changing it for the first time in each session.

## If the game does not start

Open a terminal in the Lone Shade folder and type `.\regaliant.exe --safe-mode`. That time it uses the basic settings, in a window and without DLSS, FSR or XeSS.

## Uninstall

Delete the Lone Shade folder. If you do not want to keep the saves, settings and shaders either, delete the two `Regaliant` folders above.
