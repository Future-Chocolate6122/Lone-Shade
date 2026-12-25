Lone Shade {VERSION} - unofficial Demon's Souls port for Windows
=============================================================================

Based on Regaliant, by SulphurS16. You need your own copy of the game: there are
no game files or keys here.


What you need
-------------
- 64-bit Windows 10 or 11.
- A graphics card with Vulkan 1.3 and 6 GB of memory or more.
- A processor with AVX2: AMD Ryzen, or Intel from 2013 on.
- 32 GB of RAM recommended, and about 5 GB free for the shaders.
- Demon's Souls for PS5 (PPSA01341 or PPSA01342), version 01.007.000, in a
  folder, with eboot.bin, libc.prx and libSceNpCppWebApi.prx decrypted.


How to use it
-------------
1. Extract the zip to a folder, for example C:\Games\LoneShade.
2. Open LoneShade.exe. If Windows shows a warning, click "More info" and "Run
   anyway": the program is not signed.
3. Click "Choose..." and select the game folder.
4. Click "Play". The first time, the shaders are prepared: about 25 minutes or
   more.


Options
-------
- Language: the launcher uses Windows' language when it is English, Spanish,
  French or German, and English otherwise. You can change it in Settings.
- Anti-aliasing and upscaling: DLSS (the default on NVIDIA RTX cards), FSR, XeSS,
  the game's TAA or none.
- Frame Generation: it looks smoother, but the controls do not respond any
  sooner. It is on by default: NVIDIA's on RTX 40 and 50 cards, AMD's on the rest.
- Textures (Advanced settings): Reduced for cards with 6 to 10 GB, Full for those
  with 12 GB or more.
- The game opens in fullscreen. Alt+Enter switches to a window.
- Give the game priority (Settings): minimizes the other windows while you play,
  so they do not take video memory from it. It is off by default.
- F10 shows and hides the performance figures. Shift+F10 saves 60 frames, to
  report a picture fault.
- All the PC settings are in the launcher. In the game, SETTINGS > PC keeps the
  mouse and the keys.


Where everything is kept
------------------------
- Saves and settings: %APPDATA%\Regaliant
- Shaders and logs: %LOCALAPPDATA%\Regaliant
- With an empty file called portable.txt beside LoneShade.exe, everything goes to
  a "user" folder next to it.


If something goes wrong
-----------------------
- If the game does not start, open a terminal in this folder and type:
  .\regaliant.exe --safe-mode
- To report a bug, click "Open logs" in the launcher and attach the folder of the
  last session in Lone Shade's repository. Do not report it to the original
  project: its authors do not maintain this version.


License
-------
Copyright (C) 2026 SulphurS16 and the Regaliant contributors.
Copyright (C) 2026 Future-Chocolate6122 (the changes that make Lone Shade).

This is a modified version of Regaliant 0.2.3. It is free software under the GNU
GPL version 3 or later, WITHOUT ANY WARRANTY. The full text is in LICENSE.txt, and
the additional permission for DLSS and XeSS is at the end of this file. The notices
of the third-party parts are in THIRD_PARTY_NOTICES.txt. The source code is in the
GitHub repository you downloaded this program from.

It is not affiliated with or endorsed by Sony Interactive Entertainment, Bluepoint
Games or FromSoftware. It has no connection with Lone Hunter either.

Additional permission under GNU GPL version 3 section 7: If you modify this
program, or any covered work, by linking or combining it with NVIDIA DLSS (the NGX
runtime nvngx_dlss.dll and the NVIDIA Streamline libraries) or Intel XeSS
(libxess.dll), or modified versions of those libraries, containing parts covered by
the terms of their own licenses, the licensors of this program grant you additional
permission to convey the resulting work. The Corresponding Source for a non-source
form of such a combination need not include the source code of those libraries.
