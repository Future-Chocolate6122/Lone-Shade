# Hoja de ruta hacia 60 fps en 1-1

Objetivo: 60 fps estables en 1-1 (16,7 ms por fotograma) en un Ryzen 7 5800X con RTX 5060 Ti 8 GB.
Estado medido (2026-12-16, con la VRAM holgada): 37-42 fps, 23-27 ms por fotograma, igual en
853x480 que en 1708x960. Detalle de cada medida en `resultados.md`.

## Cómo es un fotograma hoy

Línea temporal del fotograma 9500 (`DS_NATIVE_SUBMIT_TIMELINE`, run 20261216-120450), ~23 ms:

1. 0-2,4 ms: el juego envía la primera parte (13 envíos, entre ellos 958 dispatches de cómputo en
   la cola 0x50).
2. Hasta ~5,3 ms: el port la recorre y la graba.
3. Hasta ~15 ms: la GPU termina la segunda parte del fotograma anterior y luego esta primera parte.
4. A los 15,2 ms, 0,2 ms después de que la GPU termine un envío concreto, el juego entrega la
   segunda parte. Espera resultados de la GPU dentro del fotograma.
5. Hasta ~23 ms: la segunda parte, la imagen y el siguiente fotograma.

Pruebas que fijan qué importa:

- La resolución no importa: 39-42 fps de 853x480 a 1708x960.
- La cadena del port sí: +5 ms de retardo en el hilo `native-guest` bajan de 37,7 a 29,7 fps.
- El doble búfer de pantalla no: liberarlo al copiar no cambió nada (37,1 frente a 37,7).
- El trabajador de grabación no: sin él, 35,4 fps.

Tiempo de GPU de un fotograma (perfil por segmentos, run 20261216-121124): 24,2 ms, de ellos 6,1
de espera y ~18 de trabajo:

| Trabajo | ms | De quién |
| --- | --- | --- |
| Trabajo del juego entre barreras | 11,7 | juego, en shaders traducidos |
| Reescalador | 2,3 | necesario |
| Write-back gathers | 2,0 | port |
| Subidas e importaciones | 1,2 | port |
| Pasadas de guarda | 0,6 | port |

Además, 620 barreras completas por fotograma (53 % del juego, 13 % de esperas, 31 % del port), a
unos 4 µs cada una según los autores.

## Por qué el port no puede ir más holgado

Los gathers copian a la memoria del juego unas 3.148 páginas por fotograma (~12 MB). Casi todas son
de asignadores de tipo GPU. Las reglas que ya existen para no copiar solo descartan 17. El motivo
principal (1.611 páginas): son zonas que lee el propio front-end del port, es decir, datos que
genera la GPU del juego (listas de dibujo, argumentos indirectos) y que el traductor, que corre en
CPU, necesita para seguir. El juego está diseñado para que la GPU prepare trabajo de la GPU; aquí
ese trabajo da la vuelta por la CPU dentro del fotograma, y la GPU espera.

## Proyectos, de más a menos prometedor

Cada uno se mide con el recorrido automático (`-Route 1-1`) frente a la línea base, con al menos
dos sesiones por variante.

1. **Ejecutar en la GPU lo que hoy el front-end lee en CPU.** Traducir los comandos indirectos y
   las listas generadas por la GPU con un shader en la propia GPU, en lugar de copiarlos de vuelta y
   leerlos en CPU. Quita del camino crítico el viaje GPU → CPU → GPU y gran parte de los gathers.
   Es lo que más puede dar (inferido: la espera de ~10 ms de la primera parte, más los 2 ms de
   gathers) y también lo más difícil: semanas, con riesgo de fallos visuales.
2. **Gathers más finos.** Copiar solo lo que la CPU va a leer: aprender por zona qué páginas lee
   el front-end y cuáles solo la GPU, y ampliar las reglas de retención. Ganancia esperada de
   1-2 ms de GPU por fotograma, y menos latencia. Riesgo medio: un dato que falta en la CPU se ve
   como geometría o texturas erróneas.
3. **Barreras más ligeras.** Descartado (2026-12-16): quitar las barreras del juego no movió los
   fps, y una barrera cuesta ~2 µs en esta GPU (`resultados.md`). Planteamiento original: traducir
   las barreras del juego a dependencias de etapa precisas (cómputo con cómputo, gráfico con
   gráfico) en vez de ALL_COMMANDS con ALL_COMMANDS, y juntar las del port. Ganancia acotada:
   1-2 ms como mucho.
4. **Calidad de los shaders traducidos.** Medido (2026-12-16): los modos por carril, que dan
   otra traducción, no mueven los fps; nada que cambie el trabajo de la GPU los mueve. Baja de
   prioridad. Planteamiento original: el trabajo del juego son 11,7 ms de GPU. Perfilar con
   Nsight Graphics los programas más caros de la primera parte y mejorar su traducción en
   `crates/rdna`. Ganancia desconocida hasta perfilar.
5. **Solapar colas.** Las lanes que ya trae el port empeoran (23-30 fps frente a 37,
   2026-12-16). Planteamiento original: ejecutar en paralelo la cola de cómputo del juego (0x50) y
   la gráfica. Hoy las "lanes" son en serie. Ganancia desconocida; riesgo alto de romper la
   sincronización.

Para llegar a 16,7 ms hacen falta, a la vez, ~6-10 ms menos por fotograma. Ninguno de los proyectos
lo da solo con seguridad; el 1 es el único que ataca la causa estructural.

## Mientras tanto, estabilidad

Ya hecho en esta rama: slabs separados para las imágenes de la GPU, de modo que la VRAM vuelve bajo
el presupuesto tras reducirse las texturas. Pendiente de decisión: texturas reducidas desde el
arranque en tarjetas de 8 GB (evita el exceso inicial de VRAM y la caída de DLSS) y reintentar DLSS
cuando la VRAM vuelva a sobrar.
