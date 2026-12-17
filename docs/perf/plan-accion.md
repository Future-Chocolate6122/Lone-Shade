# Plan de acción hacia 60 fps tras identificar la parada (2026-12-17)

Contexto: Regaliant es un port no oficial a PC de Demon's Souls (PS5) en Rust. Ejecuta el código
x86-64 del juego de forma nativa, reimplementa las bibliotecas del sistema y tiene su propio
renderizador Vulkan ("native", modo alone). Objetivo: 60 fps estables (cada fotograma en un
vblank, 16,7 ms) sin fallos visuales ni cierres en Ryzen 7 5800X + RTX 5060 Ti 8 GB + 32 GB.

Estado medido (vistas fijas, sesión de control 20261216-234822; detalle en
`docs/perf/resultados.md`, secciones de 2026-12-16 y 2026-12-17):

- Fotograma ~24,4 ms = trabajo de GPU ~18,6 ms + GPU parada ~6,0 ms.
- La parada del juego de ~13 ms es una dependencia de datos del juego (lee en CPU las máscaras
  de culling de la GPU del mismo fotograma): no se puede adelantar. La GPU está ocupada durante
  ella.
- Cadena del port por envío: pre-walk (`native-prewalk`) → recorrido (`native-walk`,
  `Front`) → lister (`native-list`) → ejecutor (`native-exec`) → grabación (`native-record`) →
  envío (`native-submit`) → GPU (una cola Vulkan) → `native-guest` (entrega al juego).
- Pendientes (ms de fotograma por ms añadido): recorrido ~0,47, lister ~0,37, ejecutor ≤0,24,
  trabajo de GPU ~0,75. Coste de CPU del recorrido y del lister repartido, sin un punto caliente.

## Global Constraints

Obligatorias para cada tarea (reglas del usuario en `C:\dev\Regaliant\CLAUDE.md`):

1. Documentación y mensajes al usuario en español. Los comentarios de código siguen el estilo
   del repositorio (inglés, frases completas, con el run que justifica cada número).
2. Rama `perf/herramientas` en `C:\dev\Regaliant\src`. No subir nada a GitHub (`git push`
   prohibido). No borrar archivos ajenos ni instalar programas ni cambiar ajustes del sistema.
3. Nunca meter en Git archivos del juego ni nada derivado de él: código desensamblado o
   decompilado, volcados, shaders traducidos, logs, capturas. Todo eso se queda en `local-data`
   (ya ignorado). Las direcciones `eboot+0x...` y hashes FNV de bytes sí pueden citarse, como ya
   hace `titlefix.rs`.
4. No cambiar la calidad visual: DLSS sigue en Calidad, las texturas como estén. Cualquier cambio
   que altere la imagen queda fuera de este plan.
5. Todo prototipo va detrás de una variable `DS_*` desactivable. Solo pasa a ser el valor por
   defecto si: (a) gana más que el ruido en las vistas fijas (3 parejas de sesiones alternadas
   control/prueba; ruido de las vistas ±0,4 fps, unos ±0,3 ms de fotograma), (b) no empeora la
   ruta caminando (2 sesiones por lado), (c) las capturas no muestran fallos nuevos y (d) pasan
   los tests. Si no gana, se revierte el código y se documenta como descartado con sus runs.
6. Un solo juego a la vez: las mediciones son secuenciales. Una sesión de vistas fijas dura ~6
   min; caminando ~5 min. Usar timeout de 600000 ms en la herramienta, o lanzar en segundo plano.
7. Compilar: `scripts\cargo.ps1 build --release` desde `src` (PowerShell). Tests:
   `scripts\cargo.ps1 test --release -p dsport` (línea base: 137 pasan, 0 fallan, 5 ignorados).
8. Medir (PowerShell, desde `src`):
   - Vistas fijas: `scripts\perf-run.ps1 -Label <x> -Save prueba -Route 1-1 -RouteViews
     -RouteShots -Silent -Env @{ DS_NATIVE_TEX_LESS = '1'; <variables> }`.
   - Caminando: `-Route 1-1 -RouteMinutes 4` en lugar de `-RouteViews -RouteShots`.
   - Línea temporal: añadir `-RouteControl '2:native timeline 60','6:native timeline 60'` y
     analizar con `python scripts\timeline-stats.py local-data\runs\<run>` (indicadores
     `frame_ms`, `gpu_busy_ms`, `gpu_idle_ms`, `p2_walk_ms`, `p2_idle_in_walk_ms`,
     `idle_submitted_ms`...).
   - Comparar sesiones: `python scripts\perf-report.py <run A> <run B>` (fps, % en un vblank,
     capturas).
   - Nsight Systems (instalado; la app corre como administrador): `-Nsys '<retardo>:<duración>'
     -NsysCpu` y `python scripts\nsys-vk.py <run> --cpu`. Con pilas: compilar `release-fp` como
     dice `docs/perf/reanudar.md`.
9. Cada tarea termina con: tests pasando, la sección correspondiente añadida al final de
   `docs/perf/resultados.md` (resultados con números de run), una entrada en
   `C:\dev\Regaliant\DECISIONES.md` por cada decisión de enfoque o de mantener/descartar, y un
   commit (`git commit`, mensaje en inglés como los anteriores, terminado en la línea
   `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`). No editar `CLAUDE.md` (lo lleva
   el controlador).
