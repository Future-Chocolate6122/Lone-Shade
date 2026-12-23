# Reanudar el trabajo de rendimiento

Estado al parar (2026-12-18, tras el plan 2 y su revisión final). Rama `perf/herramientas` en
`C:\dev\Regaliant\src`, sin subir. Base: v0.2.3 de upstream fusionada; el proyecto sigue su propio
camino.

**Actualización (2026-12-19):** proyecto de shaders (`plan-shaders.md`) en marcha, fases 0 y 1
cerradas: +2,4 fps en vistas y +3,0 caminando, los primeros de un cambio a bajo nivel. De la
fase 4: lecturas en grupos (iluminación directa −16,5 %) y, aparte de los shaders, el nivel suave
de presión de VRAM (`DS_NATIVE_DRAIN_SOFT_PCT`), que quita la mayoría de los tirones. Siguiente: lo
que queda de `b65ee39a31c6fa92` (`scripts/sass.py`), después la fase 2 (opciones del juego, decide
el usuario) y las subidas del port fuera del camino crítico. Para medir un cambio de shader: `DS_NATIVE_FORMS` con
`DS_NATIVE_FORM_ALT` y `DS_NATIVE_PROG_TIMER`, `scripts/prog-ab.py` y `scripts/glitch-check.py`.

**Actualización (2026-12-19, noche):** por defecto desde hoy: siesta de los hilos ociosos del juego
(`DS_JOB_NAP`), luz indirecta cada 2 fotogramas (`DS_GI_EVERY`), objetos lejanos a 780 líneas en el
recorte en GPU (`DS_FAR_LINES`) y el culling de índices del juego apagado (`DS_INDEX_CULL=1` lo
devuelve). El objetivo se mide con "fotogramas a 60 fps (<= 18,75 ms)"; "en un vblank" contaba hasta
25 ms. Caminando por 1-1: 60-67 % a 60 fps; 91-95 % en las zonas rápidas y 38-51 fps en las abiertas.
Vistas: v01 25, v02 20, v06 32, v08 15, v10 19, v13 16, v15 20 ms. En marcha: el arranque del fotograma
N+1 antes del DLSS y la interfaz del N, separando los búferes que comparten (cota 1,5-2,5 ms).

**Actualización (2026-12-20):** optimización aparcada por decisión del usuario. Frame Generation x2
funciona en 8 GB con texturas reducidas (`resultados.md`, "Frame Generation x2 en 8 GB"). La interfaz
del launcher se hace en otro chat: lo que condiciona su diseño está en `docs/launcher-fg.md`.

**Actualización (2026-12-23):** lo siguiente es la niebla de la pantalla de carga, `plan-niebla-carga.md` (sin empezar; su
última sección dice cómo retomarlo). La rama al día es `launcher/nuevo`, que contiene `perf/herramientas`. Reparto de
chats: el rendimiento y los fallos del juego, en el del entorno de desarrollo; el launcher, en el suyo. Los dos comparten
esta carpeta: no cambiar de rama ni compilar en uno mientras el otro trabaja, y mirar `git status` antes de empezar.

## Antes de empezar

1. `scripts\cargo.ps1 build --release` desde `src` si el código cambió; el binario coincide con el
   commit actual.
2. Leer `C:\dev\Regaliant\CLAUDE.md` (tareas), `docs/perf/metodologia-rediseno.md` (método),
   `docs/perf/plan-accion-2.md` (plan 2, con su resultado por tarea) y las secciones "Plan 2" del
   final de `docs/perf/resultados.md`.
3. Para los contadores de GPU de Nsight Graphics (GPU Trace) y la traza de Vulkan con muestreo de
   CPU de Nsight Systems, la app de Claude tiene que ir elevada: salir desde la bandeja y
   "Ejecutar como administrador" (`whoami /groups` debe dar nivel alto). El panel de NVIDIA de
   esta máquina no ofrece "permitir a todos los usuarios".

## Dónde estamos

- Vistas fijas: ~37-38 fps, ~25 ms por fotograma. GPU ~22 ms por fotograma (`gpu_busy_cal_ms`), de
  ellos ~5,3 ms que añade el port. Recorrido (`native-walk`) y lister ~11-12 ms cada uno, coste
  repartido; acelerar solo uno no acorta el fotograma (planes 1 y 2).
- Trabajo real sin el límite de 60: ~17-21 ms en 5 de las 7 vistas, ~29 y ~37 ms en v01 y v06.
- Los fotogramas de 3-4 vblanks con el límite de 60 no son el ritmo: son los drenajes de slabs con
  la VRAM sobre el 90 % del presupuesto (tarea 1 del plan 2).

## Valor por defecto nuevo: drenaje por uso

- Con presión de VRAM se drena el slab con menos bytes de texturas usadas en los últimos flips, y
  después el más vacío (fff41cc0; `Reg::evict_slabs`, `images::drain_key`).
- Se quita con `DS_NATIVE_DRAIN_BY_USE=0` (antes `DS_PACE_FIX=0`, que se sigue aceptando).
- Validado con `DS_NATIVE_TEX_LESS=1` (-1,4 a -2,8 ms por flip) y, en la revisión final, sin esa
  variable (texturas completas, como un usuario normal): -0,38 ms, 3+ vblanks 566 → 513, sin
  errores (-081510 / -080853, `resultados.md`, tarea 1). Sin `DS_NATIVE_TEX_LESS`, la VRAM llega a
  8,6-9,0 GB de 7,1 y DLSS cae a TAA a los 1-3 min (`eWarnOutOfVRAM`), con o sin la política.

## Plan 2, por tarea

