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
shaders. El runtime ya prepara etiquetas para él (`DS_NATIVE_LABELS=all`). Será útil cuando la
GPU sea el límite, y hoy no lo es.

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
