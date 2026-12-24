<p align="center"><img src="assets/lone-shade-logo.png" alt="Logo de Lone Shade" width="180"></p>

<h1 align="center">Lone Shade</h1>
<p align="center">
  <b>Demon's Souls en tu PC</b><br>
</p>

<p align="center">
  Windows 10/11 · Vulkan · NVIDIA DLSS · AMD FSR 4 · Frame Generation
</p>

---

**Port no oficial de Demon's Souls (PS5) para Windows, basado en [Regaliant](https://github.com/SulphurS16/Regaliant).**

Lone Shade ejecuta el programa original del juego a partir de tu copia, sin emular el procesador, y lo dibuja con Vulkan. Es una versión modificada de Regaliant 0.2.3, de SulphurS16, con un launcher en español, más fps y mejoras para tarjetas de 8 GB.

> [!IMPORTANT]
> **No incluye el juego.** Necesitas tu propio volcado (PPSA01341).

## Descargar

Ve a la [última versión](../../releases/latest) y descarga `LoneShade-<versión>.zip`.

**Novedades de la 0.4.2:**

- El sonido ya no se corta, como pasaba en la 0.4.0.
- Usa unos 400 MB menos de memoria de vídeo a 1440p, con las mismas texturas. En las pruebas con una tarjeta de 8 GB ya no hay caídas fuertes de fps al cambiar de mapa.
- **Dar prioridad al juego:** minimiza las demás ventanas mientras juegas, para que no ocupen memoria de vídeo.
- Todas las opciones de PC están en el launcher.
- F10 muestra y oculta el rendimiento durante la partida.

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

- **Antialiasing y reescalado:** DLSS, FSR, XeSS, el TAA del juego o ninguno. En las NVIDIA RTX viene elegido DLSS. Su archivo no se incluye: el launcher ofrece descargarlo de NVIDIA al abrirse, si aceptas su licencia.
- **Frame Generation:** muestra un fotograma generado entre cada dos del juego. Se ve más fluido, pero el mando no responde antes. Viene activado: el de NVIDIA (DLSS) en las RTX 40 y 50, y el de AMD (FSR) en las demás. Se puede cambiar o desactivar en la lista. Los archivos de NVIDIA se descargan junto con los de DLSS.
- **Dar prioridad al juego** (en Ajustes): minimiza las demás ventanas al jugar y las recupera al salir. Ayuda en tarjetas de 8 GB si dejas abierto un navegador o un vídeo. Viene apagado.
- **Saltar las cinemáticas de inicio** (en Ajustes).
- **Texturas** (en Ajustes avanzados): *Reducidas* para tarjetas de 6 a 10 GB y *Completas* para las de 12 GB o más. El launcher marca la recomendada para la tuya.

Las opciones de PC están en el launcher: resolución, calidad del reescalado, límite de fps, sonido y más. Dentro del juego, en **SETTINGS > PC**, quedan el ratón y las teclas. El juego se abre en pantalla completa; con Alt+Intro pasa a una ventana.

## Qué cambia respecto a Regaliant 0.2.3

- Launcher nuevo, en español y con lo justo.
- Más fps. En el PC de pruebas (Ryzen 7 5800X y RTX 5060 Ti de 8 GB), de 48 a 55 fps de media caminando por el nivel 1-1, a 1440p con DLSS Equilibrado, texturas reducidas y sin Frame Generation.
- En las pruebas con una tarjeta de 8 GB, sin caídas fuertes de fps por falta de memoria de vídeo.
- Frame Generation de DLSS funciona en tarjetas de 8 GB.

La lista completa está en el [registro de cambios](CHANGELOG.md).

## Problemas conocidos

- Los 60 fps no son estables en las zonas más cargadas.
- La niebla de la pantalla de carga puede verse a saltos o parpadear.
- La primera vez que llegas a una zona puede haber tirones breves.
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
