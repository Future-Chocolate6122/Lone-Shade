## Novedades de la 0.4.1

### Arreglos

- **El sonido ya no se corta.** En la 0.4.0, los hilos del juego que lo mezclan podían despertarse tarde.
- **Frame Generation de NVIDIA se usa cuando está elegido.** Si faltaban sus archivos, la 0.4.0 usaba el de AMD sin avisar. Ahora el launcher ofrece descargar todo lo que falte al abrirse y antes de jugar.
- **Cambiar el modo de DLSS o apagar el antialiasing durante la partida** ya no llena la memoria de vídeo ni hunde los fps en tarjetas de 8 GB.
- **Los archivos de un mapa que se carga por primera vez se leen más rápido.**
- Los archivos de NVIDIA ya no se descargan otra vez con cada versión: se guarda una copia junto a los ajustes.

### Launcher

- **Frame Generation se elige en una lista:** Desactivado, NVIDIA (DLSS) o AMD (FSR).
- **Viene activado**, salvo que ya lo hubieras apagado: el de NVIDIA en las RTX 40 y 50, y el de AMD en las demás.
- Página nueva, **Ajustes**, con la opción de saltar los logos y el vídeo de inicio.

### En el juego

- **F10** muestra y oculta el overlay de rendimiento, que ahora da más datos: tiempo por fotograma, porcentaje de fotogramas a 60 fps, memoria de vídeo, reescalado y Frame Generation.
- Guardar 60 fotogramas, que estaba en F10, pasa a Mayús+F10.

### Cómo actualizar

1. Cierra el juego y el launcher.
2. Descomprime `LoneShade-0.4.1.zip` encima de la versión anterior o en una carpeta nueva.
3. Abre `LoneShade.exe`. Las partidas, los ajustes y los shaders de la 0.4.0 se conservan.

Si no tenías Frame Generation activado y nunca lo habías cambiado, se activará y los shaders se prepararán otra vez, unos 25 minutos o más. Para evitarlo, elige Desactivado en Gráficos antes de pulsar Jugar.

### Problemas conocidos

- Al volver a DLSS durante la partida, los fps pueden bajar unos 15-20 segundos.
- En tarjetas de 8 GB, los fps pueden caer a 10-15 al cargar un mapa si otros programas ocupan memoria de vídeo (navegador, grabación). Ciérralos antes de jugar.
- La niebla de la pantalla de carga puede verse a saltos o parpadear, sobre todo con Frame Generation de AMD.
- Los 60 fps propios no son estables en las zonas más cargadas.
- A veces la niebla tiñe la pantalla de negro, blanco, verde o azul. Se quita al reiniciar el juego.
- No se ha probado en tarjetas AMD ni Intel, ni una partida completa.

**No incluye el juego.** Lone Shade se basa en [Regaliant](https://github.com/SulphurS16/Regaliant), de SulphurS16. Licencia GPL-3.0 o posterior.
