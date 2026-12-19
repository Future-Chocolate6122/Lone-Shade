# Herramientas de perfilado y análisis propuestas

No hay nada descargado ni instalado. Cada una se instala solo cuando la pidas, y antes te digo de
dónde viene y cuánto ocupa. El orden es el de utilidad para el problema actual: la RAM se agota y
la VRAM se sale del presupuesto, mientras que la potencia de la GPU no es el límite.

## Prioridad 1: medir bien

**PresentMon** (Intel, código abierto; consola y aplicación con gráfica).
Registra cada fotograma presentado mediante ETW, fuera del juego. Da los 1 % y 0,1 % exactos, que
el log solo aproxima con ventanas de 10 s y un histograma por vblanks, y los compara con los
contadores del propio runtime. Encaja con `perf-run.ps1`: se lanza a la vez y su CSV se guarda
en la carpeta del run. Necesita permisos de administrador o estar en el grupo "Performance Log
Users".

**Windows Performance Recorder / Analyzer (WPR/WPA)**, del Windows ADK. No estaba en tu lista y
la añado. Es la herramienta para el síntoma principal: 90.640 fallos de página/s y la RAM a
642 MiB. Enseña quién compromete memoria (VirtualAlloc por pila), los fallos de página duros
contra el archivo de paginación y la planificación de hilos durante un tirón. Las pilas de
dsport salen con nombres gracias a las tablas de líneas de release (`debug =
"line-tables-only"`).

**RAMMap y VMMap** (Sysinternals, pequeñas y sin instalación). También las añado yo. Una foto
del reparto de la memoria del proceso (privada, mapeada, montón) y de la del sistema (lista de
espera, archivos asignados) en el momento del hundimiento. Responden rápido a "¿qué son los
25,6 GB comprometidos?".

## Prioridad 2: CPU, GPU y estabilidad

**NVIDIA Nsight Systems.** Línea temporal de CPU y GPU: hilos, llamadas a Vulkan, colas de la
GPU, transferencias por PCIe y uso de memoria de la GPU. Sirve para los 57 tirones por "GPU
wait" (si la GPU iba atrasada o el hilo esperaba de más), para ver si la tarjeta saca memoria
del presupuesto por la PCIe 4.0 x8 y para el reparto de trabajo entre los hilos
`native-*`.

**Vulkan SDK** (LunarG). Trae la capa de validación (`VK_LAYER_KHRONOS_validation`), que el
renderizador nativo ya sabe activar con `DS_NATIVE_VALIDATION`, además de `vulkaninfo`,
`spirv-val` y `spirv-dis`. Sirve para los fallos visuales y las pérdidas de dispositivo, y para
validar el SPIR-V que genera `crates/rdna`. Con la validación activa el juego va mucho más lento:
solo para sesiones de diagnóstico.

**WinDbg** (Microsoft Store). Para los cierres: abrir volcados y ver la pila con los símbolos de
release (`dsport.pdb` en `target\release`). El runtime ya instala un manejador de excepciones y
Streamline escribe su propio minivolcado. WinDbg sirve para lo que no queda claro en el log.

**samply** (perfilador por muestreo de código abierto que se instala con Cargo). La
añado yo. Muestrea la CPU con ETW y abre el resultado en el navegador como gráfica de llama. Es
la forma más directa de ver dónde gasta CPU el código Rust (los hilos `native-prebuild`
consumían ~2 s de CPU por segundo al final del run). Instalarlo descarga crates de crates.io.

## Prioridad 3: fotogramas concretos y código del juego

