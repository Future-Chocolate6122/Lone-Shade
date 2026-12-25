# Contributors and licenses

Lone Shade is a modified version of Regaliant. This is who made each part, and under which license.

## The port's code

| Who | What | License |
| --- | --- | --- |
| [SulphurS16](https://github.com/SulphurS16) | Author of [Regaliant](https://github.com/SulphurS16/Regaliant), the port this project is based on: running the game, system, graphics, sound, controls and the first launcher | GPL-3.0 or later, with the additional permission in [docs/license.md](docs/license.md) |
| Regaliant contributors | Testing, bug reports and contributions to Regaliant | GPL-3.0 or later, with the same permission |
| SulphurS16 and the contributors to the native Bloodborne port | The earlier port that much of `crates/runtime`, `crates/sce-elf` and `crates/rdna` derives from | MIT |
| [Future-Chocolate6122](https://github.com/Future-Chocolate6122) | Lone Shade: the new launcher (`crates/launcher-ui`, `crates/launcher-core`), the performance and video memory improvements, and the measuring tools, since December 2026 | GPL-3.0 or later, with the same permission |

The Lone Shade logo is based on Regaliant's.

Much of the code was written with the help of Claude, Anthropic's AI. It is credited as co-author in the corresponding commits.

## Third-party code included in the repository

| Project | Author | Use | License |
| --- | --- | --- | --- |
| [LibAtrac9](third_party/libatrac9) | Alex Barney | ATRAC9 sound | MIT |
| [minimp3](third_party/minimp3) | lieff | MP3 sound | CC0-1.0 |
| Mesa addrlib | Advanced Micro Devices, Inc. | Texture format tables | MIT |
| Cinzel | The Cinzel Project Authors | Font of the launcher's titles | SIL OFL 1.1 |
| Inter | The Inter Project Authors | Font of the launcher's text | SIL OFL 1.1 |

## Libraries used by the build

The main ones are [egui](https://github.com/emilk/egui) (Emil Ernerfeldt, MIT or Apache-2.0), [wgpu](https://github.com/gfx-rs/wgpu) (The gfx-rs developers, MIT or Apache-2.0), [ash](https://github.com/ash-rs/ash) (Vulkan, MIT or Apache-2.0), [iced](https://github.com/icedland/iced) (MIT), [windows-rs](https://github.com/microsoft/windows-rs) (Microsoft, MIT or Apache-2.0), [mimalloc](https://github.com/microsoft/mimalloc) (Microsoft, MIT), [zstd](https://github.com/facebook/zstd) (Meta, BSD) and [SPIRV-Tools](https://github.com/KhronosGroup/SPIRV-Tools) (The Khronos Group, Apache-2.0).

The full list, with the text of each license, is in [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt). All are compatible with the GPL version 3.

## Files that come with the program

They are in the download's `upscalers` folder, unmodified and with their licenses beside them. They are not under the GPL.

| Component | Company | License |
| --- | --- | --- |
| Streamline | NVIDIA | MIT |
| FSR SDK | AMD | MIT |
| XeSS | Intel | Intel Simplified Software License |

NVIDIA's DLSS and Reflex files are not included. The launcher downloads them from NVIDIA's repositories if you accept their licenses.

## The game

Demon's Souls is © Sony Interactive Entertainment Inc. This project contains no data or code from the game.
