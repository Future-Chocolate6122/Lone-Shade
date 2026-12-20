<p align="center"><img src="assets/lone-shade-logo.png" alt="Logo de Lone Shade" width="180"></p>

# Lone Shade

**Port no oficial de Demon's Souls (PS5) para Windows, basado en [Regaliant](https://github.com/SulphurS16/Regaliant).**

> [!IMPORTANT]
> **No incluye el juego.** Necesitas tu propio volcado desencriptado de Bloodborne, de cualquier edición (EE. UU.
> CUSA00900, Europa CUSA00207, las ediciones Game of the Year como CUSA03173…), en SELF o ELF. Para los parches de
> la comunidad (60/90 FPS o sin límite, resolución, efectos) hace falta la versión 1.09; las demás funcionan a
> 30 FPS. Este proyecto no está afiliado a Sony Interactive Entertainment ni a FromSoftware.

![Launcher de Lone Shade](docs/images/launcher-jugar.png)

Lone Shade ejecuta el programa original del juego a partir de tu copia, sin emular el procesador, y lo dibuja con Vulkan. Es una versión modificada de Regaliant 0.2.3, de SulphurS16, con un launcher nuevo en español y mejoras para tarjetas de 8 GB.

> **Necesitas tu propia copia del juego.** Aquí no hay archivos del juego, ni claves, ni nada que descifre. No pidas ni compartas enlaces para descargarlo.

## Descargar

Ve a la [última versión](../../releases/latest) y descarga `LoneShade-<versión>.zip`.

## Qué necesitas

- Windows 10 u 11 de 64 bits, actualizado.
- Una tarjeta gráfica con Vulkan 1.3 y 6 GB de memoria o más.
- Un procesador con AVX2: AMD Ryzen, o Intel desde 2013.
- 32 GB de RAM recomendados.
- Unos 5 GB libres para los shaders, además del juego.
- Demon's Souls de PS5 (PPSA01341 o PPSA01342), versión 01.007.000, en una carpeta y con su ejecutable y sus bibliotecas descifrados. Los detalles están en la [guía de instalación](docs/install.md).

## Cómo se usa

1. Descomprime el zip en una carpeta, por ejemplo `C:\Juegos\LoneShade`.
2. Abre `LoneShade.exe`. Si Windows muestra un aviso, pulsa **Más información** y **Ejecutar de todas formas**: el programa no está firmado.
3. Pulsa **Elegir...** y selecciona la carpeta del juego.
4. Pulsa **Jugar**. La primera vez se preparan los shaders, unos 25 minutos o más según el PC. Después el juego se abre directamente.

## Opciones del launcher

![Ajustes gráficos](docs/images/launcher-graficos.png)

- **Frame Generation:** muestra un fotograma generado entre cada dos del juego. Se ve más fluido, pero el mando no responde antes. En las RTX 40 y 50 usa los archivos de NVIDIA, que el launcher descarga si aceptas su licencia. En las demás usa FSR.
- **Texturas** (en Ajustes avanzados): *Reducidas* para tarjetas de 6 a 10 GB y *Completas* para las de 12 GB o más. El launcher marca la recomendada para la tuya.

El resto de opciones está dentro del juego, en **SETTINGS > PC**: resolución, DLSS, FSR, XeSS, límite de fps, controles y más. El juego se abre en pantalla completa; con Alt+Intro pasa a una ventana.

## Qué cambia respecto a Regaliant 0.2.3

- Launcher nuevo, en español y con lo justo.
- Más fps. En el PC de pruebas (Ryzen 7 5800X y RTX 5060 Ti de 8 GB), de unos 40 a unos 52 fps caminando por el nivel 1-1.
- En tarjetas de 8 GB, menos tirones y sin caídas fuertes de fps por falta de memoria de vídeo.
- Frame Generation de DLSS funciona en tarjetas de 8 GB.

La lista completa está en el [registro de cambios](CHANGELOG.md).

## Problemas conocidos

- Los 60 fps no son estables en las zonas más cargadas.
- A veces la niebla tiñe la pantalla de negro, blanco, verde o azul. Se quita al reiniciar el juego.
- No se ha probado una partida completa.
- No se ha probado en tarjetas AMD ni Intel.
- No hay juego en línea.

Hay más en la [lista completa](docs/known-issues.md) (en inglés). Si encuentras un fallo nuevo, mira [cómo informar](docs/report-a-bug.md). Los fallos de Lone Shade van en este repositorio, no en el de Regaliant.

## Documentación

- [Instalar, actualizar y desinstalar](docs/install.md)
- [Compilar el proyecto](docs/building.md)
- En inglés, de Regaliant: [controles](docs/controls.md), [ajustes](docs/settings.md), [requisitos](docs/requirements.md) y [cómo funciona](docs/how-it-works.md)

## Créditos y licencia

El mérito del port es de **SulphurS16** y de quienes han contribuido a Regaliant. Todas las personas y proyectos, con sus licencias, están en [CONTRIBUTORS.md](CONTRIBUTORS.md).

Lone Shade es software libre bajo la [GNU GPL versión 3](LICENSE) o posterior, con un permiso adicional para DLSS y XeSS ([detalles](docs/license.md)).

Este proyecto no está afiliado a Sony Interactive Entertainment, Bluepoint Games ni FromSoftware, ni cuenta con su aprobación. Tampoco tiene relación con Lone Hunter. Demon's Souls es una marca de Sony Interactive Entertainment.
