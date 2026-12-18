# Plan de acción 2: trabajar menos por fotograma (2026-12-17)

> **Para agentes:** se ejecuta con superpowers:subagent-driven-development, tarea a tarea y en
> orden (un solo juego a la vez). Los pasos usan casillas (`- [ ]`).

**Objetivo:** acortar el fotograma de ~26 ms hacia 16,7 ms quitando trabajo que el port repite en
cada fotograma: la interpretación de las órdenes de GPU del juego en la CPU, los datos que cruzan
el bus y el coste de los shaders traducidos.

**Enfoque:** el plan 1 (`docs/perf/plan-accion.md`) demostró que quitar un tramo de la cadena solo
mueve la espera al siguiente (pasos 1 y 4). Este plan ataca el volumen de trabajo por fotograma:
primero mide cuánto se repite entre fotogramas y decide con ese dato si se construye una caché;
después reduce lo que cruza el PCIe y perfila los shaders con Nsight Graphics.

**Tecnología:** Rust (crates `runtime` y `native`), Vulkan (ash), PowerShell y Python para medir,
Nsight Systems y Nsight Graphics.

**Spec:** `docs/perf/metodologia-rediseno.md` (metodología) y las secciones de 2026-12-17 al final
de `docs/perf/resultados.md`, sobre todo "Revisión final del plan" (cifras vigentes).

Estado medido (vistas fijas, binario `7fb4c3e5`):

- 37,5-38,3 fps; GPU trabajando ~22 ms por fotograma (`gpu_busy_cal_ms`), de ellos ~5,3 ms que
  añade el port (copia del anillo de registros 2,4, recogidas 1,8, subidas 1,3 menos lo ganado
  con `DS_NATIVE_HOLD_FRONT_PAGES`); parada real de la GPU ~3,5 ms.
- CPU del port por fotograma: recorrido (`native-walk`) ~11-12 ms y lister (`native-list`)
  ~11-12 ms, coste repartido; acelerar solo uno no acorta el fotograma.
- Enlace PCIe 3.0 x8 (~6,3 GB/s útiles) con Resizable BAR activo (BAR1 de 8 GiB).
- GPU Trace (run 20261217-152447, con TAA por error: orientativo): unidades de cálculo al
  ~10-11 % de su pico.