**NVIDIA Nsight Graphics.** Captura y GPU Trace de un fotograma de Vulkan, con el perfilador de
shaders. El runtime ya prepara etiquetas para él (`DS_NATIVE_LABELS=all`). Instalado el
2026-12-17 (2026.4.1, del instalador firmado de NVIDIA). Desde `perf-run.ps1`:
`-Ngfx '<retardo_ms>:<fotogramas>[:noshader]'` lanza el juego con GPU Trace y deja la traza
(`.ngfx-gputrace`) y sus tablas exportadas (`BASE\GPUTRACE_FRAME.xls`: métricas de cada unidad
de la GPU, PCIe incluido) en la carpeta `ngfx` del run. Al acabar la traza, Nsight cierra el
juego. Lo que hizo falta para que funcione:
- La primera ejecución pregunta si se envían datos de uso a NVIDIA (se contestó que no, en
  Tools > Options se cambia); hasta contestarlo, la línea de comandos se queda esperando.
- `ngfx.exe` arranca en su propia carpeta y sin `--platform` (Qt la toma como el nombre de su
  propio complemento de plataforma y se cierra con 0xC0000409).
- El perfilador de shaders en tiempo real reserva un búfer de 4.000 MB: con los ~19 GB de commit
  del juego agotó el commit del PC (41 MiB libres) y el juego se paró (run 20261217-152054). Sin
  él (`:noshader`) la traza sale bien (run 20261217-152447, 144 MB). Para usarlo hace falta más
  commit: el archivo de paginación (pide al usuario).
- Los contadores de la GPU solo los lee un administrador: sin la app de Claude elevada, Nsight
  cierra el juego a los ~10 s con `GPU Performance Counters unavailable` (runs 20261217-230924 y
  -231101). La salida de `ngfx.exe` queda en `ngfx\ngfx-stdout.txt`.
- `-RouteOptions '<nombre>=<valor>[+<nombre>=<valor>],...'` (con `-RouteViews`): en cada vista,
  ventanas de 3 s con cada opción interna del juego y, antes, entre medias y después, con el valor
  del juego; con `-RouteShots`, una captura de cada una. `python scripts\options-ab.py <run>` da los
  ms por fotograma que quita o añade cada una. Las opciones que el port no trae se leen de la lista
  local que indique `DS_CONVAR_FILE` (`local-data\convars-extra.txt`, fuera de Git).
- `-RouteView <n> -RouteDwell <s>`: una sola vista durante `s` segundos, para que el arranque por
  tiempo de la traza caiga dentro.
- Con Nsight el juego arranca más lento y la vista 15 empezó entre 132 y 269 s: con
  `-RouteView 15 -RouteDwell 150`, un arranque de la traza a 250 s cayó dentro (plan 2, tarea 5).
- `:noshader` no apaga el perfilador de shaders en la 2026.4.1 (REPRO_INFO lo da por activo):
  sus muestras salen por el PCIe (~3,7 GB/s de TX) y encarecen lo que el port escribe en el
  anfitrión (recogidas).
- `python scripts\ngfx-frame.py <run> [--spv local-data\spv]`: el fotograma de la exportación y
  los rangos de la traza (por el servidor de consultas `ngfx-mcp.exe`): ms, métricas por unidad,
  motivos de parada y líneas calientes de los shaders (plan 2, tarea 5 en `resultados.md`).

**RenderDoc.** Captura de fotogramas para depurar fallos visuales: qué dibujo escribe qué píxel,
con qué texturas y con qué estado. Puede chocar con las capas de Streamline/DLSS, así que mejor
con TAA. Las capturas contienen texturas del juego y se quedan en `local-data`.

**Ghidra + JDK 21**, con `sce-ghidra` de `crates/sce-elf`. Desensamblar y decompilar el eboot
para entender código del juego que afecta al rendimiento: los "title fixes" que parchea el
runtime, el asignador de páginas (`PageAllocator`, 668 MiB en el espejo de VRAM) y
`texturePoolLowMemoryLimitMiBs`, que aparece en la línea de comandos del run. Todo lo que salga
(proyectos de Ghidra, código decompilado) se queda en `local-data` y nunca entra en Git.

## Qué no propongo

- Superluminal, VTune o uProf: solapan con WPA y samply, y además son de pago o pesados.
- Herramientas de overclock o de "optimización" del sistema: cambian el PC entre mediciones y
  estropean las comparaciones.
