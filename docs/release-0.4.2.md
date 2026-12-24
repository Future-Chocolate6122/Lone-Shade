## Novedades de la 0.4.2

Incluye también los cambios de la 0.4.1, que no llegó a publicarse.

### Arreglos

- **El sonido ya no se corta.** En la 0.4.0, los hilos del juego que lo mezclan podían despertarse tarde.
- **Menos memoria de vídeo:** unos 400 MB menos a 1440p, con las mismas texturas. En las pruebas con una tarjeta de 8 GB ya no hay caídas fuertes de fps al cambiar de mapa.
- **Cambiar el modo de DLSS o apagar el antialiasing** ya no llena la memoria de vídeo.
- **Frame Generation de NVIDIA se usa cuando está elegido.** Si faltaban sus archivos, la 0.4.0 usaba el de AMD sin avisar. Ahora el launcher ofrece descargar lo que falte.
- **La ventana del juego empieza en negro.** Antes aparecía un rectángulo blanco durante unos segundos.
- **Los archivos de un mapa que se carga por primera vez se leen más rápido.**

### Launcher

- **Todas las opciones de PC**, en Gráficos y Ajustes. En el juego, SETTINGS > PC conserva el ratón y las teclas.
- **Dar prioridad al juego:** minimiza las demás ventanas al jugar y las recupera al salir. Así no ocupan memoria de vídeo. Viene apagado.
- **Frame Generation se elige en una lista:** Desactivado, NVIDIA (DLSS) o AMD (FSR). Viene activado: el de NVIDIA en las RTX 40 y 50, y el de AMD en las demás.
- Opción para saltar los logos y el vídeo de inicio.

### En el juego

- **F10** muestra y oculta el overlay de rendimiento, que ahora da más datos.
- **Mayús+F10** guarda los 60 fotogramas siguientes, para informar de un fallo de imagen.

### Cómo actualizar

1. Cierra el juego y el launcher.
2. Descomprime `LoneShade-0.4.2.zip` encima de la versión anterior o en una carpeta nueva.
3. Abre `LoneShade.exe`. Las partidas, los ajustes y los shaders de la 0.4.0 se conservan.

Si nunca habías cambiado Frame Generation, se activará y los shaders se prepararán otra vez, unos 25 minutos o más. Para evitarlo, elige Desactivado en Gráficos antes de pulsar Jugar.

### Problemas conocidos

- Los 60 fps propios no son estables en las zonas más cargadas.
- La primera vez que llegas a una zona puede haber tirones breves.
- Al volver a DLSS durante la partida, los fps pueden bajar unos 15-20 segundos.
- La niebla de la pantalla de carga puede verse a saltos o parpadear.
- A veces la niebla tiñe la pantalla de negro, blanco, verde o azul. Se quita al reiniciar el juego.
- No se ha probado en tarjetas AMD ni Intel, ni una partida completa.

**No incluye el juego.** Lone Shade se basa en [Regaliant](https://github.com/SulphurS16/Regaliant), de SulphurS16. Licencia GPL-3.0 o posterior.
