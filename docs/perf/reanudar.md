# Reanudar el trabajo de rendimiento

Estado al pausar (2026-12-16, ~20:00). Rama `perf/herramientas` en `C:\dev\Regaliant\src`, sin
subir. Base: v0.2.3 de upstream fusionada; el proyecto sigue su propio camino.

## Antes de empezar

1. Abrir la app de Claude como administrador si hacen falta trazas de Nsight con muestreo de CPU
   o métricas de GPU (`whoami /groups` debe dar nivel alto).
2. `scripts\cargo.ps1 build --release` desde `src` si el código cambió; el binario de la pausa
   coincide con el commit actual.
3. Leer `CLAUDE.md` (tareas) y `docs/perf/metodologia-rediseno.md` (método).

## Dónde estamos

- Métrica objetivo: % de fotogramas en un vblank (16,7 ms). Hoy ~47 % en las 7 vistas fijas y
  ~60-65 % caminando; ~36-37 fps en vistas, ~40-41 caminando.
- El cuello medido: en cada fotograma el juego se para ~13 ms entre su primera y segunda parte,
  esperando que la GPU termine sus colas de cómputo pequeñas (0x20-0x48, casi siempre 0x48). De
  esos 13 ms: ~4,8 hasta que el ejecutor graba ese envío y ~8,8 hasta que la GPU lo termina,
  detrás del trabajo gráfico (`resultados.md`, paso 1b).
- Descartado con medidas: GPU saturada, coste por orden, barreras, recorrido del port, entrega
  GPU → juego (E4-E5), lecturas que el port hace esperar (E6a), la espera al lister por flip, las
  lanes del port tal como están, grabar primero el cómputo.

## Siguiente paso

Averiguar, sobre muchos fotogramas, en qué punto de la parte gráfica se escribe la etiqueta
`0x1041757e00` que esperan las colas de cómputo y cuánto trabajo gráfico hay grabado antes de
ella. Con eso:

- si la etiqueta se escribe al principio: el cómputo puede ir antes; ver por qué el orden de
  grabación no cambió con `DS_NATIVE_COMPUTE_FIRST` (recorrido, lister o grabador);
- si se escribe al final: la dependencia es real y el camino es acortar la parte gráfica previa
  (trabajo de GPU) o los 4,8 ms del port hasta grabar.

## Cómo medir

- Vistas fijas (repetibles, ~6 min): `scripts\perf-run.ps1 -Label X -Save prueba -Route 1-1
  -RouteViews -RouteShots -Silent -Env @{ DS_NATIVE_TEX_LESS = '1' }`.
- Caminando: `-Route 1-1 -RouteMinutes 4` en lugar de `-RouteViews`.
- Comparar: `python scripts\perf-report.py <run A> <run B>` (fps, % en un vblank, cadena, capturas).
- Línea temporal agregada: `-RouteControl '2:native timeline 60','6:native timeline 60',
  '10:native timeline 60'` y `python scripts\timeline-stats.py <run>`.
- Nsight: `-Nsys '<retardo>:<duración>'` (métricas de GPU como administrador; `-NsysCpu` para
  muestreo de CPU) y `python scripts\nsys-vk.py <run> [--cpu]`.
