# Reanudar el trabajo de rendimiento

Estado al parar (2026-12-17, ~02:30). Rama `perf/herramientas` en `C:\dev\Regaliant\src`, sin
subir. Base: v0.2.3 de upstream fusionada; el proyecto sigue su propio camino.

## Antes de empezar

1. Abrir la app de Claude como administrador si hacen falta trazas de Nsight con muestreo de CPU
   (`whoami /groups` debe dar nivel alto).
2. `scripts\cargo.ps1 build --release` desde `src` si el código cambió; el binario coincide con el
   commit actual.
3. Leer `CLAUDE.md` (tareas), `docs/perf/metodologia-rediseno.md` (método) y el final de
   `docs/perf/resultados.md` (paso 1c, paso 2, walkcore).

## Dónde estamos

- 7 vistas: ~37-38 fps, ~49-50 % de fotogramas en un vblank (con el recorrido en núcleo propio,
  por defecto desde el commit f824424b). Caminando: ~42-43 fps, ~57-61 %.
- El fotograma (~24 ms en las vistas) = trabajo de GPU (~18,6 ms, pendiente 0,75) + huecos de la
  GPU (~6 ms: ~3,6 esperando al recorrido, ~2,3 entre envíos ya hechos).
  - Corrección (paso 4 y revisión final del plan, `resultados.md`): los ~2,3 ms "entre envíos ya
    hechos" son la copia del anillo de registros, GPU ocupada. `gpu_busy_ms` no la cuenta; con
    ella (`gpu_busy_cal_ms`) la GPU trabaja ~22 ms por fotograma en las vistas y está parada de
    verdad ~0,3 ms entre envíos ya hechos.
- La parada de ~13 ms está identificada (`resultados.md`): ~10 trabajos del juego esperan una
  etiqueta que la cola gráfica escribe al empezar cada fotograma, detrás del culling por GPU, y
  después leen en CPU las máscaras de culling para emitir los draws de la parte 2. Es una
  dependencia de datos del juego: no se puede dar por cumplida antes. Censo: `DS_VALUE_WAIT=1`.
- Pendientes por eslabón: recorrido ~0,47 (~10,8 ms por fotograma), lister ~0,37 (~12 ms),
  ejecutor ≤0,24, entrega al juego ~1,1-1,4. El coste de CPU de recorrido y lister está repartido.
- Descartado con medidas: LTO, PGO (aparcado), fines de envío gráficos sin recogida, etiqueta
  temprana, núcleo propio + juego fuera de él, y todo lo de `resultados.md`.

## Siguientes pasos posibles

- Decisiones del usuario: DLSS Rendimiento/Ultra Rendimiento (Ultra Rendimiento midió -2,9 ms
  por fotograma) y texturas reducidas de inicio en tarjetas de 8 GB.
- Plan de acción tras la parada: ver las tareas de `CLAUDE.md` (huecos de la GPU tras reanudar y
  trabajo de GPU que añade el port). Para desensamblar en local: `llvm-objdump` de
  `local-data\tools`; desplazamiento del archivo = dirección `eboot+` + 0x4000 (el 0xff50 de antes
  era de otra zona). Nada de eso va a Git.
- Acortar recorrido y lister (cota realista 1-2 ms): reservas de memoria del lister (~10 %).

## Cómo medir

- Vistas fijas (repetibles, ~6 min): `scripts\perf-run.ps1 -Label X -Save prueba -Route 1-1
  -RouteViews -RouteShots -Silent -Env @{ DS_NATIVE_TEX_LESS = '1' }`.
- Caminando: `-Route 1-1 -RouteMinutes 4` en lugar de `-RouteViews`.
- Comparar: `python scripts\perf-report.py <run A> <run B>`.
- Línea temporal: `-RouteControl '2:native timeline 60','6:native timeline 60',
  '10:native timeline 60'` y `python scripts\timeline-stats.py <run>` (GPU por fotograma y huecos
  por causa).
- Pendiente de un eslabón: `-RouteControl '1:native set slowlist 1'` (o `slowexec`, `slowwalk`)
  con `DS_NATIVE_SLOW_*_NS`; recorrido con `DS_NATIVE_WALK_DELAY_US`.
- Nsight: `-Nsys '<retardo>:<duración>' -NsysCpu`; con pilas, compilar `release-fp`
  (`CARGO_ENCODED_RUSTFLAGS=-Cforce-frame-pointers=yes`, `--target x86_64-pc-windows-msvc`,
  copiar a `target\release-fp`) y `-Profile release-fp -NsysBacktrace auto`; luego
  `python scripts\nsys-vk.py <run> --cpu --exe target\release-fp\dsport.exe --inclusive native-walk`.