## Novedades de la 0.9.1

Reúne todos los cambios desde la 0.4.2, también los de la 0.9.0. Si vienes de una versión anterior, el resto está en el [registro de cambios](https://github.com/Future-Chocolate6122/Lone-Shade/blob/main/CHANGELOG.md) (en inglés).

### Idiomas

- **El launcher está en español, inglés, francés y alemán.** Usa el idioma de Windows y, si no es ninguno de esos, el inglés. Se puede elegir otro en Ajustes.
- El LÉEME del zip también viene en los cuatro idiomas.

### Más fluido

- **El juego ya no espera a que se copie su memoria a la tarjeta** (NVIDIA): la copia se hace a la vez que el dibujo. En el PC de pruebas (RTX 5060 Ti de 8 GB, 1440p, con Frame Generation), los fotogramas propios que llegan a tiempo para 60 fps caminando por el nivel 1-1 pasan del 55 al 65 %.
- **Shaders más rápidos con Frame Generation** (NVIDIA).
- **La imagen final se dibuja directamente al tamaño de la ventana**, no a 4K para reducirla después.
- **Activar o desactivar Frame Generation** ya no obliga a preparar otra vez los shaders.

### Cómo actualizar

1. Cierra el juego y el launcher.
2. Descomprime `LoneShade-0.9.1.zip` encima de la versión anterior o en una carpeta nueva.
3. Abre `LoneShade.exe`. Las partidas y los ajustes se conservan.

**Si vienes de la 0.4.2 o anterior, los shaders se preparan otra vez**, unos 25 minutos o más según el PC. Es mejor dejar que termine: si entras antes, habrá tirones en cada mapa.

### Problemas conocidos

- Los 60 fps propios no son estables en las zonas más cargadas.
- La primera vez que llegas a una zona puede haber tirones breves.
- Algunos defectos visuales en tarjetas gráficas con poca memoria de vídeo (10 GB o menos).
- La niebla de la pantalla de carga puede verse a saltos o parpadear.
- A veces la niebla tiñe la pantalla de negro, blanco, verde o azul. Se quita al reiniciar el juego.
- No se ha probado en tarjetas AMD ni Intel, ni una partida completa.

**No incluye el juego.** Lone Shade se basa en [Regaliant](https://github.com/SulphurS16/Regaliant), de SulphurS16. Licencia GPL-3.0 o posterior.

---

## What's new in 0.9.1

All the changes since 0.4.2, including those of 0.9.0. If you come from an earlier version, the rest is in the [changelog](https://github.com/Future-Chocolate6122/Lone-Shade/blob/main/CHANGELOG.md).

### Languages

- **The launcher is in English, Spanish, French and German.** It uses Windows' language, and English if it is none of those. You can choose another in Settings.
- The zip's README also comes in the four languages.

### Smoother

- **The game no longer waits for its memory to be copied to the graphics card** (NVIDIA): the copy runs alongside the drawing. On the test PC (RTX 5060 Ti 8 GB, 1440p, with Frame Generation), the game's own frames that arrive in time for 60 fps while walking through level 1-1 go from 55 to 65 %.
- **Faster shaders with Frame Generation** (NVIDIA).
- **The final picture is drawn directly at the window's size**, not at 4K and then reduced.
- **Turning Frame Generation on or off** no longer prepares the shaders again.

### How to update

1. Close the game and the launcher.
2. Extract `LoneShade-0.9.1.zip` over the previous version or into a new folder.
3. Open `LoneShade.exe`. Saves and settings are kept.

**If you come from 0.4.2 or earlier, the shaders are prepared again**, about 25 minutes or more depending on the PC. It is better to let it finish: if you start playing before, every map will stutter.

### Known problems

- The game's own 60 fps are not steady in the heaviest areas.
- The first time you reach an area there can be brief stutters.
- Some visual glitches on graphics cards with little video memory (10 GB or less).
- The fog of the loading screen can jump or flicker.
- Sometimes the fog tints the screen black, white, green or blue. Restarting the game clears it.
- It has not been tested on AMD or Intel cards, nor through a whole playthrough.

**The game is not included.** Lone Shade is based on [Regaliant](https://github.com/SulphurS16/Regaliant), by SulphurS16. License: GPL-3.0 or later.