10. Leer antes de empezar: `docs/perf/reanudar.md`, `docs/perf/metodologia-rediseno.md` y las
    secciones de 2026-12-17 al final de `docs/perf/resultados.md`.

## Tasks

### Task 1: Huecos de la GPU en la parte 2 (paso 1)

Indicador: `p2_idle_in_walk_ms` (hoy 3,7 ms por fotograma) y `frame_ms` en las vistas fijas.

Medido ya: en la parte 2 la GPU espera al rendimiento del recorrido (`Front`, hilo
`native-walk`) y del lister. `Front::draw_end_inner` es el 47 % del recorrido; su línea más cara
es `op_box` (colocar el `DrawOp` en su caja reciclada, ~14 % de la función; exec.rs ~13217),
seguida de las mediciones de tiempo por draw (`Instant::now`/`Tick::now`, ~5 %).

Hacer:
1. Prototipo A (barato): abaratar el coste por draw y por dispatch en `Front` sin cambiar lo que
   produce: p. ej. sacar a una caja aparte los campos fríos o de diagnóstico de `DrawOp`
   (`xdump`, `args_note`, `args_after`, `gpu`, `items`...) para que la orden que se copia sea
   pequeña, y evitar relojes por draw cuando no se usan. Medir con el perfil de Nsight con pilas
   o con `p2_walk_ms` que el recorrido baja.
2. Si A no basta (el recorrido baja menos de ~15 % o los huecos no bajan), prototipo B: mover más
   trabajo del recorrido al pre-walk (`native-prewalk`, poco cargado: ~14.000 muestras frente a
   ~79.000 del recorrido) o al lister/ejecutor si están menos cargados, sin cambiar el orden de
   las órdenes. Medir antes la carga de cada hilo.
3. Validar según la restricción 5 y decidir mantener o descartar cada prototipo.

Hecho cuando: cada prototipo intentado está medido (runs citados), mantenido por defecto o
revertido y documentado; tests pasando; commit.

### Task 2: Trabajo de GPU que añade el port (paso 2)

Indicador: `gpu_busy_ms` (hoy ~18,6 ms por fotograma) sin cambiar la imagen.

Medido antes (ver `resultados.md`): el port añade ~3,8 ms de GPU por fotograma: recogidas de
resultados al juego (gathers/write-backs, ~2,0 ms, dependen del volumen de páginas, no del
número), subidas a la GPU (~1,2 ms, en orden en el espejo), guarda (~0,6 ms).

Hacer:
1. Medir cada parte por fotograma con marcas de tiempo de GPU o Nsight (qué comandos Vulkan son
   recogidas, subidas, guarda) y confirmar los ms actuales.
2. Recogidas: averiguar qué rangos se recogen y cuáles lee de verdad el juego en CPU (etiquetas,
   máscaras y conteos del culling, `cullread.rs`, `alone_wb`, `wb_filter`); prototipo que deje
   de recoger lo que nadie lee, detrás de una variable. Comprobar con las capturas y con el
   detector de lecturas que no falta nada (paredes que faltan = fallo).
3. Subidas y guarda: si hay una forma segura de abaratarlas (juntar copias, evitar copias
   repetidas), prototipo y medida.
4. Validar según la restricción 5.

Hecho cuando: los ms de cada parte están medidos con runs, cada prototipo mantenido o
revertido y documentado; tests pasando; commit.

### Task 3: Coste de los shaders traducidos (paso 3)

Indicador: ms de GPU por programa (los más caros) y `gpu_busy_ms`.

Hacer:
1. Catalogar los programas más caros por ms de GPU en las vistas fijas (ya existe
   `DS_NATIVE_SPV_DUMP` con `.prog`; ver `resultados.md`, proyecto 4) y su peso en el
   fotograma.
2. Para los 5-10 más caros, comparar la traducción con el original: instrucciones, registros,
   ocupación, accesos a memoria, conversiones o emulaciones que el original no necesita (todo el
   análisis de shaders del juego se guarda en `local-data`, nunca en Git).
3. Donde la traducción pierda de forma clara y corregible en el traductor, prototipo detrás de
   una variable y medida de ms por programa y de `gpu_busy_ms`; las capturas deben ser iguales.
4. Validar según la restricción 5.

Hecho cuando: catálogo y comparación documentados, cada mejora intentada medida y mantenida o
revertida; tests pasando; commit.

### Task 4: Huecos entre envíos ya hechos (paso 4)

Indicador: `idle_submitted_ms` (hoy ~2,3 ms por fotograma: la GPU parada con trabajo ya enviado
a Vulkan).

Hacer:
1. Averiguar qué son esos huecos: con Nsight (trazas de Vulkan) y la línea temporal, ver si caen
   en fronteras de `vkQueueSubmit`, esperas de semáforos de línea temporal, barreras completas,
   cambios de pase de render o vaciados (drains), y cuánto pesa cada causa.
2. Prototipo que quite la causa principal (p. ej. juntar envíos, aflojar barreras o esperas
   innecesarias) detrás de una variable, y medida de `idle_submitted_ms` y `frame_ms`.
3. Validar según la restricción 5.

Hecho cuando: causas medidas y documentadas, cada prototipo mantenido o revertido; tests
pasando; commit.
