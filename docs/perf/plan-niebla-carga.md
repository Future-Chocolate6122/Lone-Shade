# Plan: la niebla de la pantalla de carga

Preparado el 2026-12-23 en el chat del launcher. **Sin empezar.** Lo continúa el chat del entorno de desarrollo, cuando el
usuario lo pida allí. Sustituye al paso B de `plan-memoria-mapas.md`. Cómo retomarlo, al final.

Fallo descrito por el usuario: la niebla parpadea en algunas zonas, se oscurece de más y da saltos raros.

## Qué se sabe

- La niebla son partículas que el juego dibuja en una textura propia (`loading_fog`), que la interfaz muestra después a
  pantalla completa. No pasa por la escena 3D.
- Con FG de NVIDIA, las capturas de 1-1 y 4-3 (-174901) salen limpias. Con el de AMD, la mitad de los fotogramas de la
  niebla son copias del anterior (-180536). Eso puede explicar los saltos, no el oscurecimiento ni el parpadeo por zonas.
- Las capturas de -174901 guardaron de media 45 y 23 imágenes por segundo. No se ha comprobado si faltan fotogramas, así
  que "sale limpia" no es definitivo.
- El port ya tuvo un fallo parecido: las nubes de la carga desaparecían a los pocos fotogramas porque una página de
  memoria la escribían a la vez la GPU y la CPU (comentario en `native_rt/exec.rs`, runs -222421 y -222914).

## Causas posibles y qué las distingue

| Causa | Qué se vería | Prueba que la separa |
|---|---|---|
| A. Frame Generation | Fotogramas malos solo entre los del juego | FG apagado, NVIDIA y AMD |
| B. Datos de las partículas mezclados entre CPU y GPU | Grupos de partículas que saltan o faltan, también sin FG | Volcar `loading_fog` y los datos de sus partículas |
| C. La textura se muestra a medio dibujar, o la de otro fotograma | Zonas oscuras durante un fotograma | Comparar la textura con la imagen final |
| D. Memoria de vídeo llena: imágenes soltadas y rehechas en negro | Solo con poca VRAM o al volver a un mapa | Con y sin 512 MiB ocupados |
| E. Reescalado, HDR o ritmo de presentación | La textura está bien y la imagen final no | TAA y DLSS; límite de fps |
| F. Es así en el juego original | Igual en todas las variantes y en la PS5 | Vídeo de la PS5 |

## Método

Cada paso tiene una salida clara. No se corrige nada hasta tener el fallo grabado y su causa separada.

### Paso 1. Tener el fallo delante

1. Fijar con el usuario cuándo lo ve: archipiedra, menú o ambas; qué mapa; qué FG. Sirve un vídeo del móvil.
2. Comprobar el instrumento: que las ráfagas no pierden fotogramas en la carga y que Mayús+F10 guarda imágenes con el
   renderer actual (esa tecla usa otra vía de captura que la orden `burst`). Si no, corregirlo.
3. Reproducirlo con los ajustes del usuario: su versión, su FG, pantalla completa y con sonido, viajando como lo hace él.

**Salida:** una ráfaga donde se vea el fallo y `burst-flicker.py` lo señale. **Si no sale en 3 intentos,** se da al
usuario una versión que grabe sola las pantallas de carga en su PC (solo en local), y se sigue con esa grabación.

### Paso 2. Separar la causa

Primero la prueba que más descarta, cambiando una sola cosa cada vez y con dos cargas por variante:

1. FG apagado. Si el fallo desaparece, es A; si sigue, A queda fuera.
2. Textura `loading_fog` frente a imagen final del mismo fotograma. Si la textura ya está mal, es B, C o D; si está
   bien, es E.
3. Según lo anterior: VRAM holgada o llena (D), interruptores del reparto de páginas entre CPU y GPU (B), orden de
   escritura y lectura de la textura (C), TAA y límite de fps (E).
4. Comparar con un vídeo de la PS5 antes de llamar fallo a algo que es del juego (F).

**Salida:** un cambio que quita el fallo y otro que lo devuelve, repetido dos veces.

### Paso 3. Corregir

