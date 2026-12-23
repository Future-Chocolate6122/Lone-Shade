# Plan: cambio de mapa (memoria, tiempo de carga y pantalla de carga)

Escrito el 2026-12-23. Trata tres problemas al cambiar de mapa: la memoria que queda ocupada y hunde los fps después, lo
que tarda en cargar (sobre todo 1-1) y la niebla de la pantalla de carga, que parpadea, se oscurece de más y da saltos.

## Qué se sabe

Datos de cuatro partidas del usuario (RTX 5060 Ti de 8 GB, 32 GB de RAM), de las líneas `native exec: memory:`, que se
escriben cada 10 s. MiB.

| Partida | Momento | VRAM usada / límite | Huecos sin usar | fps |
| --- | --- | --- | --- | --- |
| -155301 (día 23) | 15 s después de cargar 1-1 otra vez (359 s) | 6.528 / 6.687 | 888 | 33 |
| | tras cambiar cuatro veces el modo de DLSS (390 s) | 7.051 / 6.693 | 749 | 4 |
| -194357 (día 22) | antes de cargar el mapa (402 s) | 6.281 / 6.626 | 749 | 34 |
| | 20 s después (432 s) | 6.497 / 6.626 | 632 | 12 |
| -225733 (día 21) | antes de cambiar el modo de DLSS (368 s) | 6.511 / 7.028 | 699 | 31 |
| | después (398 s) | 8.391 / 7.028 | 801 | 5 |
| -132200 (día 20) | tutorial, Nexo y 1-1 (2.707 s) | 6.504 / 6.676 | 439 | 31 |

«Huecos» es memoria de vídeo que el port tiene reservada y vacía: la libre dentro de los slabs de imágenes más la
diferencia entre los bloques del espejo y sus páginas en uso.

1. **Tras cargar un nivel quedan 100-600 MB libres.** La VRAM pasa del 46-75 % en el menú al 88-98 % en 1-1.
2. **El port guarda entre 0,4 y 1,2 GB de huecos,** más de lo que falta para tener margen. Tras la carga del día 23, el
   espejo tenía 1.175 MiB en uso dentro de 1.856 de bloques.
3. **Hay dos caídas distintas:**
   - Al cargar un mapa (día 22): de 38 a 11 fps, 67 s antes de tocar ningún ajuste. La VRAM no llegó a pasar del
     límite en las muestras.
   - Al cambiar el modo de DLSS en partida (días 21 y 23): las imágenes crecen entre 0,6 y 1,5 GB, la VRAM pasa del
     límite y los fps se quedan en 3-9. Ocurre con el Frame Generation de AMD y con el de NVIDIA.
4. **La memoria propia del port crece mientras se juega:** de 2,0 a 3,5 GiB en 14 minutos (día 20). No se sabe si se
   estabiliza.
5. **La RAM libre baja hasta 0,3-2 GB** en las cuatro partidas, que se jugaron con otros programas abiertos.

6. **Cargar 1-1 desde el Nexo tardó unos 47 s** (-155301: el vídeo del viaje empieza a los 143,5 s y se juega hacia los
   190). El ejecutor del port trabajaba unos 5 ms por fotograma, a 50-58 fps: el tiempo se va esperando, no dibujando.

## Qué no se sabe

- A qué espera la carga: lectura del disco, descompresión, hilos del juego o un ritmo atado a los fotogramas.
- Si la niebla falla por su simulación (partículas dibujadas en la textura `loading_fog`), por DLSS, por Frame Generation
  o por imágenes que el port suelta y rehace en negro. Solo está la descripción del usuario; falta capturarla.

- Por qué cae el rendimiento el día 22 sin pasar del límite. El port solo trabajaba 4-12 ms por fotograma, así que el
  tiempo se iba en la GPU, en el juego o en otro programa. En esas líneas faltan los tiempos de GPU.
- Si queda memoria del mapa anterior, o si 1-1 simplemente ocupa eso.
- Si pasa en los demás mundos: estas partidas solo tienen tutorial, Nexo y 1-1.

## Paso 1. Medir los cambios de mapa (sin tocar el port)

1. Convertir el análisis de este plan en `scripts\map-memory.py`: detecta cada carga por los archivos del mapa
   (`m02_00_00_00`...) y da VRAM, huecos, espejo, imágenes, memoria del port, RAM y fps antes y a los 30, 60 y 120 s.
2. Recorrido con vuelta al mismo mapa, con `perf-run.ps1 -Route "1-1,3-1,1-1,4-1,1-1"`. **Lo que 1-1 ocupe de más en la
   segunda y la tercera visita es memoria del mapa anterior que no se ha soltado.** Tres sesiones, con el PC sin nada más
   en marcha. Antes, comprobar que el recorrido admite repetir un nivel.
