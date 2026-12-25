<div align="center">

<img src="assets/lone-shade-logo.png" alt="Logo de Lone Shade" width="160">

# Lone Shade

**Demon's Souls de PS5, en tu PC**

Port no oficial para Windows con más fps, un launcher en cuatro idiomas y mejoras para tarjetas de 8 GB.

[![Descargar](https://img.shields.io/badge/Descargar-%C3%BAltima_versi%C3%B3n-d9743f?style=for-the-badge)](../../releases/latest)
[![Windows 10 y 11](https://img.shields.io/badge/Windows-10_y_11-1f4e5f?style=for-the-badge)](#requisitos)
[![Vulkan 1.3](https://img.shields.io/badge/Vulkan-1.3-1f4e5f?style=for-the-badge)](#requisitos)
[![Licencia GPL-3.0](https://img.shields.io/badge/Licencia-GPL--3.0-1f4e5f?style=for-the-badge)](LICENSE)

[English](README.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md)

[Novedades](#novedades) · [Requisitos](#requisitos) · [Empezar](#empezar) · [Opciones](#opciones) · [Problemas conocidos](#problemas-conocidos) · [Documentación](#documentación)

<img src="docs/images/es/launcher-play.png" alt="Pantalla de inicio del launcher" width="820">

</div>

<br>

> [!IMPORTANT]
> **No incluye el juego.** Necesitas tu propia copia volcada (PPSA01341 o PPSA01342).

Lone Shade ejecuta el programa original del juego a partir de tu copia, sin emular el procesador, y lo dibuja con Vulkan. Es una versión modificada de [Regaliant](https://github.com/SulphurS16/Regaliant) 0.2.3, de SulphurS16.

## Rendimiento

| Caminando por el nivel 1-1 | Regaliant 0.2.3 | Lone Shade 0.9.0 |
| :--- | :---: | :---: |
| Fps medios | 48 | **54** |
| Fps en el peor tramo | 37 | **40** |
| Fotogramas de menos de 25 ms | 78 % | **90 %** |

<sub>Ryzen 7 5800X y RTX 5060 Ti de 8 GB, a 1440p con DLSS Equilibrado, texturas reducidas y sin Frame Generation. Media de tres recorridos con Regaliant, compilado desde su código, y cuatro con Lone Shade.</sub>

## Novedades

**Versión 0.9.2:** el launcher ya no le quita al juego 300 MB de la memoria de la tarjeta gráfica.

**Versión 0.9.1:** el launcher y los textos, también en inglés, francés y alemán.

**Versión 0.9.0**, con todo lo que ha cambiado desde la 0.4.0:

- **Más fluido con Frame Generation en tarjetas NVIDIA:** la memoria del juego se copia a la tarjeta a la vez que se dibuja, y los shaders van más rápido.
- **Sonido sin cortes**, como los que había en la 0.4.0.
- **Unos 400 MB menos de memoria de vídeo** a 1440p, con las mismas texturas. En las pruebas con 8 GB ya no hay caídas fuertes de fps al cambiar de mapa.
- **Dar prioridad al juego:** minimiza las demás ventanas mientras juegas para dejarle la memoria de vídeo.
- **Todas las opciones de PC en el launcher**, y cambiar Frame Generation ya no obliga a preparar otra vez los shaders.
- **F10** muestra y oculta el rendimiento durante la partida.

Todos los cambios están en el [registro de cambios](CHANGELOG.md) (en inglés).

## Requisitos

| | |
| :--- | :--- |
| **Sistema** | Windows 10 u 11 de 64 bits, actualizado |
| **Tarjeta gráfica** | Vulkan 1.3 y 6 GB de memoria o más |
| **Procesador** | Con AVX2: AMD Ryzen, o Intel desde 2013 |
| **Memoria RAM** | 32 GB recomendados |
| **Disco** | Unos 5 GB para los shaders, además del juego |
| **Juego** | Demon's Souls de PS5, versión 01.007.000, descifrado ([detalles](docs/install.es.md)) |

## Empezar

1. **Descarga** `LoneShade-<versión>.zip` de la [última versión](../../releases/latest) y descomprímelo en una carpeta.
2. **Abre** `LoneShade.exe`. Si Windows avisa, pulsa **Más información** y **Ejecutar de todas formas**: el programa no está firmado.
3. **Elige** la carpeta del juego.
4. **Pulsa Jugar.**

> [!NOTE]
> La primera vez se preparan los shaders: unos 25 minutos o más, según el PC. Después el juego se abre directamente.

## Opciones

<div align="center">
<img src="docs/images/es/launcher-graphics.png" alt="Página Gráficos del launcher" width="49%">
<img src="docs/images/es/launcher-settings.png" alt="Página Ajustes del launcher" width="49%">
</div>

<br>

| Opción | Qué hace | De serie |
| :--- | :--- | :--- |
| **Idioma del launcher** | Español, inglés, francés o alemán | El de Windows |
| **Antialiasing y reescalado** | DLSS, FSR, XeSS, el TAA del juego o ninguno | DLSS en las RTX |
| **Frame Generation** | Añade fotogramas generados. Se ve más fluido, pero el mando no responde antes | Activado: NVIDIA en las RTX 40 y 50, AMD en las demás |
| **Texturas** | Reducidas para 6 a 10 GB, Completas desde 12 GB | Según tu tarjeta |
| **Dar prioridad al juego** | Minimiza las demás ventanas al jugar y las recupera al salir | Apagado |
| **Saltar las cinemáticas de inicio** | Quita los logos y corta el vídeo de introducción | Apagado |

Los archivos de DLSS no se incluyen: el launcher ofrece descargarlos de NVIDIA si aceptas su licencia. El ratón y las teclas se cambian dentro del juego, en **SETTINGS > PC**.

| Tecla | En el juego |
| :--- | :--- |
| **F10** | Muestra u oculta el rendimiento |
| **Mayús + F10** | Guarda 60 fotogramas, para informar de un fallo de imagen |
| **Alt + Intro** | Cambia entre ventana y pantalla completa |

## Problemas conocidos

- Los 60 fps no son estables en las zonas más cargadas.
- Puede haber tirones breves la primera vez que llegas a una zona.
- La niebla puede parpadear en la pantalla de carga y, a veces, teñir la imagen de un color. Esto último se quita al reiniciar el juego.
- No se ha probado en tarjetas AMD ni Intel, ni en una partida completa.
- No hay juego en línea.

Hay más en la [lista completa](docs/known-issues.md) (en inglés). ¿Has encontrado otro? Mira [cómo informar](docs/report-a-bug.es.md) y ábrelo en este repositorio, no en el de Regaliant.

## Documentación

| | |
| :--- | :--- |
| [Instalar, actualizar y desinstalar](docs/install.es.md) | [Compilar el proyecto](docs/building.md) (en inglés) |
| [Controles](docs/controls.md) (en inglés) | [Ajustes](docs/settings.md) (en inglés) |
| [Requisitos detallados](docs/requirements.md) (en inglés) | [Cómo funciona](docs/how-it-works.md) (en inglés) |

## Créditos y licencia

El mérito del port es de **SulphurS16** y de quienes han contribuido a Regaliant. Todas las personas y proyectos, con sus licencias, están en [CONTRIBUTORS.md](CONTRIBUTORS.md) (en inglés).

Lone Shade es software libre bajo la [GNU GPL versión 3](LICENSE) o posterior, con un permiso adicional para DLSS y XeSS ([detalles](docs/license.md)).

<sub>Proyecto sin relación con Sony Interactive Entertainment, Bluepoint Games ni FromSoftware, y sin su aprobación. Tampoco tiene relación con Lone Hunter. Demon's Souls es una marca de Sony Interactive Entertainment.</sub>