- Un arreglo por causa, lo más pequeño posible, con su interruptor `DS_...` para comparar.
- Si hay más de una causa (por ejemplo, saltos por el FG de AMD y oscurecimiento por otra cosa), una por una.
- Si es A y no tiene arreglo limpio, la salida conservadora es apagar FG solo durante la pantalla de carga.

### Paso 4. Validar

- La carga que fallaba, 3 veces con el arreglo y 3 sin él: el fallo sale sin él y nunca con él.
- Cargas de 1-1, 4-3 y el Nexo, con FG de NVIDIA, de AMD y sin FG: sin zonas que cambien y vuelvan de un fotograma a otro.
- La carga no se alarga más de 1 s, y los fps y los tirones de la ruta habitual no empeoran.
- Pasan las pruebas y no hay cortes de sonido.
- El usuario lo confirma en su pantalla. Hasta entonces, no se da por cerrado.

## Para retomarlo en otro chat

**Estado.** Rama `launcher/nuevo` (contiene `perf/herramientas` y todo lo de la 0.4.1), sin subir. Binario de medir:
`scripts\cargo.ps1 build --release -p dsport`. El zip 0.4.1 del 23 de diciembre a las 21:11 ya lleva los arreglos del
cambio de DLSS y de la apertura de archivos.

**Siguiente acción:** paso 1, punto 2 (comprobar el instrumento).

**Preguntado al usuario, sin respuesta:** si la ve al viajar con una archipiedra, desde el menú o en ambos casos; con qué
FG; si puede grabar un vídeo con el móvil.

**Capturar una carga.** `{n}` numera cada carga; sin él, la segunda ráfaga pisa a la primera. Máximo 3.600 imágenes:

```powershell
.\scripts\perf-run.ps1 -Route '1-1,0-1,1-1' -RouteMinutes 3 -Save prueba -Silent -RouteControl '0:burst load{n} 2000 960'
python scripts\burst-flicker.py local-data\runs\<sesión>
```

- Ajustes de la sesión con `-PcSettings @{ FrameGeneration = 1; FrameGenerationKind = 1 }` (Kind 0 automático, 1 AMD);
  `AntiAliasing`: 0 TAA, 1 ninguno, 2 DLSS. Variables con `-Env @{ ... }`.
- VRAM ocupada: `python scripts\vram-ballast.py 512 <segundos>` en paralelo.
- `DS_NATIVE_CACHE_DIR=cache-fg` usa la copia de los shaders ya preparados con FG.
- `local-data/pairs.py` cuenta las copias por fotograma con FG; `local-data/fog.py` busca el tramo de niebla;
  `python local-data/audio-table.py <sesión>`, los cortes de sonido.
- Las ráfagas de las sesiones viejas se borran solas (quedan las de las 10 últimas): copiar aparte la que muestre el fallo.
- El fallo puede pedir sonido y pantalla completa: probar también sin `-Silent`.

**Dónde mirar en el código** (`crates/runtime/src`)

- `native_rt/exec.rs`, `own_ww` y `sub_snaps`: reparto de páginas entre CPU y GPU; el fallo antiguo de las nubes.
  Interruptores: `DS_NATIVE_EXEC_OWN_WW=0` y `DS_NATIVE_EXEC_SUB_SNAPS=0`.
- `native_rt/present.rs`: `own_fg_inputs` (en la carga no hay imagen sin interfaz: FG recibe la imagen entera),
  `own_ffx_frame` (FG de AMD) y `request_burst`.
- `hle/libs/videoout.rs`, `burst_hotkey`: Mayús+F10. Sin comprobar si guarda algo con el renderer actual.
- `native_rt/images.rs`: imágenes soltadas y rehechas.

**Otros pendientes del entorno de desarrollo**

- Primera carga de 1-1 tras reiniciar el PC (lo prueba el usuario; antes, unos 47 s).
- ~15-20 s a ~25 fps al volver a DLSS: sin causa.
- Con FG, ~43 fps propios frente a ~46 el día 20: sin causa.
- Caída al cambiar de mapa: el usuario la da por solucionada; reabrir si vuelve (datos en `resultados.md`).