3. Una sesión con `DS_NATIVE_IMAGE_CENSUS=1` y otra con `DS_MEM_TOP=1`, aparte porque alteran los tiempos.
4. Una sesión de 30 minutos en un solo mapa, para separar lo que crece con el tiempo de lo que crece con los mapas.
5. Reproducir la caída del modo de DLSS con órdenes automáticas: Rendimiento, Native AA y Calidad, con y sin Frame
   Generation.

**Se pasa al paso 2 cuando** se sepa cuántos MB deja cada cambio y en qué categoría, con una diferencia mayor que la
variación entre sesiones. Si 1-1 ocupa lo mismo en las tres visitas, no hay restos y se va directo a los huecos.

## Paso 2. Explicar la caída de fps

Con la caída reproducida, distinguir entre tres causas:

| Causa posible | Cómo se comprueba |
| --- | --- |
| Windows mueve memoria de vídeo a la RAM | Tiempo de GPU por fotograma y VRAM residente. Repetir con otro programa ocupando 1 GB de VRAM: debe caer antes |
| El port suelta y rehace texturas sin parar | Texturas devueltas y rehechas por minuto (ya están en el log), antes y después |
| Falta RAM u otro programa ocupa el PC | RAM libre y líneas `host load`. Repetir con todo cerrado |

## Paso A. Tiempo de carga

1. Marcar cada carga: inicio del viaje, primer y último archivo leído, pantalla de carga quitada. Medir por tramo los MB
   leídos, la cola de lecturas, el trabajo de los hilos del juego y los fotogramas dibujados.
2. Probar qué la acorta, cambiando una sola cosa: límite de 60 fps quitado, Frame Generation apagado, segunda carga (con
   los archivos ya en la RAM de Windows) y la siesta de los hilos ociosos apagada.
3. Atacar solo el tramo que mande. Objetivo provisional: la mitad del tiempo actual, sin tirones nuevos al empezar.

## Paso B. Niebla de la pantalla de carga

1. Capturar la pantalla de carga fotograma a fotograma con los ajustes del usuario.
2. Repetir con TAA, sin Frame Generation y sin que el port suelte imágenes, para ver qué quita el fallo.
3. Corregir la causa y comparar fotogramas seguidos: el brillo no debe saltar entre uno y el siguiente.

## Paso 3. Mejoras, por orden

Cada una se prueba sola, con un interruptor `DS_...`, y se queda solo si cumple los criterios del final. Las ganancias
son cotas sacadas de la tabla, no medidas.

1. **Limpiar durante la pantalla de carga** (cota 0,4-1,2 GB). Al detectar un cambio de mapa, compactar los bloques del
   espejo (ya existe `DS_NATIVE_MIRROR_COMPACT`), soltar las texturas que el mapa nuevo no usa y vaciar los slabs casi
   vacíos. Hoy se hace poco a poco y jugando, donde cada vaciado cuesta un tirón.
2. **Cambiar de modo de DLSS sin pico** (cota 0,6-1,5 GB). Esperar a la GPU y soltar las imágenes del tamaño anterior
   antes de crear las nuevas. Si no hay sitio, limpiar primero como en el punto 1.
3. **Recuperarse.** Si la VRAM pasa del límite más de unos segundos, hacer una limpieza completa aunque dé un tirón: es
   mejor que quedarse a 4 fps hasta reiniciar.
4. **Reservar margen.** Mantener unos 300-500 MB libres tras cada carga, bajando antes el detalle de las texturas menos
   usadas. Puede cambiar la imagen, así que lo decide el usuario.
5. **Frenar el crecimiento de la memoria del port,** solo si el paso 1 confirma que no se estabiliza.

El punto 3 no arregla la causa, pero es pequeño y protege al jugador. Si el paso 2 se alarga, se hace antes.

## Cómo se decide si una mejora vale

- VRAM por debajo del 92 % del límite a los 60 s de cada carga, en todos los mapas del recorrido.
- 1-1 ocupa lo mismo en la primera y en la última visita (±100 MB).
- Ninguna caída por debajo del 70 % de los fps previos que dure más de 10 s, tampoco al cambiar el modo de DLSS.
- Los fps medios y los tirones de la ruta habitual no empeoran, y la carga no se alarga más de 1 s.
- Misma imagen (`glitch-check.py`), sin errores nuevos y sin cortes de sonido.
- Tres parejas de sesiones por mejora.

## Riesgos

- Soltar una imagen que la GPU aún usa puede cerrar el juego o dejar partes en negro. Por eso las limpiezas esperan a la
  GPU y se hacen en la carga.
- Una imagen escrita por la GPU y descartada vuelve a cero: ya hay avisos de esto en el log (`made again zeroed`). Esas
  imágenes no se tocan.
- El recorrido automático carga los niveles con una orden de desarrollo, no con las piedras del Nexo. Al final hace falta
  una partida normal del usuario.