| Tarea | Commit | Resultado |
| --- | --- | --- |
| 1, fotogramas de 3-4 vblanks | fff41cc0 | Causa: drenajes con presión. Drenaje por uso, por defecto (vistas -1,4 a -2,8 ms; 1 % bajo 15 a 29,8 fps). Repartir el drenaje, descartado |
| 2, trabajo repetido | ce5d3bbf | Ningún fragmento de órdenes se repite entre flips: "caché: no" |
| 3, recorrido y lister a la vez | 12835f4c | Recorrido -9,5 %, el fotograma no se acorta. Descartado |
| 4, anillo por PCIe | c4e97518 | ~30 % de la copia nunca se escribe. Copia por diferencias: GPU -1,7 ms, fotograma +2,4/+4,4 ms. Descartada |
| 5, shaders (Nsight Graphics) | a2737bbe, 32f53177, c5414daa | Catálogo con dos trazas DLSS: latencia de textura con baja ocupación. Sin prototipo del traductor |
| 6, tirones de páginas retenidas | 018eee12 | 5 de 24 fallos del recorrido en fotogramas de 40 ms o más. Sin prototipo |

Parches de lo descartado en `local-data/patches`: `pace-fix-1-spread-drain.patch` (tarea 1),
`plan2-tarea3-recorrido-y-lister.patch` (tarea 3) y `plan2-tarea4-anillo-delta.patch` (tarea 4;
hecho sobre 12835f4c, no aplica directamente sobre HEAD). Del plan 1: `plan1-paso1-recorrido.patch`,
`plan3-lane-guards.patch`, `plan4-anillo-alineado-y-asincrono.patch`.

## Diagnósticos y herramientas nuevos

- `DS_PACE_TRACE=1`: una línea por flip con su ritmo (entrega, vblank, presentación) y las rondas
  de memoria.
- `DS_NATIVE_CMD_REUSE=1`: cuánto se repite entre flips (fragmentos, registros).
- `DS_NATIVE_RING_CENSUS=1`: composición del anillo por tipo de palabra y lo igual al flip
  anterior.
- `DS_NATIVE_HOLD_FAULT_LOG=1` y `scripts/hold-faults.py`: fallos en páginas retenidas cruzados con
  los tirones.
- `scripts/ngfx-frame.py`: lee una traza de GPU Trace por rangos (`perf-run.ps1 -Ngfx`).
- `scripts/gprof-tail.py <run>...`: la cola del fotograma (tras la última espera de la GPU, antes
  y después de DLSS) y el arranque del siguiente hasta la etiqueta del culling, con los perfiles
  de GPU del port (`-RouteControl "<vista>:native gpuprofile"`, `DS_NATIVE_GPROF_FLIPS=4`).
- `DS_NATIVE_HAZARD_CENSUS=<flip>[:<n>]` o `-RouteControl "<vista>:native hazard"`, y
  `scripts/hazard-census.py <run>`: qué memoria lee y escribe cada orden; solapes entre la cola de
  un fotograma tras el TAA y el arranque del siguiente.
- `perf-run.ps1 -RouteView <n>` (con `-RouteViews`) y `-RouteDwell`: una sola vista, larga.

## Candidatos abiertos

- Juntar los dispatches de la guarda de argumentos indirectos (~640-800 dispatches de un grupo por
  fotograma): ~1,0-1,4 ms de GPU.
- Copiar del anillo solo los bytes escritos, sin comparar con el flip anterior: ~0,7 ms de GPU.
- Modelo de carriles sin lockstep: cota ~0,6 ms de GPU; riesgo de cuelgues de GPU.
- Quitar trabajo al lister (`Lister::draw`, `redo_tsharps`, `place`): las reservas son solo el
  6,7 %. Hay que acortar recorrido y lister a la vez.
- Lo que quite GPU cuenta para el objetivo de GPU (<= 14 ms); hoy no mueve los fps mientras la GPU
  espere al recorrido y al lister.

## Decisiones del usuario pendientes

(Resuelta el 2026-12-18: texturas reducidas por defecto hasta 10 GB, completas desde 12 GB,
por el tamaño físico de la VRAM, no por lo que quede libre: `TEX_AUTO_BELOW_MIB` = 11264. Desde entonces las mediciones sin `DS_NATIVE_TEX_LESS` ya van con
texturas reducidas en esta tarjeta.)

- DLSS Rendimiento o Ultra Rendimiento (Ultra Rendimiento midió -2,9 ms por fotograma).
- VRR del monitor (desactivado) y PresentMon.

## Cómo medir

- Vistas fijas (repetibles, ~6 min): `scripts\perf-run.ps1 -Label X -Save prueba -Route 1-1
  -RouteViews -RouteShots -Silent -Env @{ DS_NATIVE_TEX_LESS = '1' }`. Sin `DS_NATIVE_TEX_LESS`
  para ver lo que ve un usuario con texturas completas (más presión de VRAM).
- Caminando: `-Route 1-1 -RouteMinutes 4` en lugar de `-RouteViews -RouteShots`.
- Comparar: `python scripts\perf-report.py <control> <prueba>` (las capturas, siempre por parejas).
- Línea temporal: `-RouteControl '2:native timeline 60','6:native timeline 60'` y
  `python scripts\timeline-stats.py <run>` (`gpu_busy_cal_ms` incluye la copia del anillo).
- Nsight Systems: `-Nsys '<retardo>:<duración>' -NsysCpu`, `python scripts\nsys-vk.py <run>`.
- Nsight Graphics: `-Ngfx '<retardo_ms>:<fotogramas>'` y `python scripts\ngfx-frame.py <run>`
  (con la app elevada).
- Cada sesión debe arrancar DLSS; no cerrar nunca el juego a la fuerza en su primer minuto
  (`local-data\dlss-left-out.txt`). Crear `KEEP` en cada run citado.
