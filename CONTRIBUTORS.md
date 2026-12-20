# Contribuyentes y licencias

Lone Shade es una versión modificada de Regaliant. Aquí está quién ha hecho cada parte y con qué licencia.

## Código del port

| Quién | Qué | Licencia |
| --- | --- | --- |
| [SulphurS16](https://github.com/SulphurS16) | Autor de [Regaliant](https://github.com/SulphurS16/Regaliant), el port en el que se basa este proyecto: ejecución del juego, sistema, gráficos, sonido, controles y el primer launcher | GPL-3.0 o posterior, con el permiso adicional de [docs/license.md](docs/license.md) |
| Contribuyentes de Regaliant | Pruebas, informes de fallos y aportaciones a Regaliant | GPL-3.0 o posterior, con el mismo permiso |
| SulphurS16 y los contribuyentes del port nativo de Bloodborne | El port anterior del que deriva buena parte de `crates/runtime`, `crates/sce-elf` y `crates/rdna` | MIT |
| [Future-Chocolate6122](https://github.com/Future-Chocolate6122) | Lone Shade: el launcher nuevo (`crates/launcher-ui`, `crates/launcher-core`), las mejoras de rendimiento y de memoria de vídeo, y las herramientas de medición, desde diciembre de 2026 | GPL-3.0 o posterior, con el mismo permiso |

El logo de Lone Shade parte del de Regaliant.

Buena parte del código se ha escrito con ayuda de Claude, la IA de Anthropic. Figura como coautora en los commits correspondientes.

## Código de terceros incluido en el repositorio

| Proyecto | Autoría | Uso | Licencia |
| --- | --- | --- | --- |
| [LibAtrac9](third_party/libatrac9) | Alex Barney | Sonido ATRAC9 | MIT |
| [minimp3](third_party/minimp3) | lieff | Sonido MP3 | CC0-1.0 |
| Mesa addrlib | Advanced Micro Devices, Inc. | Tablas de formato de texturas | MIT |
| Cinzel | The Cinzel Project Authors | Letra de los títulos del launcher | SIL OFL 1.1 |
| Inter | The Inter Project Authors | Letra del texto del launcher | SIL OFL 1.1 |

## Bibliotecas usadas al compilar

Las principales son [egui](https://github.com/emilk/egui) (Emil Ernerfeldt, MIT o Apache-2.0), [wgpu](https://github.com/gfx-rs/wgpu) (The gfx-rs developers, MIT o Apache-2.0), [ash](https://github.com/ash-rs/ash) (Vulkan, MIT o Apache-2.0), [iced](https://github.com/icedland/iced) (MIT), [windows-rs](https://github.com/microsoft/windows-rs) (Microsoft, MIT o Apache-2.0), [mimalloc](https://github.com/microsoft/mimalloc) (Microsoft, MIT), [zstd](https://github.com/facebook/zstd) (Meta, BSD) y [SPIRV-Tools](https://github.com/KhronosGroup/SPIRV-Tools) (The Khronos Group, Apache-2.0).

La lista completa, con el texto de cada licencia, está en [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt). Todas son compatibles con la GPL versión 3.

## Archivos que acompañan al programa

Van en la carpeta `upscalers` de la descarga, sin modificar y con su licencia al lado. No están bajo la GPL.

| Componente | Empresa | Licencia |
| --- | --- | --- |
| Streamline | NVIDIA | MIT |
| FSR SDK | AMD | MIT |
| XeSS | Intel | Intel Simplified Software License |

Los archivos de DLSS y Reflex de NVIDIA no se incluyen. El launcher los descarga de los repositorios de NVIDIA si aceptas sus licencias.

## El juego

Demon's Souls es © Sony Interactive Entertainment Inc. Este proyecto no contiene datos ni código del juego.
