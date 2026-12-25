## Novedades de la 0.9.0

Reúne todos los cambios desde la 0.4.0, también los de la 0.4.1 y la 0.4.2, que no llegaron a publicarse.

### Más fluido

Los tres primeros cambios se notan sobre todo con Frame Generation. En el PC de pruebas (RTX 5060 Ti de 8 GB, 1440p), solo con el primero, los fotogramas propios que llegan a tiempo para 60 fps caminando por el nivel 1-1 pasan del 55 al 65 %.

- **El juego ya no espera a que se copie su memoria a la tarjeta** (NVIDIA): la copia se hace a la vez que el dibujo.
- **Shaders más rápidos con Frame Generation** (NVIDIA).
- **La imagen final se dibuja directamente al tamaño de la ventana**, no a 4K para reducirla después.
- **Unos 400 MB menos de memoria de vídeo** a 1440p, con las mismas texturas. En las pruebas con una tarjeta de 8 GB ya no hay caídas fuertes de fps al cambiar de mapa.
- **Los archivos de un mapa que se carga por primera vez se leen más rápido.**

### Arreglos

- **El sonido ya no se corta.** En la 0.4.0, los hilos del juego que lo mezclan podían despertarse tarde.
- **Cambiar el modo de DLSS o apagar el antialiasing** ya no llena la memoria de vídeo.
- **Frame Generation de NVIDIA se usa cuando está elegido.** Si faltaban sus archivos, la 0.4.0 usaba el de AMD sin avisar. Ahora el launcher ofrece descargar lo que falte.
- **La ventana del juego empieza en negro.** Antes aparecía un rectángulo blanco durante unos segundos.

### Launcher

- **Todas las opciones de PC**, en Gráficos y Ajustes. En el juego, SETTINGS > PC conserva el ratón y las teclas.
- **Dar prioridad al juego:** minimiza las demás ventanas al jugar y las recupera al salir. Así no ocupan memoria de vídeo. Viene apagado.
- **Frame Generation se elige en una lista:** Desactivado, NVIDIA (DLSS) o AMD (FSR). Viene activado: el de NVIDIA en las RTX 40 y 50, y el de AMD en las demás. Cambiarlo ya no obliga a preparar otra vez los shaders.
- Opción para saltar los logos y el vídeo de inicio.

### En el juego

- **F10** muestra y oculta el overlay de rendimiento, que ahora da más datos.
- **Mayús+F10** guarda los 60 fotogramas siguientes, para informar de un fallo de imagen.

### Cómo actualizar

1. Cierra el juego y el launcher.
2. Descomprime `LoneShade-0.9.0.zip` encima de la versión anterior o en una carpeta nueva.
3. Abre `LoneShade.exe`. Las partidas y los ajustes se conservan.

**Los shaders se preparan otra vez**, unos 25 minutos o más según el PC. Es mejor dejar que termine: si entras antes, habrá tirones en cada mapa.

### Problemas conocidos

- Los 60 fps propios no son estables en las zonas más cargadas.
- La primera vez que llegas a una zona puede haber tirones breves.
- Al volver a DLSS durante la partida, los fps pueden bajar unos 15-20 segundos.
- La niebla de la pantalla de carga puede verse a saltos o parpadear.
- A veces la niebla tiñe la pantalla de negro, blanco, verde o azul. Se quita al reiniciar el juego.
- No se ha probado en tarjetas AMD ni Intel, ni una partida completa.

**No incluye el juego.** Lone Shade se basa en [Regaliant](https://github.com/SulphurS16/Regaliant), de SulphurS16. Licencia GPL-3.0 o posterior.