- Sin el límite de 60 (pareja 20261217-163144 / -162513, sección "El límite de 60 y el trabajo
  real por fotograma"): el trabajo real es de ~17-21 ms en 5 de las 7 vistas y ~29 / ~37 ms en v01
  / v06. Con límite hubo fotogramas de 50 y 67 ms que sin límite no aparecieron (1 % bajo 15
  frente a 34,5 fps). **Corregido por la tarea 1:** no los añade el límite, sino los drenajes de
  slabs con presión de VRAM; la sesión sin límite casi no tuvo presión (`resultados.md`, "Plan 2,
  tarea 1").

**Resultado (2026-12-18):** tarea 1, drenaje por uso por defecto (fff41cc0,
`DS_NATIVE_DRAIN_BY_USE`); tareas 2, 3 y 4 descartadas con sus cifras (ce5d3bbf, 12835f4c,
c4e97518); tarea 5, catálogo sin prototipo (a2737bbe, 32f53177, c5414daa); tarea 6, sin prototipo
(018eee12). Resumen en `docs/perf/reanudar.md`.

## Global Constraints

Obligatorias en cada tarea (reglas del usuario en `C:\dev\Regaliant\CLAUDE.md`):

1. Documentación y mensajes en español. Comentarios de código como el resto del repositorio
   (inglés, frases completas, con el run que justifica cada número).
2. Rama `perf/herramientas` en `C:\dev\Regaliant\src`. Prohibido `git push`. No borrar archivos
   ajenos, no instalar programas, no cambiar ajustes del sistema, no reiniciar el PC.
3. Nunca meter en Git archivos del juego ni nada derivado de él (desensamblado, volcados, shaders
   traducidos, logs, capturas, trazas de Nsight). Todo eso se queda en `local-data`. Se pueden
   citar direcciones `eboot+0x...`, hashes de programas y cifras.
4. No cambiar la calidad visual: DLSS en Calidad, texturas como estén.
5. Todo prototipo va detrás de una variable `DS_*`. Solo pasa a ser el valor por defecto si:
   (a) gana más que el ruido en las vistas fijas: 3 parejas alternadas control/prueba con la
   media de ms por fotograma mejor en más de ~0,3 ms y sin solaparse; (b) caminando no empeora
   (2 sesiones por lado), contando también los fotogramas de 40 ms o más; (c) las capturas,
   comparadas por parejas con `perf-report.py <control> <prueba>`, no muestran fallos nuevos
   (el detector de una sola sesión no ve manchas cian ni velos parciales); (d) pasan los tests.
   Si no gana: código revertido, parche en `local-data\patches\<nombre>.patch` y resultado
   documentado con sus runs.
6. Un solo juego a la vez. Vistas fijas ~6 min, caminando ~5 min: timeout de 600000 ms o en
   segundo plano. Si una sesión sale lenta entera, repetir la pareja y decirlo.
7. Compilar: `scripts\cargo.ps1 build --release` desde `src`. Tests:
   `scripts\cargo.ps1 test --release -p dsport` (línea base 137 pasan, 0 fallan, 5 ignorados) y
   `scripts\cargo.ps1 test --release -p native` (50 pasan). Si se mantiene un cambio por
   defecto, `target\release` debe coincidir con HEAD al terminar.
8. Medir (PowerShell, desde `src`):
   - Vistas fijas: `scripts\perf-run.ps1 -Label <x> -Save prueba -Route 1-1 -RouteViews
     -RouteShots -Silent -Env @{ DS_NATIVE_TEX_LESS = '1'; <variables> }`.
   - Caminando: `-Route 1-1 -RouteMinutes 4` en lugar de `-RouteViews -RouteShots`.
   - Línea temporal: `-RouteControl '2:native timeline 60','6:native timeline 60'` y
     `python scripts\timeline-stats.py local-data\runs\<run>`. El trabajo de GPU se lee en
     `gpu_busy_cal_ms` (incluye la copia del anillo), no en `gpu_busy_ms`.
   - Nsight Systems: `-Nsys '<retardo>:<duración>' -NsysCpu`, `python scripts\nsys-vk.py <run>`.
   - Nsight Graphics: `-Ngfx '<retardo_ms>:<fotogramas>[:noshader]'` (traza en
     `<run>\ngfx`, tablas en `<run>\ngfx\BASE\GPUTRACE_FRAME.xls`; Nsight cierra el juego al
     acabar). El perfilador de shaders (sin `:noshader`) necesita un límite de commit de al menos
     45 GB: comprobar antes `(Get-CimInstance Win32_OperatingSystem).TotalVirtualMemorySize / 1MB`
     (en GB). Si no llega, el PC no se ha reiniciado tras ampliar el archivo de paginación: hacer
     el resto de la tarea y avisar en el informe.
   - Trabajo real por vista: una sesión más sin límite de fps,
     `-PcSettings @{ Setting_PC_FrameRateLimit = '2' }`; leer p50/p90/p99 de las líneas
     `frames at 1-1 vNN` del log (los fotogramas caen en pasos de 4,17 ms del monitor de 240 Hz).
   - Cada sesión debe usar DLSS: si su log dice `DLSS chosen, DLSS did not start`, no vale. No
     cerrar nunca el juego a la fuerza en su primer minuto: el port marca entonces DLSS como roto
     (`local-data\dlss-left-out.txt`) y usa TAA en las siguientes sesiones.
9. El port borra las sesiones más antiguas a partir de 100: crear un archivo `KEEP` en cada
   carpeta de run citada en `resultados.md`.
10. Cada tarea termina con tests pasando, su sección al final de `docs/perf/resultados.md` (con
    runs y qué pareja da cada cifra), una entrada en `C:\dev\Regaliant\DECISIONES.md` por cada
    decisión de enfoque o de mantener/descartar, y un commit en inglés terminado en
    `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No editar `CLAUDE.md`.
11. Leer antes de empezar: `docs/perf/reanudar.md`, `docs/perf/metodologia-rediseno.md` y las
    secciones de 2026-12-17 de `docs/perf/resultados.md`.

## Review Focus

1. Datos viejos por la caché (tarea 3): reutilizar trabajo de un fotograma cuyo contenido de
   memoria cambió da objetos en sitios equivocados, parpadeos o texturas mal puestas. Lo esperado:
   imagen idéntica a la del control en cada pareja de capturas.
2. Cambios de escena y cargas: la caché y los registros reutilizados deben invalidarse al cargar
   la partida y al cambiar de vista (las 7 vistas de la ruta son 7 escenas distintas). Lo
   esperado: sin fallos en la primera captura tras cada cambio.
3. Tirones: la caché y la subida por diferencias no pueden añadir fotogramas de 40 ms o más
   (reconstrucciones caras en el fotograma que falla la caché). Lo esperado: ese recuento no sube.
4. Cuelgues de GPU o pérdida del dispositivo con cambios del traductor (tarea 5). Lo esperado:
   cero `VK_ERROR_DEVICE_LOST` en el log y sesiones que terminan normalmente.
5. Memoria: lo que se cachee no debe crecer sin límite. Lo esperado: memoria comprometida del
   juego estable a lo largo de una sesión caminando (líneas `native exec: memory` del log).

---

### Task 1: El ritmo con el límite de 60 (fotogramas de 3 y 4 vblanks)

**Indicador:** con el límite de 60, fotogramas de 3 o más vblanks (50 ms o más) por sesión, p99 y
1 % bajo por vista. Hoy (run 20261217-163144): 144 de 50 ms y 157 de 66-67 ms; p99 de 50-67 ms en
todas las vistas, cuando sin límite el p99 es de 21-42 ms. Meta: con límite, ningún fotograma más
largo que el máximo de la misma vista sin límite redondeado al vblank siguiente.

**Archivos:**
- Modificar: `crates/runtime/src/hle/libs/videoout.rs` (hilo `vblank`, ritmo de los flips),
  `crates/runtime/src/displayclock.rs` (reloj de pantalla), y si hace falta
  `crates/runtime/src/native_rt/present.rs` (cadena de presentación, FIFO de 3 imágenes) y
  `crates/runtime/src/gamestep.rs` (paso de juego, `tune pace_step`).

**Interfaces:**
- Produce: `DS_PACE_TRACE=1` (solo diagnóstico): una línea por flip durante las ventanas de la
  ruta con, en ms desde el arranque, la petición de flip del juego, el vblank que la toma, la
  entrega al presentador y el `vkQueuePresentKHR`, más el número de vblanks que ocupó.
- Produce: la variable del arreglo, `DS_PACE_FIX=1`, y su resultado en `resultados.md`.

- [x] **Paso 1:** añadir `DS_PACE_TRACE=1`, sin coste si no está puesta. Tests `-p dsport`.
- [x] **Paso 2:** una sesión de vistas con límite y `DS_PACE_TRACE=1`. Para cada fotograma de 50
  ms o más, en qué tramo se pierde el tiempo: el juego pide el flip tarde (trabajo), el flip
  espera más de un vblank del temporizador, o la presentación espera (FIFO lleno, el temporizador
  de 59,94 Hz frente al monitor a 239,99 Hz, el reloj de pantalla que no puede esperar los
  vblanks del monitor con estado 0xc01e0006 en pantalla completa exclusiva).
- [x] **Paso 3:** prototipo `DS_PACE_FIX=1` que quite la causa dominante (p. ej. tomar el vblank
  del presentador en lugar del temporizador propio, o no esperar un vblank más cuando el flip
  llega tarde dentro del mismo intervalo). Sin cambiar la velocidad del juego (`pace_step`).
- [x] **Paso 4:** restricción 5 con límite de 60, añadiendo a (a) el recuento de fotogramas de 3
  o más vblanks y el 1 % bajo; caminando, lo mismo. Capturas por parejas.

**Hecho cuando:** causa de los fotogramas de 3-4 vblanks medida, arreglo mantenido o revertido y
documentado; tests; commit.

> Resultado (fff41cc0): la causa no es el ritmo sino los drenajes de slabs con presión de VRAM.
> `DS_PACE_FIX=1` (repartir el drenaje) descartado; el slab con menos bytes de texturas en uso,
> por defecto (`DS_NATIVE_DRAIN_BY_USE=0` lo quita; `DS_PACE_FIX=0` se sigue aceptando).

### Task 2: Cuánto trabajo se repite entre fotogramas (decide la tarea 3)

**Indicador:** porcentaje del trabajo del recorrido y del lister que procesa órdenes idénticas a
las del fotograma anterior.

**Archivos:**
- Modificar: `crates/runtime/src/native_rt/shadow.rs` (diagnóstico junto a `stream_reuse`).
- Modificar (si hace falta medir el lister): `crates/runtime/src/native_rt/exec.rs`.

**Interfaces:**
- Produce: la variable `DS_NATIVE_CMD_REUSE=1` (solo diagnóstico) y una línea de log cada 600
  flips con este formato fijo, que la tarea 3 usará para comparar:
  `native shadow: reuse over the last 600 flips: chunks {a}/{b} ({p}%), dwords {c}/{d} ({q}%),
  commands same stream {e}/{f} ({r}%), same record {g}/{f} ({s}%), walk ms on same-stream
  chunks {h} of {i} ({t}%)`.
- Produce: la decisión escrita en `resultados.md`: "caché: sí" o "caché: no", con la regla de
  abajo.

- [x] **Paso 1:** sesión de vistas fijas con `DS_NATIVE_STREAM_REUSE=1` (el diagnóstico que ya
  existe) y anotar su línea `command chunks unchanged from the flip before` por vista.
- [x] **Paso 2:** añadir `DS_NATIVE_CMD_REUSE=1` en `shadow.rs`:
  - por fragmento encadenado, el tiempo de recorrido dedicado a fragmentos cuyo hash coincide
    con uno del flip anterior;
  - por draw y dispatch, si su registro de comando (los bytes que escribe `native::record`) es
    idéntico al del mismo comando en el flip anterior (clave: hash del fragmento más el índice
    del comando dentro de él).
  Sin coste cuando la variable no está puesta.
- [x] **Paso 3:** `scripts\cargo.ps1 test --release -p dsport` → 137/0/5.
- [x] **Paso 4:** sesión de vistas fijas y otra caminando con `DS_NATIVE_CMD_REUSE=1`; anotar
  las líneas por vista y caminando.
- [x] **Paso 5:** aplicar la regla y escribir la decisión:
  - "caché: sí" si en las dos rutas al menos el 50 % del tiempo del recorrido cae en fragmentos
    repetidos y al menos el 30 % de los registros son idénticos;
  - "caché: no" en otro caso, con las cifras.
- [x] **Paso 6:** sección en `resultados.md`, `DECISIONES.md` y commit.

**Hecho cuando:** las dos líneas medidas en vistas y caminando, la decisión escrita con la
regla, tests pasando, commit.

> Resultado (ce5d3bbf): "caché: no" (ningún fragmento se repite entre flips; registros iguales
> 35 % en vistas, 9 % caminando).

### Task 3: Caché del recorrido para fragmentos repetidos (o, con "caché: no", recorrido y lister a la vez)

**Indicador:** `p2_walk_ms`, CPU del recorrido y del lister por fotograma, y ms por fotograma.

**Archivos:**
- Modificar: `crates/runtime/src/native_rt/shadow.rs` (`walk`, `walk_list`, `State`).
- Modificar si hace falta: `crates/runtime/src/native_rt/exec.rs` (`Front`).

**Interfaces:**
- Consume: la decisión y la línea de la tarea 2.
- Produce: `DS_NATIVE_WALK_CACHE=1` y, por cada envío, el contador `walk cache: hits {n} misses
  {m}` en la línea de estado del recorrido; la tarea 4 lo usa para saber qué registros no
  cambiaron.

Rama "caché: sí" (no aplica: la tarea 2 dio "caché: no").
- [ ] **Paso 1:** diseño, en `resultados.md` antes de programar: la clave de la caché es (cola,
  hash del fragmento, hash del estado de registros a la entrada del fragmento); el valor, la
  lista `PreCmd` que produce el fragmento y el estado de registros a la salida. Los registros
  de comando se vuelven a escribir siempre que la memoria que leen haya cambiado (mapa de bits
  de páginas escritas del espejo); si no cambió, se reutilizan. Límite de memoria de la caché:
  256 MiB (al pasarlo se vacía entera); también se vacía entera al cargar partida.
  `DS_NATIVE_WALK_CACHE=check` calcula siempre las dos cosas (con y sin caché), compara la lista
  `PreCmd` y los bytes de cada registro, y escribe en el log cada diferencia: es la prueba de que
  la caché no devuelve datos viejos.
- [ ] **Paso 2:** test unitario en `shadow.rs` que compruebe que con la caché encendida la lista
  `PreCmd` de un fragmento repetido es igual a la recorrida sin caché, y que un cambio en el
  estado de registros a la entrada da un fallo de caché.
- [ ] **Paso 3:** implementar detrás de `DS_NATIVE_WALK_CACHE=1`; tests `-p dsport` y
  `-p native`.
- [ ] **Paso 4:** una sesión de vistas y otra caminando con `DS_NATIVE_WALK_CACHE=check`:
  cero diferencias en el log. Si hay alguna, corregir antes de medir fps.
- [ ] **Paso 5:** validar con la restricción 5 (`DS_NATIVE_WALK_CACHE=1`), comprobando además los
  puntos 1, 2, 3 y 5 del Review Focus.

Rama "caché: no":
- [x] **Paso 1:** aplicar a la vez el parche del recorrido del plan 1
  (`local-data\patches\plan1-paso1-recorrido.patch`, `DS_NATIVE_LEAN_DRAW`,
  `DS_NATIVE_WALK_SUMS`, `DS_NATIVE_WALK_PREFETCH`) y un recorte del lister (las reservas de
  memoria, ~10 % de su CPU: reutilizar los búferes por envío en vez de reservarlos), detrás de
  `DS_NATIVE_LIST_REUSE=1`.
- [x] **Paso 2:** tests y validación con la restricción 5.

**Hecho cuando:** prototipo medido, mantenido o revertido y documentado; tests pasando; commit.

> Resultado (12835f4c): recorrido -9,5 %, el fotograma no se acorta; descartado, parche en
> `local-data/patches`.

### Task 4: Menos datos por el PCIe: el anillo de registros

**Indicador:** MiB por fotograma copiados del anillo (línea de copias de la tarea 4 del plan 1,
`sub_lead_ms`) y `gpu_busy_cal_ms`.

**Archivos:**
- Modificar: `crates/native/src/exec.rs` (el anillo de registros y su copia).
- Modificar: `crates/runtime/src/native_rt/exec.rs` si los registros se marcan como sin cambios
  desde el front.

**Interfaces:**
- Consume: con "caché: sí", los registros reutilizados de la tarea 3 (`walk cache: hits`).
- Produce: `DS_NATIVE_RING_DELTA=1` y en la línea de copias `ring: copied {x} MiB, kept {y} MiB`.

- [x] **Paso 1:** medir de qué se compone el anillo por fotograma: bytes por tipo de registro
  (datos de usuario, cargas escalares resueltas, bloques de recursos, handles) y cuántos bytes
  son idénticos al fotograma anterior en la misma posición. Diagnóstico detrás de
  `DS_NATIVE_RING_CENSUS=1`.
- [x] **Paso 2:** con ese dato, prototipo `DS_NATIVE_RING_DELTA=1`: dejar en VRAM los registros
  que no cambiaron (Resizable BAR está activo, la CPU puede escribir en VRAM directamente) y
  copiar solo los que cambian. Test unitario de que el contenido final del anillo en GPU es igual
  con y sin delta para una secuencia de dos fotogramas con cambios parciales.
- [x] **Paso 3:** tests y validación con la restricción 5. Recordar que en el plan 1 quitar la
  copia no acortó el fotograma mientras el recorrido y el lister limitaban: si la tarea 3 no
  los acortó, documentar el resultado aunque los fps no se muevan y medir `gpu_busy_cal_ms`.

**Hecho cuando:** composición del anillo medida, prototipo medido, mantenido o revertido;
tests; commit.

> Resultado (c4e97518): ~30 % de lo copiado nunca se escribe; la copia por diferencias baja la
> GPU ~1,7 ms pero el fotograma sube 2,4-4,4 ms: descartada tras el cribado de dos parejas.

### Task 5: Por qué tardan los shaders: perfilador de Nsight Graphics

**Indicador:** ms de GPU por programa y motivo de las paradas (memoria, sincronización, cálculo).

**Archivos:**
- Crear: `scripts/ngfx-frame.py` (lee `<run>\ngfx\BASE\*.xls` y resume por rango y por métrica;
  las trazas y tablas se quedan en `local-data`).
- Modificar si hay mejora: `crates/rdna` (traductor) o `crates/native/src/compile*`.

**Interfaces:**
- Consume: `perf-run.ps1 -Ngfx` (commit 33b8979b).
- Produce: catálogo en `resultados.md` de los 10 rangos de GPU más caros con su motivo de parada
  dominante, incluidos los draws (2,74 ms) que el plan 1 no analizó.

- [x] **Paso 1:** comprobar el límite de commit (restricción 8). GPU Trace de 3 fotogramas en
  una vista media con `:noshader` y con el perfilador si el commit llega.
- [x] **Paso 2:** `scripts/ngfx-frame.py <run>`: por rango, ms y las métricas `sm__throughput`,
  `dram__throughput`, `lts__throughput`, `l1tex__throughput`, `sm__warps_active` y
  `pcie__write_bytes`. Explicar por qué el SM está al ~10-11 %.
- [x] **Paso 3:** con el perfilador de shaders, los 5 programas más caros: líneas calientes y
  motivo de parada. Comparar con lo que el plan 1 supuso (lockstep ~0,6 ms, cargas escalares
  repetidas por carril).
- [x] **Paso 4:** si un motivo es claro y corregible en el traductor, prototipo detrás de una
  variable `DS_*`, ms por programa, `gpu_busy_cal_ms` y restricción 5 (punto 4 del Review Focus).
  Si el remedio es el modelo de carriles sin lockstep, documentar la cota medida y dejarlo como
  tarea propia: no se hace dentro de esta.

**Hecho cuando:** catálogo con motivos documentado, cada prototipo medido y decidido; tests;
commit.

> Resultado (a2737bbe, 32f53177, c5414daa): catálogo con dos trazas DLSS; latencia de textura
> con baja ocupación; sin prototipo del traductor. Candidato nuevo: la guarda indirecta.

### Task 6: Tirones de las páginas retenidas en el recorrido

**Indicador:** fotogramas de 40 ms o más caminando, y fallos de página del hilo `native-walk`.

**Archivos:**
- Modificar: `crates/runtime/src/native_rt/exec.rs` (registro de cada fallo de página retenida:
  momento, hilo, página y espera).

**Interfaces:**
- Consume: `DS_NATIVE_HOLD_FRONT_PAGES` (por defecto, e1d2123f).
- Produce: línea de log por fallo `held page fault: t {ms} thread {name} page {addr} waited {ms}`
  (solo con `DS_NATIVE_HOLD_FAULT_LOG=1`).

- [x] **Paso 1:** añadir el registro y 2 sesiones caminando con él.
- [x] **Paso 2:** cruzar cada fallo del recorrido con los fotogramas de 40 ms o más
  (`perf-report.py`). Si al menos la mitad de los fallos del recorrido caen en un fotograma de
  40 ms o más, prototipo `DS_NATIVE_HOLD_SKIP_WALK=1`: no retener las páginas que el recorrido
  leyó en los últimos 60 fotogramas; restricción 5 con el recuento de tirones.
- [x] **Paso 3:** si no coinciden, documentarlo y cerrar la duda del plan 1.

**Hecho cuando:** cruce documentado, prototipo (si lo hubo) decidido; tests; commit.

> Resultado (018eee12): 5 de 24 fallos en fotogramas de 40 ms o más: sin prototipo.
