# Resultados de las mediciones

Cifras sacadas con `scripts\perf-report.py` de los runs de `local-data\runs`, que no están en Git.

## Línea base (2026-12-16)

Dos recorridos automáticos seguidos, iguales:

```powershell
scripts\perf-run.ps1 -Label base1 -Save prueba -Route 1-1 -RouteMinutes 8 -Silent
```

- Ajustes: 2560x1440 sin bordes, DLSS Calidad (1708x960), sin generación de fotogramas.
- PC al empezar: 25,6 GB de RAM libre y 653 MiB de VRAM ocupada por otros programas.

| | base1 (20261216-075612) | base2 (20261216-080746) |
| --- | --- | --- |
| Carga de 1-1 | 44 fps | 37 fps |
| Primeros tramos | 17,6 y 4,3 fps | 2,5 fps |
| Resto del recorrido | 28-40 fps, p99 50 ms | 2,5 fps en todos los tramos |
| VRAM en la fase estable | 7.181-7.309 de 7.082 MiB | 7.879 de 7.090 MiB |
| Slabs libres en esa fase | ~2.000 MiB | ~2.550 MiB |
| GPU ocupada | 88 % | 92 % (cada fotograma espera ~222 ms a la GPU) |
| DLSS | cae a los 205 s (eWarnOutOfVRAM) | cae a los 178 s (eWarnOutOfVRAM) |
| Texturas automáticas | se reducen | se reducen |
| Commit del proceso, pico | 25,6 GB | 25,6 GB |
| Final | cierre en el driver a los 655 s | cortado por tiempo tras 19 de 48 tramos |

Conclusiones:

- La línea base no es estable: el mismo recorrido acaba a ~33 fps o a 2,5 fps. Comparar medias
  entre sesiones no sirve hasta que esto se arregle. Por ahora se compara cuántos tramos se
  completan y cuánto se pasa la VRAM del presupuesto.
- Lo que separa los dos casos (inferido) es cuánto supera la VRAM al presupuesto: +100-230 MiB
  deja el juego a ~33 fps; +789 MiB lo deja a 2,5 fps con la GPU saturada, que es lo que pasa
  cuando trabaja con recursos desalojados a memoria de sistema por el PCIe x8.
- En los dos casos hay 2-2,5 GB libres dentro de los slabs de imágenes que no se devuelven. Sin
  ellos la VRAM estaría muy por debajo del presupuesto.
- Ni siquiera el mejor caso llega a 60 fps en 1-1 con DLSS Calidad: el objetivo exige más que
  arreglar la memoria.

### Cierre de base1

`FATAL ACCESS_VIOLATION` en el hilo `native-list`, dentro del driver de NVIDIA (`nvoglv64`), al
crear una textura nueva por `native::gpu::or_system` (`Exec::make_image_as` <-
`Reg::new_image`). Lectura de la dirección 0xf0: un puntero nulo dentro del driver.

El desensamblado del mismo binario (commit 76bb1294) sitúa el fallo en la primera llamada de
`or_system`. `or_system` empieza en 0x140D19E70, y la vuelta del fallo (+0x105, 0x140D19F75) sigue
a la primera `call rax` (0x140D19F73), que es `vkAllocateMemory` de una reserva dedicada de la
imagen en VRAM. Así que no es el reintento en memoria de sistema: el driver se cae al reservar
VRAM normal con el proceso por encima del presupuesto. `driver_call` solo cuenta las llamadas,
no las protege.

Ha pasado una vez en tres sesiones largas, así que no hay forma de comprobar un parche. Lo que lo
evita es lo mismo que el resto: no pasarse del presupuesto de VRAM.

## Memoria del proceso en el hundimiento

El censo del runtime (`mem-census`, cada 2 min) reparte el commit del proceso. En todas las
sesiones medidas la parte write-combined fuera del rango del juego es la VRAM usada más
0,5-1,3 GiB:

| Run | t | write-combined | VRAM usada | Diferencia |
| --- | --- | --- | --- | --- |
| 20261215-222029 | 120 s | 3,11 GiB | 2,66 GiB | +0,45 |
| 20261215-222029 | 241 s | 7,16 | 6,33 | +0,83 |
| 20261215-230757 | 120 s | 6,94 | 5,62 | +1,32 |
| 20261215-230757 | 241 s | 9,00 | 7,80 | +1,20 |
| 20261215-231908 | 120 s | 7,58 | 6,71 | +0,87 |

En el pico de ~25 GB comprometidos: ~13 GiB son del rango del juego (su propia memoria de PS5),
~8,7-9,3 GiB son write-combined y ~2,5 GiB son el resto del port. Con un límite de commit de
34,4 GB (31,9 de RAM + 2,5 de paginación), por eso el commit libre bajaba a 385 MiB.

### Qué es esa memoria write-combined (`DS_MEM_TOP=1`)

Runs 20261216-082614 y 20261216-083839. Son unas 600 reservas fuera del rango del juego,
muchas de exactamente 64 o 256 MiB, con protección 0x404 (write-combined de lectura y escritura)
y en direcciones por encima de 0x8010_0000_0000, donde mapea el driver. Las reservas propias del
port (búferes mapeados, bloques de páginas, importaciones) suman mucho menos y salen aparte en
la línea de memoria. Así que es memoria del driver de NVIDIA que acompaña a la memoria de vídeo.

`DS_MEM_TOP=1` ahora mide también cuánta está residente (`QueryWorkingSetEx`, página a página):

| t | Write-combined comprometida | Residente | Solo comprometida |
| --- | --- | --- | --- |
| 120 s | 7,25 GiB | 0,98 GiB | 6,27 GiB |
| 240 s | 9,11 GiB | 2,85 GiB | 6,26 GiB |
| 361 s | 9,11 GiB | 2,51 GiB | 6,60 GiB |

- Unos 6,3 GiB solo ocupan commit, no RAM. Son los que agotan el límite de commit (34,4 GB con
  2,5 GB de paginación). Un archivo de paginación más grande los cubriría sin gastar RAM.
- La parte residente (2,5-2,9 GiB) es del orden de lo que la VRAM se pasa del presupuesto
  (8.982 de 7.075 MiB en ese run): encaja con VRAM desalojada a memoria de sistema (inferido).

## Slabs de imágenes con huecos que no se devuelven

Código: `crates/native/src/exec/images.rs` (`ImageArena::place`, `give_back`) y la política de
presión en `crates/runtime/src/native_rt/exec.rs` (`slab_drain_first`, `Reg::evict_slabs`).

- Las imágenes de menos de 32 MiB van en slabs de 256 MiB. Un slab solo se libera cuando queda
  vacío del todo (`give_back`); un hueco dentro de un slab ocupado no devuelve VRAM.
- Bajo presión, con huecos de un slab o más, las rondas de desalojo no devuelven texturas
  (`drain_first`) y en su lugar vacían un solo slab cada vez, como mucho 64 MiB y 64 imágenes
  por ronda, y solo imágenes sin usar en los últimos 30 fotogramas.

Lo que pasó en base2 (20261216-080746), por las notas de slabs nuevos y las líneas de memoria:

| t | Slabs de VRAM | Huecos | Qué pasa |
| --- | --- | --- | --- |
| 180 s | 16 | ~300 MiB, uno en vaciado | la VRAM pasa el presupuesto (8.780 de 7.097 MiB) |
| 209 s | 17 | < 1,1 MiB en cada uno | todos llenos |
| ~240 s | 17 | 2.077 MiB | "Texture Detail's Automatic: Reduced": todas las texturas devueltas y rehechas sin su nivel superior |
| 241-903 s | 17 | 2.550 MiB | VRAM fija en 7.879 de ~7.060 MiB; un solo vaciado en todo ese tiempo |

Conclusión (inferida de los registros, sin el reparto por slab tras el cambio): la reducción
automática de texturas, que debería devolver VRAM, deja ~2,5 GB de huecos repartidos entre slabs
que conservan otras imágenes en uso. La VRAM no baja y, a 2,5 fps con todo lo visible en uso
dentro de 30 fotogramas, el vaciado se queda sin imágenes que mover. En base1 la VRAM quedó solo
+100-230 MiB por encima y el desalojo siguió girando: 6.572 texturas devueltas, 1.788 rehechas
antes de 60 fotogramas, 19,8 GB rehechos.

Para comprobarlo y arreglarlo:

1. Registrar el reparto por slab después del cambio de calidad de texturas (qué imágenes, y de
   qué tipo, mantienen ocupado cada slab).
2. Si son imágenes que escribe la GPU (render targets) mezcladas con texturas: separarlas en
   slabs propios, para que rehacer las texturas vacíe slabs enteros.
3. Alternativa: al rehacer todas las texturas, vaciar y liberar los slabs de texturas antes de
   colocar las nuevas.

## Pruebas de presión de VRAM (2026-12-16)

Mismo recorrido de 8 minutos en 1-1 que la línea base, una variable cada vez.

| | Línea base (2 runs) | `DS_NATIVE_TEX_LESS=1` (20261216-084814) | `DS_NATIVE_PRESSURE_VRAM_PCT=80` (20261216-091738) |
| --- | --- | --- | --- |
| Tramos completados | 19 de 48, y otro cerrado | 48 de 48 | 13 de 48 (cortado) |
| fps media | 29,7 / 10,3 | 41,6 | 12,2 |
| p99 por tramo, mediana | 50 / 400 ms | 33,8 ms | 67 ms |
| VRAM pico / presupuesto | 8.974 / 8.780 de ~7.080 MiB | 5.611 de 7.056 MiB | 8.740 de 7.075 MiB |
| Write-combined pico | 9,3 / 9,2 GiB | 6,1 GiB | 9,4 GiB |
| Commit del proceso, pico | 25,6 GB | 22,9 GB | 25,8 GB |
| DLSS | cae (205 s / 178 s) | no cae | cae (108 s) |
| Texturas | Full, luego Reduced a mitad | reducidas desde el arranque | Full, luego Reduced a mitad |

- Con las texturas reducidas desde el arranque el juego no se hunde: VRAM 1,5 GB bajo el
  presupuesto todo el recorrido y DLSS activo. Encaja con la causa de los slabs: lo que hunde es
  rehacer todas las texturas a mitad de partida, no solo cuánta VRAM piden.
- Desalojar antes (80 % en vez de 90 %) no cambia nada por sí solo.
- Aun así, 41,6 fps de media no llegan a 60: queda trabajo aparte de la memoria.
- Una sesión por variante: es un indicio fuerte, no una medida firme.

Nota: el primer intento de `PRESSURE_VRAM_PCT=80` (20261216-090143) heredó
`DS_NATIVE_TEX_LESS=1` por un fallo de `perf-run.ps1`, ya corregido; no cuenta.

## Quién retiene cada slab (`DS_NATIVE_IMAGE_CENSUS=1`, run 20261216-093602)

El censo de imágenes escribe ahora también una línea por slab: MiB de texturas, MiB de imágenes
que escribe la GPU y, de ellas, las fijas (las que `evict_slabs` no puede mover).

| Flip | Slabs | Vaciables | Ejemplo (texturas/GPU/fijas, MiB) |
| --- | --- | --- | --- |
| 4000 (98 s) | 12 | 3 | 1: 228/28/28, 5: 221/35/35, 7: 255/1/1 |
| 4800 (119 s) | 13 | 2 | 0: 207/10/10, 2: 137/65/65, 3: 21/221/221 |
| — (142 s) | — | — | Texture Detail's Automatic pasa a Reduced (VRAM 8.394 de 7.075 MiB) |
| 5200 (226 s) | 16 | 0 | 4: 19/2/2, 7: 11/1/1, 13: 15/2/2, 16: 11/245/245 |
| 6400 (717 s) | 16 | 0 | 4: 9/2/2, 7: 7/1/1, 11: 0/0/0, 12: 0/0/0 |

Confirmado: después de rehacer las texturas casi todos los slabs quedan con pocas texturas y unos
pocos MiB de imágenes de la GPU en uso, que impiden vaciarlos. Las imágenes que escribe la GPU
(render targets) se colocan en los mismos slabs que las texturas y los fijan. Arreglo propuesto:
slabs separados para las imágenes de la GPU, de modo que al rehacer las texturas sus slabs
queden vacíos y se liberen.

## Slabs separados para las imágenes de la GPU (2026-12-16)

`crates/native/src/exec/images.rs`: cada slab tiene una clase (texturas o imágenes de la GPU) y
`place` solo coloca una imagen en slabs de su clase. La clase la da el registro (`for_gpu`) al
crear la imagen. `DS_NATIVE_SLAB_CLASSES=0` vuelve a los slabs mezclados.

El primer intento (20261216-095322) no separaba nada: el registro crea todas las imágenes con
`make_texture`, y la clase salía de ahí. El segundo (20261216-101229) toma la clase de
`for_gpu`:

| | base1 / base2 | Slabs separados (20261216-101229) |
| --- | --- | --- |
| Slabs tras la reducción de texturas | 16-17, ninguno vaciable | texturas (4, 6: 255/0/0) y GPU (0, 2, 3, 5, 15, 16) aparte |
| VRAM tras la reducción | 7.181-7.309 / 7.879 de ~7.080 MiB | 6.050-6.434 de ~7.080 MiB |
| Huecos en los slabs | ~2.000 / ~2.550 MiB | ~840-1.130 MiB |
| fps desde 250 s | 33,9 / 2,5 | 33,1 |
| Tramos completados | 19 + cierre / 19 de 48 | 43 de 48 |
| DLSS | cae a los 205 / 178 s | cae a los 88 s |

- Tras la reducción de texturas la VRAM vuelve bajo el presupuesto y el juego no se queda en el
  modo de 2,5 fps. Es una sola sesión: indicio, no medida firme.
- No cambia el exceso de antes de la reducción (pico de 8.759 MiB a los ~130 s), que es cuando
  cae DLSS. DLSS no vuelve aunque la VRAM baje ("the title's TAA from now on").

## Qué limita los fps cuando la memoria ya no es el problema (2026-12-16)

Todos los runs con `DS_NATIVE_TEX_LESS=1` (VRAM holgada), recorrido automático en 1-1.

### La resolución no cambia los fps

| DLSS | Render | Run | fps desde 150 s | p99 mediano | GPU 3D (Windows) |
| --- | --- | --- | --- | --- | --- |
| Calidad | 1708x960 | 20261216-084814 | 41,6 | 33,8 ms | 81 % |
| Rendimiento | 1280x720 | 20261216-105119 | 39,2 | 66,5 ms | 77 % |
| Rendimiento Ultra | 853x480 | 20261216-105905 | 42,5 | 66,5 ms | 75 % |

Una sesión por modo; la variación entre sesiones es de unos ±3 fps. El límite no es trabajo de
GPU que crezca con los píxeles. Los fotogramas caen en la rejilla de 60 Hz (por ejemplo, 209 a
16,7 ms y 390 a 33,3 ms en 600): casi todos se pasan un poco de 16,7 ms.

### Ninguna etapa está saturada

Informe del ejecutor en la ventana "1-1 20" (27,6 ms de media por fotograma):

- walk 12,1 ms por fotograma (44,5 envíos del juego), lister ocupado 11,8 ms y parado 15,8,
  ejecutor ocupado 9,0 ms y parado 15,0; el ejecutor espera a la GPU 0,0 ms.
- CPU por hilo: unos 4,5 núcleos en total de 16; ejecutor ~40 %, list y walk ~30 %, los 13
  hilos de trabajo del juego ~19 % cada uno.
- La cola de flips del juego nunca pasa de 1: el juego no espera para presentar.

Perfil de GPU de dos fotogramas (`native gpuprofile`, run 20261216-104216): 24,7 de 62,4 ms con la
GPU esperando el siguiente command buffer; el resto, dispatches 17,7, draws 5,4, barreras 3,9
(1.163), reescalador 3,7, write-back gathers 3,2, subidas 2,6.

Perfil de los hilos del juego (`DS_PROFILE_GUEST=1`, run 20261216-111002): 2,78 núcleos, y el
53,9 % en `jobidle::take_hook`, es decir, trabajos que se cogen y se devuelven porque su
condición no se cumple todavía. Según `jobidle.rs`, parte de esas condiciones son etiquetas que
escribe la GPU; con y sin los hilos dormidos el ritmo medido allí fue el mismo (40,2 por
segundo).

### Conclusión

El techo de ~40 fps en 1-1 coincide con el que documentan los autores en `docs/known-issues.md`
("about 35 to 45 fps at 1440p" en los sitios más cargados) en un Ryzen 9 5900X con RTX 4090.
No depende de la GPU ni de la resolución. Lo más probable (inferido) es la latencia de la cadena
del port: el juego espera etiquetas de la GPU dentro del fotograma, y cada orden recorre en serie
walk, lister, ejecutor y GPU antes de que la etiqueta vuelva. Llegar a 60 exige acortar esa
cadena, que es trabajo de arquitectura del renderizador nativo.

Nota: con el límite de fps en "Uncapped" el juego se cerró en su propio código
(`ACCESS_VIOLATION` en eboot+0x8ae390, run 20261216-110656) al cargar el nivel. No se usa para
medir.

## La cadena del port está en el camino crítico (2026-12-16)

Latencia por fotograma desde que el juego entrega su último envío hasta que la GPU lo pasa (el
informe "the flips from the title's hand-over", en cada ventana con nombre), run 20261216-084814:
mediana de 13,0-17,6 ms. Por partes (medianas): walk 1,1-3,3 ms, ejecutor 3,3-4,1 ms, grabador e
hilo de envío hasta la GPU 3,9-5,6 ms, GPU y aviso al hilo `native-guest` 4,6-4,8 ms.

Prueba causal con `DS_NATIVE_GUEST_DELAY_US` (nuevo, diagnóstico): el hilo `native-guest` aplica
los efectos tarde cuando tuvo que esperar a la GPU.

| Run | Retardo | fps desde 150 s | Cadena, medianas por ventana |
| --- | --- | --- | --- |
| 20261216-112458 | 0 | 37,7 | 13,5-18,4 ms |
| 20261216-113306 | 5 ms | 29,7 | 16,3-20,1 ms |

Unos +3 ms de cadena cuestan unos +7 ms de fotograma: el juego espera dentro del fotograma
etiquetas que vuelven por la cadena. Acortarla da fps.

Descartado: liberar el búfer de pantalla del juego en cuanto su imagen está copiada, en vez de
cuando deja de mostrarse (efecto de triple búfer; el juego solo registra 2). Con dos flips en cola
dio 37,1 fps (20261216-114441) frente a 37,7: la espera de doble búfer no es el freno. Retirado.

## La segunda parte del fotograma espera a la GPU (2026-12-16)

`DS_NATIVE_SUBMIT_TIMELINE=9500` (run 20261216-120450): en los tres fotogramas registrados el
juego envía su primera parte en ~2,5 ms, se para 13-16 ms y entrega la segunda parte en bloque
0,2 ms después de que la GPU termine un envío concreto de la primera. Otros diagnósticos de ese
estudio, descartados como freno: el trabajador de grabación (`DS_NATIVE_EXEC_REC_WORKER=0`:
35,4 fps, run 20261216-115603). Origen de las barreras completas (`DS_NATIVE_BARRIER_SITES=1`,
run 20261216-121124): el juego 53 %, esperas 13 %, el port 31 %. Gathers
(`DS_NATIVE_WB_OWNERS=1`, run 20261216-121904): 3.148 páginas por fotograma, 1.611 de ellas en
zonas que lee el front-end del port. Hoja de ruta en `hoja-de-ruta.md`.

## Proyecto 2 (gathers más finos): cerrado sin cambios (2026-12-16)

El port ya retiene páginas fuera de los gathers (`native_rt::hold`, NATIVE-DESIGN 7l): unas 36.000
páginas retenidas en 1-1 (run 20261216-121904), 1,16 ms de GPU menos por fotograma según las notas
de los autores. Lo que sigue copiándose, 3.148 páginas por fotograma, por la primera regla que
impide retenerlas:

- 1.611 en un MiB que lee el front-end del port. No se pueden retener: el front-end no pasa por la
  protección de páginas y leería datos viejos sin aviso (`clear_watch_read`). Afinar a página
  (663 leídas de verdad, 949 no) arriesga fallos visuales silenciosos por ~0,6 ms de GPU.
- 1.120 fuera de los rangos aprendidos o aprendidas poco. Relajar el aprendizaje es seguro (el
  juego que toca una página retenida la libera por fallo), pero aprender en cada fotograma costaba
  ~0,45 ms de CPU del ejecutor según los autores; ganancia ~0,3-0,5 ms de GPU.
- ~400 necesarias (asignador no GPU, array del culling, sin armar).

Techo seguro: 1-2 % de fps, por debajo del ruido de medida. No se implementa. Lo grande que queda
en los gathers, lo que lee el front-end, es terreno del proyecto 1.

## Proyecto 1, paso 1: qué no mueve los fps (2026-12-16)

Recorridos de 4 minutos en 1-1 con texturas reducidas; fps desde 150 s:

| Variante | Run | fps |
| --- | --- | --- |
| Control | 20261216-123558 | 36,8 |
| Envío a la GPU cada 64 draws/dispatches (prototipo `DS_NATIVE_FLUSH_EVERY`) | 20261216-124410 | 36,8 |
| Envío cada 256 | 20261216-125225 | 37,9 |
| Sombras a 25 m (`Setting_PC_ShadowDistance = 3`) | 20261216-130108 | 38,5 |

- Trocear los envíos acorta la cadena del flip (mediana 13,7-14,9 ms frente a 14,4-17,6) pero no da
  fps: el juego espera a que la GPU ejecute todo lo que va delante de su etiqueta, no a que el
  trabajo le llegue. Prototipo retirado.
- Ni las sombras ni la resolución cambian los fps, y la GPU sigue al 73-78 % (Windows).
- Drains (la GPU vaciada para que el port lea lo que escribió): 20 en toda una sesión, no cuentan.

Hipótesis (inferida, sin confirmar): el tiempo de GPU es sobre todo coste fijo por orden, no trabajo
de shaders. Cada fotograma lleva ~4.400 dispatches, ~3.800 draws, 620 barreras completas y ~46
envíos. En el perfil de GPU muchos dispatches salen a 2-7 µs cada uno (`70a0b2657f6ae89e` 298 por
0,50 ms, `0000001000000001` 35 por 0,09 ms); a esa escala 4.400 dispatches ya son 9-13 ms. El perfil
propio del port añade una marca de tiempo por orden y no sirve para medir ese coste sin
distorsionarlo: hace falta Nsight Systems (trazas de GPU por orden con poco coste).

Si se confirma, el proyecto 1 tal como estaba planteado no es el cuello principal, y la palanca es
que la GPU procese menos órdenes: juntar más dispatches pequeños (las "runs" del port) y barreras
más ligeras (proyecto 3).

## El coste por orden, descartado (2026-12-16)

Nsight Systems no pudo trazar Vulkan: necesita registrar su capa en el registro del sistema, con
permiso de administrador (ver DECISIONES.md). La hipótesis se probó por otros medios.

**Banco de dispatches** (`dsport --dispatch-bench`, sin el juego, esta GPU): 256 dispatches de un
grupo de un kernel de ~10 µs.

| Caso | GPU | Por dispatch |
| --- | --- | --- |
| Seguidos, sin barreras | 62 µs | 0,2 µs |
| Con una barrera completa entre cada dos | 3.144 µs | 12,3 µs |
| Uno solo | | 10,1 µs |

Lanzar un dispatch casi no cuesta. Una barrera obliga a esperar al anterior y añade ~2 µs.

**Recorridos de 4 minutos en 1-1** (texturas reducidas; fps desde 150 s; control 36,8 y 37,1):

| Variante | Run | fps |
| --- | --- | --- |
| Sin las barreras del juego (`DS_NATIVE_DROP_TITLE_BARRIERS=1`, diagnóstico) | 20261216-142944 | 37,3 |
| `DS_NATIVE_LANES=1` sola (sin efecto: necesita la cola de cómputo) | 20261216-143938 | 37,1 |
| Lanes con todas las colas de cómputo (`+ DS_NATIVE_SHARE_COMPUTE=1`) | 20261216-144807 | 23,3, cortado |
| Lanes solo con la cola 0x50 (`DS_NATIVE_LANES_QUEUES=50`) | 20261216-145728 | 30,1, cortado |

- Sin las barreras del juego (52 % del total) las escrituras del CP dejan de compartirlas y piden
  cada una la suya: el total sube ~50 %. Ni la bajada de unas ni la subida de otras mueve los fps.
  Las barreras no limitan.
- Las lanes, tal como están, empeoran: cada cambio de cola es un envío y una espera entre colas.
- El perfil de GPU por programa (run 20261216-104216, `gpu-profile-10814.tsv`) no es una nube de
  órdenes pequeñas: los ~11,6 ms por fotograma del juego son shaders pesados. Los diez programas
  más caros suman ~4,4 ms por fotograma; los primeros son dispatches indirectos de la cola gráfica
  de 0,3-1,1 ms cada uno (`b65ee39a31c6fa92` 1,1 ms, `61c638df4c69edb5` 0,63) y de la cola 0x50
  (`cb83739fea041817` 0,66 ms, 10.260 grupos).

Conclusión: el tiempo de GPU es trabajo de shaders traducidos y la latencia de la cadena, no coste
fijo por orden ni barreras. La palanca de GPU que queda es la calidad de los shaders más caros
(proyecto 4); su perfil fino pide Nsight Graphics, aunque los programas de 0,3 ms o más se miden
bien con el perfil propio del port (una marca de tiempo por orden distorsiona poco a esa escala).

## Proyecto 4, paso 1: los programas más caros y su traducción (2026-12-16)

Perfil de GPU de un fotograma a mitad de 1-1 con el volcado de módulos
(`DS_NATIVE_SPV_DUMP=<dir>`, que ahora escribe también un `.prog` con el hash del programa y su
desensamblado; run 20261216-151307, 2.010 programas de cómputo volcados en `local-data\spv`).
Dispatches 8,75 ms, draws 2,72 ms. Los más caros:

| Programa | Cola | ms | Instrucciones | Palabras SPIR-V |
| --- | --- | --- | --- | --- |
| `b65ee39a31c6fa92` | gráfica, indirecto | 0,87 | 1.318 | 129.658 |
| `cb83739fea041817` | 0x50, 10.260 grupos | 0,64 | 3.122 | 160.547 |
| `61c638df4c69edb5` | gráfica, indirecto | 0,64 | 814 | 75.495 |
| `7761ec896045ec47` | 0x30, indirecto | 0,48 | 1.273 | 146.421 |
| `52d0f685f98e5777` | 0x48, 6.420 grupos | 0,39 | 875 | 86.710 |

La traducción da ~60-110 palabras de SPIR-V por instrucción, y ~4.000 fijas (un programa de 7
instrucciones ocupa 4.020).

Esta tarjeta (10de:2d04) toma los modos de traducción portables: los modos por carril se apagaron
en las RTX 50 porque con los drivers 621.24/621.35 el primer túnel salía negro (`gpu.rs`,
`lanes_seen_right`). Forzarlos (`DS_NATIVE_PORTABLE=0`, driver 617.42):

| Variante | Run | fps |
| --- | --- | --- |
| Modos por carril, primera sesión (compila todo de nuevo, parones de hasta 5 s) | 20261216-152210 | 34,9, cortado |
| Modos por carril, caché caliente | 20261216-153218 | 38,5 |
| Modos portables, con el volcado (referencia) | 20261216-151307 | 38,8 |

Sin ganancia: dentro del ruido de los controles (36,8-38,8). No se cambia.

## Qué queda después de todo esto (2026-12-16, revisado)

Ninguna prueba demuestra un único cuello. El ruido de medida es de ±2 fps, unos ±1,5 ms por
fotograma a 37 fps, así que cada "sin efecto" solo acota ese cambio a menos de ~1,5 ms.

- Medido: el fotograma es una cadena en serie. El juego envía la primera parte, espera a que la GPU
  la ejecute y entrega la segunda 0,2 ms después (run 20261216-120450). La GPU está ocupada ~18 ms
  por fotograma y parada ~6 ms (perfil por segmentos).
- Medido: retrasar la entrega al juego de los resultados de la GPU cuesta fps (+5 ms: de 37,7 a
  29,7). La entrega está en el camino crítico.
- Medido: menos trabajo de GPU ayuda poco. Con 4 veces menos píxeles, ~3 ms; las sombras, las
  barreras, los modos de traducción y las colas, menos de ~1,5 ms cada uno o nada.
- Medido: trocear los envíos acortó la parte de la cadena previa al envío en 1-3 ms sin ganar fps.
- Medido: el front-end casi nunca espera datos de la GPU (183 esperas frente a 18 millones de
  lecturas sin espera en el pre-walk; 20 drains por sesión). Esto debilita el proyecto 1 tal como
  se planteó.

Inferido: el tiempo de un fotograma es la suma en serie del trabajo de GPU (~18 ms) y de los
huecos en que la GPU espera al port (~6 ms). Ninguna mitad basta sola para llegar a 16,7 ms. Falta
medir de qué está hecho cada hueco, con una traza de Nsight Systems (pide registrar su capa de
Vulkan una vez con permiso de administrador).

## Traza de Nsight Systems: GPU ocupada ~82 %, huecos cortos esperando al port (2026-12-16)

Nsight Systems 2026.6.1 instalado; su capa de Vulkan se registró con una ejecución como
administrador. `perf-run.ps1 -Nsys 140:10` (run 20261216-160151, tramos 1-1 03 y 04, 31,5 fps
bajo la traza frente a ~35-36 sin ella; el tiempo de GPU de cada command buffer, ~100 por
fotograma) y `scripts/nsys-vk.py`:

| Medida | Valor |
| --- | --- |
| Fotograma (presents), mediana | 29,4 ms |
| GPU ocupada por fotograma, mediana | 25,7 ms (81,9 % del tiempo) |
| GPU parada esperando un envío del port | 4,5 ms por fotograma (mediana; media 5,7) |
| GPU parada con el trabajo ya enviado (semáforos) | ~0 |

Los huecos son muchos y cortos: ~10 por fotograma de 0,1-1 ms (1,1 s de los 1,8 s parados en
10 s). El hueco mayor de un fotograma tiene una mediana de 0,9 ms. La GPU vacía cada envío antes de
que llegue el siguiente. Las esperas largas (34 de más de 5 ms) son tirones.

Respuesta a "¿es la cadena el cuello?": no sola. La GPU trabaja ~4/5 del fotograma y espera al
port ~1/5. Aunque el port no dejara ningún hueco, el fotograma seguiría en el trabajo de GPU:
~25 ms bajo la traza, ~20 ms sin ella (perfil propio: ~18 ms), unos 48-50 fps. Para 60 fps hay que
quitar también trabajo de GPU, ~4-5 ms. Del lado del port caben unos 3,8 ms de GPU (gathers 2,0,
subidas 1,2, guarda 0,6) y los ~4,5 ms de huecos; del lado del juego, sus shaders (~11,7 ms) y
el reescalador (2,3 ms).

## Fase 0 con la v0.2.3 (2026-12-16)

**Upstream v0.2.3 fusionado** en `perf/herramientas` (sin conflictos; pruebas: 137 + 5 ignoradas y
50). Trae `cullZeroIndexIndirectCalls` apagado (los trabajos del juego dejan de esperar en cada
fotograma unos conteos de la GPU: una vuelta de la cadena menos) y el tramo "hasta el envío" de la
cadena pasa de ~5 ms a 0,1 ms. Ruta caminando, 4 min: 40,2 fps y 65 % de fotogramas en un vblank
(antes 37-39 fps y 47-50 %; run 20261216-162419).

**Ruta de vistas fijas** (`perf-run.ps1 -Route 1-1 -RouteViews`): la cámara libre en las posiciones
del guion de capturas del juego, 600 fotogramas y una captura por vista. Dos sesiones de las 18
vistas: 40,0 y 40,4 fps, 64,0 y 64,4 % en un vblank (runs 20261216-163201 y -164111); por vista,
±0,75 fps. Caminando, ±2 fps. Las vistas difieren mucho entre sí (v06 24 fps con 0 % en un vblank,
v08 48-49 fps con 88-92 %). Por defecto se toman 7 (01, 02, 06, 08, 10, 13, 15), ~6 min por sesión.

**Fallo de la niebla**: en la primera sesión de vistas, las capturas 06, 13 y 15 tienen manchas
verdes, cian y amarillas en la distancia (19-26 % de píxeles en 06 y 15); en la segunda, ninguna.
No cambia los fps (v06: 24,2 frente a 24,7). `perf-report.py` lo detecta en las capturas (píxeles
de tono verde-amarillo saturados; limpias 0,1-0,5 %, con fallo 5-26 %). Upstream lo da por conocido
en la 0.2.3.

**Techo con la GPU descargada** (DLSS Ultra Rendimiento, `-PcSettings`, run 20261216-165018) frente
a Calidad (run -164111), por vista:

| Vista | Calidad | Ultra Rendimiento | En un vblank |
| --- | --- | --- | --- |
| v01 | 31,3 | 35,4 | 4 → 36 % |
| v02 | 39,2 | 45,9 | 51 → 74 % |
| v06 | 24,7 | 27,4 | 0 → 1 % |
| v08 | 49,4 | 55,1 | 92 → 94 % |
| v10 | 40,3 | 50,6 | 71 → 82 % |
| v13 | 45,9 | 54,3 | 87 → 90 % |
| v15 | 37,8 | 38,8 | 42 → 63 % |

Con la 0.2.3 los píxeles sí pesan (+1 a +10 fps), pero en las vistas lentas (v06, v15, v01) la GPU
descargada apenas cambia nada: su límite está en otra parte.

**Quién llega tarde en los huecos de la GPU** (Nsight como administrador, muestreo de CPU y cambios
de contexto, vista 06, run 20261216-165457, `nsys-vk.py --cpu`; el muestreo frena el juego de 24,7 a
19,7 fps y exagera la parte de CPU). La GPU está parada el 40 % esperando un envío; mientras, el
hilo `native-walk` trabaja el 89 % de ese tiempo (61 % de media), los dos `native-records` el
100 %, `native-list` el 52 % y el ejecutor solo el 35 %. El juego ya ha enviado sus comandos: llega
tarde el front-end del port, que los recorre en un solo hilo. Funciones del recorrido:
`Front::draw_end_inner` 26 %, `Front::take` 20 %, `shadow::list_stage` 9 %; de los hilos de
registros: `record::Writer::write_all` 14 %, `shadow::read` 12 %, `pre_record_rec` 10 %,
`take_runs_of` 9 %.

Inferido entonces: la fase 1 empezaría por el front-end. La prueba causal lo descarta (abajo).

## Fase 1a: retrasar el recorrido no cambia los fps (2026-12-16)

> Corregido abajo (paso 1c): la prueba no tenía fuerza; con 200 µs por envío el recorrido sí
> mueve los fps (pendiente ~0,47).

`DS_NATIVE_WALK_DELAY_US=50` (diagnóstico nuevo: el hilo `native-walk` espera activamente 50 µs antes
de cada envío, ~2 ms más por fotograma): 7 vistas, runs 20261216-170509 (control) y -170940.

| Vista | Control | Retraso | En un vblank |
| --- | --- | --- | --- |
| v01 | 30,8 | 30,9 | 16 / 13 % |
| v02 | 38,4 | 37,7 | 51 / 50 % |
| v06 | 24,6 | 24,4 | 0 / 0 % |
| v08 | 48,7 | 48,7 | 81 / 82 % |
| v10 | 41,2 | 39,8 | 60 / 58 % |
| v13 | 42,3 | 44,1 | 69 / 71 % |
| v15 | 38,0 | 37,2 | 47 / 47 % |

Sin cambio fuera del ruido (±0,75 fps por vista). El recorrido no marca los fps en estas vistas: la
traza con muestreo de CPU exageraba su peso (frena la CPU un 20 %).

Lo que sí distingue a las vistas lentas: los draws. v06 lleva 18.880 draws por fotograma (6.137 unidos
al anterior), v10 unos 5.600. v06 es la que menos gana con menos píxeles (+2,7 fps). Hipótesis
(inferida): coste fijo de la GPU por draw (cambios de estado, pipelines); el banco de dispatches no
lo cubría. Se comprueba con las métricas de GPU de Nsight (actividad de los SM frente a GPU ocupada).

**Métricas de GPU** (Nsight como administrador, sin muestreo de CPU, run 20261216-171455; medias por
vista):

| Métrica | v06 (22 fps) | v08 (42 fps) | v10 (35 fps) |
| --- | --- | --- | --- |
| Motor gráfico activo | 58 % | 74 % | 73 % |
| SM activos | 48 % | 59 % | 59 % |
| Emisión de instrucciones de los SM | 17 % | 24 % | 22 % |
| Lectura de VRAM | 5 % | 7 % | 6 % |

La GPU no se satura en ninguna vista (emite instrucciones menos de un 25 % del tiempo, usa un 5-7 %
del ancho de banda) y en la vista más lenta está más parada. Tampoco el coste por draw: la v06 no
ocupa más la GPU. Ningún hilo del port está al 100 % (el recorrido, 61 %). Inferido: el fotograma es
una cadena de esperas entre los trabajos del juego, el port y la GPU, ninguno saturado.

**Retrasar 2 ms la entrega de resultados de la GPU al juego** (`DS_NATIVE_GUEST_DELAY_US=2000`, run
20261216-172114, frente a -170509): v02, v08, v10 y v15 tardan 2,2-2,8 ms más por fotograma (v08 de
48,7 a 42,9 fps; en un vblank del 46 % al 37 % en la sesión); v13 0,9 ms; v01 y v06, nada. En las
vistas medias y rápidas esa vuelta marca el ritmo, ~1 vez por fotograma. En las pesadas no, y
ningún hilo está saturado en v06 (el recorrido 61 %, los del juego 16-25 %; traza -165457): allí el
fotograma es una cadena de esperas sin un eslabón dominante.

Siguiente palanca: menos vueltas de GPU a juego por fotograma. Upstream ganó un 9 % apagando una
(`cullZeroIndexIndirectCalls`). Hay que catalogar qué esperas hace el juego por fotograma, de qué
sistema son y si una opción del juego las evita.

## Fase 1c: el culling de índices en la GPU, apagado (+5 %) (2026-12-16)

El juego lee sin esperas resultados que su GPU calcula dentro del fotograma (`cullread.rs`): los
conteos del culling de índices (quitados por upstream con `cullZeroIndexIndirectCalls`) y las máscaras
del frustum culling, que el port hace esperar. Se buscaron opciones del juego de culling y cómputo
asíncrono en su ejecutable: el nombre y la `lea` que lo carga, seguida de la llamada al constructor
de `ConVar` (herramienta local en `local-data\tools\convar_find.py`; reproduce las direcciones de las
opciones que upstream ya tenía). `DS_CONVARS=nombre=valor` las fija para una sesión.

Valores del juego: `doIndexBufferCulling` sí, `doSunShadowIndexBufferCulling` no,
`forceUseLastIndexBufferCullingResults` no, `threadedCulling`, `groupCulling`,
`r_EnableOptimizedFrustumCulling` y las oclusiones sí.

7 vistas, fps medios (en un vblank):

| Variante | Run | fps | Vistas mejor que el control |
| --- | --- | --- | --- |
| Control | 20261216-170509 | 36,1 (46 %) | |
| `doIndexBufferCulling=0` | -173152 | 37,9 (51 %) | 7 de 7 |
| `doIndexBufferCulling=0`, repetición | (siguiente) | 37,9 (50 %) | 6 de 7 |
| `forceUseLastIndexBufferCullingResults=1` | | 36,7 (48 %) | |
| `doIndexBufferCulling=0`, `groupCulling=0` | | 37,6 (51 %) | |

Las capturas de las 7 vistas difieren un 0,0-0,3 % de los píxeles, como dos sesiones iguales: el
culling solo quita triángulos que no se ven. Una tercera sesión con el cambio por defecto: 38,0 fps
(51 %). Sin el cómputo asíncrono de teselación, agua y viento: 37,6, sin cambio (el juego ya los trae
apagados).

Pero caminando (con personajes y combate) no gana: con el culling del juego 40,2 y 41,8 fps (65 y
61 % en un vblank; runs -162419, -180851), sin él 40,2 y 40,8 (58 y 60 %; -175635, -181602). Las vistas
son tomas lejanas sin personajes; cerca del jugador el culling quita muchos triángulos de mallas
densas. No se deja apagado por defecto (DECISIONES.md); queda como opción con `DS_CONVARS`.

Lección de método: las vistas fijas dan sesiones repetibles (±0,4 fps), pero no representan el
juego. Una mejora debe verse en las dos rutas.

## Rediseño, paso 1: el mapa de la cadena, primeros eslabones (2026-12-16)

Metodología en `metodologia-rediseno.md`.

- **E4, de la GPU a `native-guest`** (traza de Nsight -171455: el fin del último trabajo de la GPU
  frente al retorno de cada espera de `native-guest` que bloqueó): mediana 39 µs, p90 56, p99 98;
  ~45 esperas por fotograma. Despreciable.
- **E5, los efectos de `native-guest`**: 0,1-0,3 ms por fotograma (informe de la cadena).
- **E6a, lecturas de resultados de la GPU que el port hace esperar** (`DS_NATIVE_CHAIN_MAP=1`, nuevo,
  run -184255): máscaras del frustum 125-317 lecturas por fotograma, 0,01-0,05 de ellas esperan,
  0,00 ms; máscaras de calcomanías 20-80, ninguna espera; readbacks 4, ninguna; conteos del culling
  0 (upstream los quitó). Descartado.
- **Línea temporal de un fotograma de v10** (`DS_NATIVE_SUBMIT_TIMELINE=8050`, run -184916): el juego
  entrega la primera parte en 2,5 ms, se para 14,3 ms y entrega la segunda 0,13 ms después de que la
  GPU termine la última cola de la primera parte (0x48). En ese fotograma el ejecutor tardó 9,7 ms
  (un `Op::End` de 8,9 ms) con un envío del fotograma anterior antes de grabar la primera parte.
- **La espera del ejecutor al lister en cada flip** (`self.k.sync()` para copiar sus contadores):
  quitarla no cambia los fps (vistas 36,2 frente a 36,5 con la espera, runs -185731 y -190210;
  caminando 41,1, run -190625). En la partida esa espera es de 0,4-2 ms por fotograma; los ~10 ms
  que motivaron la prueba eran líneas del arranque. Revertido.

Lección de método: el mapa se hace con estadísticas de muchos fotogramas, no con un fotograma o una
línea suelta. Siguiente: la línea temporal agregada sobre ~100 fotogramas (`native timeline <n>`):
cuánto se para el juego entre partes, qué cola de la GPU termina justo antes de que siga, y qué
hacía el ejecutor mientras.

## Rediseño, paso 1b: la parada del juego entre las dos partes del fotograma (2026-12-16)

`scripts/timeline-stats.py` sobre la línea temporal de 60 fotogramas en v02, v06 y v10
(`-RouteControl '2:native timeline 60',...`; run 20261216-192725), 177 fotogramas, medianas:

| Medida | ms |
| --- | --- |
| Fotograma | 24,3 (p90 42,0) |
| El juego parado entre la primera y la segunda parte | 13,1 (p90 20,7) |
| Desde la entrega del envío que espera hasta que el ejecutor lo graba | 4,8 |
| Desde que se graba hasta que la GPU lo termina | 8,8 |
| De su fin en la GPU a que el juego sigue | 0,2 |

En 145 de 177 fotogramas el juego sigue tras el fin de un envío de la cola 0x48 (19 palabras en la
primera parte). Las colas de cómputo 0x20-0x48 solo esperan una etiqueta que escribe la parte
gráfica del mismo fotograma (`0x1041757e00`, un contador); en la GPU terminan detrás de varios
envíos gráficos, porque el port lo graba todo en una cola de Vulkan en el orden de entrega.

Dos prototipos para que ese cómputo termine antes, sin éxito:

| Variante | Run | fps (7 vistas) | Parada | Grabado → fin en GPU |
| --- | --- | --- | --- | --- |
| Control (con la línea temporal) | -192725 | 36,5 | 13,1 | 8,8 |
| Lanes con 0x20-0x48 en una cola de cómputo (`DS_NATIVE_LANES_QUEUES=20,28,30,38,40,48`) | -193314 | 4,0 | 147,6 | 139,7 |
| Cómputo grabado primero (`DS_NATIVE_COMPUTE_FIRST`, revertido) | -195118 | 34,3 | 13,3 | 8,8 |

- Las lanes del port retrasan ~140 ms el fin de los envíos de la segunda cola: su fin solo se
  anuncia cuando la primera cola alcanza un punto que lo engloba (`flush`, `submit_join`).
- Grabar primero el cómputo no cambia cuándo termina: la etiqueta que espera se escribe tarde en
  la parte gráfica, o el orden lo fija antes el recorrido o el lister. Sin verificar cuál.

## Compilación optimizada (`release-lto`) frente a `release` (2026-12-16)

El autor medía y publicaba con `release-lto` (LTO completo, un codegen unit) y PGO encima;
nosotros medíamos con `release`. Ocho sesiones alternadas (`release`, `release-lto`, ...),
`DS_NATIVE_TEX_LESS=1`, partida `prueba`:

| Ruta | Pareja | `release` fps (frametimes) | `release-lto` | % en un vblank (rel / lto) |
| --- | --- | --- | --- | --- |
| 7 vistas | 1 (-225633 / -230333) | 37,4 | 36,9 | 49,5 / 48,9 |
| 7 vistas | 2 (-230751 / -231223) | 37,4 | 36,8 | 48,3 / 49,2 |
| Caminando 4 min | 1 (-231644 / -232356) | 41,8 | 41,3 | 59,1 / 58,5 |
| Caminando 4 min | 2 (-233112 / -233828) | 41,2 | 40,6 | 59,1 / 58,3 |

`release-lto` no gana; caminando pierde ~0,5 fps en las dos parejas. La cadena (12,6-12,9 ms) y la
GPU hasta el juego (7,2-7,4 ms) no cambian. Hacer más rápido el código del port en la CPU no mueve
los fps: confirma que el límite es la espera en serie dentro del fotograma, no el cálculo del
port. Por lo mismo el PGO, que también acelera el código de la CPU, se aparca sin probar. La
compilación de medición sigue siendo `release`.

## Paso 1c: el juego espera a que la GPU termine el fotograma anterior (2026-12-16)

`DS_NATIVE_LABEL_WATCH=1041757e00` con la línea temporal (run 20261216-234822, 7 vistas; las
líneas de la etiqueta llevan ahora el trabajo hecho por el ejecutor, `scripts/label-pos.py`):

- En 88 de 88 fotogramas la etiqueta (un contador de fotogramas) es lo último de la parte gráfica:
  ningún dibujo ni dispatch va detrás antes del flip. Las colas de cómputo 0x20-0x50 del fotograma
  siguiente esperan ese valor. La parada de ~13 ms del juego es esperar a que la GPU termine el
  fotograma anterior entero (`r_ForceGpuWaitForPrevFrame` ya está apagado: es el diseño del juego).
- El cómputo no puede ir antes: la dependencia es real. Los 4,8 ms "hasta que se graba" del
  paso 1b no están en el camino crítico (la GPU sigue ocupada con el fotograma anterior).

`timeline-stats.py` ahora mide la GPU por fotograma con sus spans (alineados por ventana: los dos
relojes derivan ~4 ms entre ventanas) y reparte cada hueco por causa. Medianas, 177 fotogramas:

| Medida | ms |
| --- | --- |
| GPU ocupada por fotograma | 18,6 |
| GPU parada por fotograma | 6,0 |
| ... durante la parada del juego | 0,6 |
| ... después de que el juego sigue | 4,4 |
| Hueco con el trabajo ya entregado por el juego y aún no enviado por el port | 3,6 |
| Hueco con el trabajo ya enviado a la GPU (arranque y entre envíos) | 2,3 |
| Hueco porque el juego no había entregado nada | 0,0 |

Los envíos que la GPU espera pasan ~4,9 ms (mediana) en la cola del recorrido aunque recorrerlos
cuesta 0,03 ms: el hilo `native-walk` trabaja ~10,8 ms por fotograma (gráficos 12,9 ms de media,
43 envíos) y el juego le entrega la segunda parte de golpe.

### Corrección de la fase 1a: el recorrido sí está en el camino crítico

La prueba de la fase 1a (50 µs por envío) no tenía fuerza: solo una parte de ese retraso cae en
el camino crítico, ~1 ms por fotograma, por debajo del ruido. Con 200 µs por envío (~8,6 ms más
de recorrido por fotograma, run 20261216-235900, frente a -234822):

| | Control | Recorrido +200 µs |
| --- | --- | --- |
| fps (frametimes) | 36,6 | 32,5 |
| En un vblank | 48,2 % | 31,7 % |
| Fotograma (mediana) | 24,4 ms | 28,4 ms |
| GPU ocupada | 18,6 ms | 18,7 ms |
| Hueco atribuido al port | 3,6 ms | 6,8 ms |

Pendiente ~0,47 ms de fotograma por ms de recorrido. Cota: con el recorrido a la mitad (~5,4 ms
menos) el fotograma bajaría ~2,5 ms (24,4 a ~21,9); sin huecos del port, al tiempo de GPU (18,6 ms,
~54 fps). Para 60 fps hacen falta las dos cosas: un recorrido más corto y menos trabajo de GPU.

### Más detalle del fotograma y un prototipo descartado (2026-12-17)

- **Cota de la GPU**: con DLSS Ultra Rendimiento, solo para medir (run 20261217-001112), la GPU
  trabaja 14,8 ms por fotograma en vez de 18,6 y el fotograma baja de 24,4 a 21,5 ms (pendiente
  0,75). Los huecos de la GPU siguen en ~6,6 ms. El trabajo de GPU y los huecos se suman.
- **Forma de la segunda parte** (medianas): el juego entrega sus envíos en 7,7 ms desde que
  sigue; el recorrido termina el último 2,4 ms después; la GPU sigue 14,7 ms más. Los huecos de la
  GPU caen en mitad de la segunda parte (~3,4 ms) y tras el último recorrido (~1,4 ms).
- **El juego espera a la GPU también dentro de la segunda parte**: pausas que terminan justo
  cuando la GPU entrega la escritura de una etiqueta al acabar un envío gráfico, ~1,5 ms por
  fotograma (3,8 ms con el recorrido retrasado). Son etiquetas del juego en direcciones distintas
  cada fotograma: cada vuelta paga la cola del recorrido, el ejecutor y la cola de la GPU.
- **Descartado: fines de envío gráficos sin punto de recogida** (`DS_NATIVE_GFX_END_HELD`,
  revertido; run 20261217-001926). Las recogidas bajan un 36 % (370.595 a 235.823) pero los fps
  (36,7 frente a 36,6), la GPU (18,6 ms) y los huecos no cambian: el coste de las recogidas es el
  volumen de páginas, no su número.

### Paso 2: pendientes por eslabón (2026-12-17)

Retrasos de diagnóstico del autor (`native set slowlist|slowexec`) sobre las 7 vistas, frente al
control -234822 (24,4 ms por fotograma, 48,2 % en un vblank):

| Eslabón | Trabajo añadido | Fotograma | En un vblank | Pendiente |
| --- | --- | --- | --- | --- |
| Recorrido (`native-walk`, +200 µs por envío; -235900) | +8,6 ms | 28,4 ms | 31,7 % | ~0,47 |
| Lister (`native-list`, +500 ns por elemento; -003030) | +10,5 ms (11,8 a 22,3) | 28,3 ms | 33,2 % | ~0,37 |
| Ejecutor (+800 ns por orden; -003513) | ≥5 ms | 25,6 ms | 45,0 % | ≤0,24 |
| Trabajo de GPU (DLSS Ultra Rendimiento; -001112) | -3,85 ms | 21,5 ms | 62,2 % | ~0,75 |
| Entrega al juego (`DS_NATIVE_GUEST_DELAY_US`, fase 1a) | +2 ms | +2,2-2,8 ms | | ~1,1-1,4 |

Los dos hilos de CPU que marcan el ritmo son el recorrido (~10,8 ms por fotograma) y el lister
(~12 ms por fotograma, ~18.000 elementos). Cota: cada uno a la mitad daría ~2,5 y ~2,2 ms. El
ejecutor apenas cuenta. Siguiente paso: un perfil con pilas de llamadas de los dos hilos.

### El recorrido en un núcleo propio, por defecto en procesadores de 8 núcleos (2026-12-17)

El autor diseñó `walkcore`: el hilo del recorrido solo en el último núcleo físico, los demás hilos
del port fuera de él. Solo se activaba con una máscara de CPU propia para el port, que el reparto
automático da en procesadores de varios bloques de caché (su 5900X). En el 5800X (un bloque) la
máscara es 0 y el recorrido saltaba por las 16 CPU lógicas, compitiendo con los 13 hilos de
trabajo del juego. Con `DS_NATIVE_AFFINITY=ffff` (equivale a la máscara 0, pero activa
`walkcore`), tres parejas alternadas de las 7 vistas:

| Sesión | En un vblank | Fotograma (mediana, ventanas) |
| --- | --- | --- |
| Control -234822 / -010546 / -011542 | 48,2 / 46,1 / 47,7 % | 24,40 / 24,47 / 24,15 ms |
| Núcleo propio -005554 / -011124 / -012018 | 49,1 / 50,0 / 51,3 % | 23,43 / 23,70 / 23,87 ms |

+2,8 puntos de fotogramas en un vblank y -0,7 ms de fotograma, sin solaparse las series; capturas
iguales. Con el juego también fuera de ese núcleo (`DS_GUEST_CPUS=16383`, -010036) no mejora más.
Por defecto desde ahora donde el port comparte CPU con el juego y hay 8 núcleos físicos o más
(`thread::walk_core_fits`); verificado sin variables (-012740: `walkcore on`, CPU 0xc000, 49,4 %,
23,9 ms).

### Qué espera el juego en la parada (pista abierta)

El censo de esperas (`DS_WAIT_CENSUS=1`, -012740) no muestra esperas del juego en el sistema
emulado durante las vistas (solo `usleep` de audio y red). El juego espera dentro de su propio
sistema de trabajos (los hilos `BPE JobWorkerThread` pasan el tiempo en `jobidle`). Justo antes de
reanudar, la GPU solo entrega "envío N de la cola 0x48 terminado" (sin etiquetas), y las lecturas
vigiladas de resultados de GPU no esperan (E6a). Falta saber qué condición comprueba el trabajo
que espera: si se pudiera dar por cumplida antes, el juego prepararía el fotograma siguiente
mientras la GPU acaba el anterior (cota ~4-5 ms por fotograma).
- **Descartado: la etiqueta de fin de fotograma escrita antes de tiempo** (`DS_NATIVE_EARLY_LABELS`,
  revertido; run 20261217-020519). Escrita en memoria cuando el lister la procesa (más de 5.000
  veces), la parada del juego no cambia (13,17 ms frente a 13,2) ni los fps (37,3 frente a 37,7).
  El juego no espera esa etiqueta en memoria. Sigue abierto qué condición espera: el siguiente paso
  es muestrear el código del juego en los hilos de trabajo durante la parada (direcciones de
  `eboot.bin`) y ver qué lee.

### Qué espera el juego en la parada: los resultados del culling por GPU (2026-12-17, resuelto)

BPE espera "valor en memoria `op` valor" en una sola función (eboot+0x8351b0). Un trabajo en una
fibra queda aparcado con su condición, que los hilos de trabajo vuelven a probar en cada toma
(`jobidle`). El censo `DS_VALUE_WAIT=1` (`valuewait.rs`, dos ganchos de diagnóstico de `titlefix`)
anota cada espera que no se cumple al empezar, cuánto dura y si la cumplió una etiqueta de la GPU.

- Por fotograma (vistas, run 20261217-071622): ~10 trabajos (eboot+0xab610c) esperan ~16 ms a que
  una etiqueta valga 1 (0x1016fff180, alternando con una segunda ranura de otro fotograma). Les
  siguen otros sobre la misma estructura (+0xa0, +0xe0, +0x740) y uno sobre 0x1041757e80.
- Alineado con la línea temporal (run -072342, 118 paradas): en 78 paradas la última espera en
  acabar antes de reanudar es eboot+0xab610c, 0,03 ms después de que la etiqueta llega a memoria y
  ~0,65 ms antes de que el juego entregue el envío siguiente. En 30, una espera entre trabajos de
  CPU que viene detrás (eboot+0xa188ae).
- La etiqueta la escribe la cola gráfica (0xffffffff, valor 1) al principio de la parte gráfica de
  cada fotograma: al 0,4 % de sus draws (run -072818, `DS_NATIVE_LABEL_WATCH=1016fff180`).
- Tras la espera, el trabajo llama a eboot+0xa1f020: las lecturas en CPU de las máscaras de
  frustum culling que calcula la GPU (`cullread`). El juego construye los draws de la parte 2 con
  el resultado del culling por GPU del mismo fotograma.

Conclusión: la parada es una dependencia de datos del diseño del juego, no un retraso del port.
El culling del fotograma N espera en la GPU al final del N-1 (las colas de cómputo esperan la
etiqueta de fin de fotograma), y la CPU necesita su resultado para emitir los draws. Darla por
cumplida antes haría leer máscaras a medio escribir (paredes que faltan, como los fallos que
arregló `cullread`), así que la cota de "dos fotogramas en vuelo" no está disponible sin cambiar
el culling del juego. En la sesión de control (-234822) la GPU solo está parada 0,56 ms durante la
parada: la CPU espera a una GPU ocupada. Lo que se puede acortar es lo que rodea a la dependencia:
el trabajo de GPU (~18,6 ms) y los huecos de la GPU tras reanudar (~4,4 ms, sobre todo esperando
al recorrido de la parte 2).

### Plan de acción, paso 1: los huecos de la GPU en la parte 2 (2026-12-17)

En la parte 2 el juego entrega los envíos en ráfagas (20 en 0,06 ms) y el recorrido los procesa
uno tras otro. Ya los manda al ejecutor por trozos de 384 órdenes mientras los recorre
(`DS_NATIVE_WALK_STREAM_OPS`), así que la GPU no espera a que acabe cada envío: espera al trabajo
que el recorrido aún no ha alcanzado. Sesión de control -234822, 177 fotogramas
(`timeline-stats.py`, indicadores nuevos `p2_walk_ms` y `p2_idle_in_walk_ms`):

- Recorrido de la parte 2: 7,8 ms por fotograma (mediana); el 76 % en ~5 envíos gráficos de más
  de 10.000 dwords (~60 µs por cada 1.000 dwords).
- GPU parada mientras el recorrido está en la parte 2: 3,7 ms por fotograma (mediana). En los
  envíos grandes, 4,3 de sus 7,5 ms; en los últimos de la parte 2 (posiciones 14-25) la GPU espera
  el 60-80 % del tiempo de recorrido de cada uno: consume las órdenes más rápido de lo que el
  recorrido las produce.
- El lister va detrás (pendiente 0,37) y también está ocupado mientras la GPU espera (Nsight:
  recorrido 72 %, lister 62 % del tiempo de espera de la GPU).
- Perfil por línea de `Front::draw_end_inner` (47 % del recorrido): la línea que más pesa es
  colocar la orden del draw en su caja reciclada (`op_box`, ~14 %); el resto está repartido.

Conclusión: el tramo que domina los huecos es el rendimiento del recorrido (y del lister) en la
segunda mitad de la parte 2. Cota: sin esa espera, ~3,7 ms por fotograma; un recorrido el doble de
rápido en la parte 2 quitaría la mitad, si el lister lo sigue.

### Plan de acción, paso 1: abaratar el recorrido de la parte 2 (2026-12-17, descartado)

Dos prototipos sobre el recorrido (`Front`, hilo `native-walk`), medidos en las 7 vistas con la
línea temporal en las vistas 2 y 6. Indicadores: el recorrido por fotograma de cada ventana de
vista (`the walk ... ms a flip`, `its commands ... ms a flip` en `dsport.log`, media de las 7
vistas), `p2_walk_ms`, `p2_idle_in_walk_ms` y `gpu_idle_ms` (`timeline-stats.py`), y los fps por
fotograma (`perf-report.py`).

- **A** (`DS_NATIVE_LEAN_DRAW=1`): la caja reciclada de la orden pedida para escritura
  (PREFETCHW) al empezar cada draw y dispatch, los registros de las etapas movidos a la orden en
  vez de contarlos otra vez y soltarlos, y sin los relojes de detalle por draw. Una sesión
  (-083149): recorrido 11,56 ms por fotograma frente a 11,79 del control -082452 (-2 %), órdenes
  6,84 frente a 7,11; fps iguales (36,6 frente a 36,8). No llega al 15 % que pedía el plan.
- **B** (`DS_NATIVE_WALK_SUMS=1` y `DS_NATIVE_WALK_PREFETCH=1`, decisión en `DECISIONES.md`):
  1. Lo que cada draw lee solo de su programa y su registro (los rangos escritos y su parte de
     `Exec::draw_join`) lo calculan los hilos de registros (`native-records`) junto con las
     páginas del registro (`take_runs_of`), no el recorrido en cada draw.
  2. El recorrido pide a la caché la memoria de las órdenes siguientes de la lista mientras
     recorre la actual: los registros dos órdenes antes, sus rangos, cargas, recursos del
     programa y el estado del draw una antes. Las escriben otros núcleos justo antes.
  Con A: recorrido 10,69 (solo B1, -083943) y 10,54 ms (B1 y B2, -084945).

Validación del conjunto A + B (las tres variables) en parejas alternadas:

| Pareja | Control | Prueba | fps (fotogramas) | En un vblank | Recorrido (órdenes), ms por fotograma |
| --- | --- | --- | --- | --- | --- |
| 1 | -082452 | -084945 | 36,8 / 36,8 | 49,1 / 50,2 % | 11,79 (7,11) / 10,54 (5,97) |
| 2 | -085702 | -090315 | 36,5 / 36,8 | 48,1 / 49,3 % | 12,09 (7,23) / 10,53 (6,03) |
| 3 | -090936 | -091609 | 36,7 / 34,7 | 48,8 / 43,3 % | 11,71 (7,01) / 12,31 (7,73) |
| 4 | -092306 | -092919 | 36,7 / 36,9 | 49,2 / 49,9 % | 11,76 (7,06) / 10,61 (6,03) |

La prueba -091609 salió lenta entera (todas las vistas, también el recorrido con los prototipos
puestos, +17 % frente a las otras tres pruebas). Causa no confirmada: después, el antivirus (MsMpEng)
era el proceso con más CPU acumulada. Se repitió la pareja (la 4).

- El recorrido baja un 11 % (11,84 a 10,56 ms por fotograma, medias sin la sesión lenta) y sus
  órdenes un 15 % (7,10 a 6,01); en la parte 2, `p2_walk_ms` 10,15 a 8,40 y la GPU parada mientras
  el recorrido está en ella (`p2_idle_in_walk_ms`) 6,32 a 5,31 ms.
- Pero la GPU parada por fotograma no cambia (`gpu_idle_ms` 16,34 ms de media en los dos lados) ni
  el fotograma: 36,68 frente a 36,83 fps (27,27 frente a 27,15 ms, -0,12 ms, por debajo del ruido
  de ~0,3 ms, y las series se tocan: 36,5-36,8 frente a 36,8-36,9). En un vblank, +1,0 puntos
  (media de las pruebas sin la sesión lenta -091609).
- Capturas iguales que entre controles (máximo 0,7 % de píxeles en la vista 13, como control
  frente a control), sin manchas ni fallos del reescalador. Tests: 137 pasan, 0 fallan, 5
  ignorados. La ruta caminando no se midió: la condición (a) de validación ya no se cumplía.

Conclusión: descartado y revertido (el parche queda en
`local-data/patches/plan1-paso1-recorrido.patch`). Un recorrido un 11 % más rápido solo mueve
los huecos de la GPU de sitio: la espera que deja de pagar al recorrido la paga después (el
lister, que va detrás con la pendiente 0,37 y estaba ocupado el 62 % de esas esperas). La
pendiente del recorrido medida con retrasos (~0,47) no es simétrica: retrasarlo alarga el
fotograma, acelerarlo solo no lo acorta. Para quitar los huecos de la parte 2 hay que acortar
a la vez el recorrido y el lister (o el tramo que venga después), no uno solo.

### Plan de acción, paso 2: el trabajo de GPU que añade el port (2026-12-17)

**Medida por partes.** Perfil de GPU del propio port con una marca de tiempo tras cada orden
(`native gpuprofile`, modo completo, no por segmentos: en segmentos el tiempo de los dispatches y
draws sin marca se carga a la guarda o a las subidas que vienen detrás), 4 fotogramas seguidos
(`DS_NATIVE_GPROF_FLIPS=4`) en las vistas 2, 6, 10 y 13. Dos sesiones de control, -094426 y
-100153 (8 perfiles de 4 fotogramas), ms de GPU por fotograma:

| Parte | Mínimo-máximo | Media | Qué es |
| --- | --- | --- | --- |
| Recogidas (gathers) | 1,52-2,06 | 1,80 | ~140-170 cada 4 fotogramas; todas sus páginas van directas a la memoria del juego por las importaciones (0 registros en el anillo) |
| Subidas | 1,15-1,53 | 1,30 | casi todo copias desde memoria del juego importada (~7 MB por fotograma); las subidas por staging, ~0,03 MB |
| Guarda | 0,28-0,56 | 0,37 | ~90-110 pasadas por fotograma, mediana 1,8-2 µs cada una (latencia de un dispatch pequeño y su barrera) |

El total, ~3,5 ms, confirma los ~3,8 de la sesión de un solo fotograma de -121124.

Nota (revisión final del plan): este perfil empieza en la primera marca del ejecutor de cada envío
y no ve los command buffers que van antes, sobre todo la copia del anillo de registros a la VRAM
(paso 4: ~2,3-2,5 ms por fotograma). Con ella, el trabajo de GPU que añade el port era ~6 ms por
fotograma antes de este paso (~3,5 + ~2,4), no ~3,5-3,8. `gpu_busy_ms` tampoco la cuenta (sección
"Revisión final del plan" al final).

- **Por qué cuestan lo que cuestan: el bus.** Una recogida de 1.024 páginas tarda 0,637 ms
  (6,6 GB/s) y una copia de 4 MiB desde memoria importada 0,65 ms (6,45 GB/s), siempre igual. El
  enlace de la tarjeta va a PCIe 3.0 x8 (`nvidia-smi -q`: "Host Max 3", 8x; placa MSI B350 PC
  MATE, un chipset que solo da PCIe 3.0): ~7,9 GB/s teóricos. El coste de recogidas y subidas es
  el volumen que cruza el bus, ~0,6 µs por página de 4 KiB. Con PCIe 4.0 x8 (una placa B550/X570)
  sería la mitad; es hardware, no se toca (información para el usuario).
- **El coste va con las páginas** (`gpu-gathers-<flip>.tsv`, nuevo en el perfil: cada recogida
  con sus páginas listadas, aterrizadas y registradas y su primera y última dirección, run
  -100153): en cada fotograma una recogida de 1.024 páginas exactas, [0x1007b00000, +4 MiB),
  `PageAllocator (GPU)`, 0,64 ms; luego 3-4 de 350-1.350 páginas (`BucketAllocator`,
  `HeapAllocator`, `Default TaggedArena`, de 0,16 a 0,71 ms) y ~30 pequeñas.
- **Por qué no se retiene ese búfer**: el censo de retenciones (`DS_NATIVE_WB_OWNERS=1`, -095157)
  pone sus 1.024 páginas en la regla "un MiB que leyó el front-end": el front-end leyó alguna
  vez 197 de ellas y 827 nunca. En toda la ventana, 1.532 páginas por fotograma de 3.086 caen en
  esa regla, 973 sin haber sido leídas nunca.
- **Subidas** (copias de 1 MiB o más, ahora en el log del perfil con su dirección, dueño y línea):
  todas son tomas (`take_op`) de páginas que la CPU escribió en `Default TaggedArena (GPU)`, 2-4,5
  MiB cada una. Diagnóstico nuevo `DS_NATIVE_TAKE_SAME=<n>` (compara con el espejo, antes de la
  copia, las páginas de las tomas grandes de uno de cada n fotogramas): en las vistas (-112633,
  59 copias, 36.006 páginas) el 68,7 % de las páginas copiadas ya era igual en el espejo, pero
  casi todas las escribió la GPU desde su última copia (aterrizadas después, en rangos escritos o
  nunca copiadas). Iguales y sin escritura de la GPU, que una comprobación en CPU podría saltarse
  sin leer el espejo, solo el 14,6 %: ~0,2 ms de GPU por fotograma, menos el coste de calcular un
  resumen de cada página en el hilo del orden. No se construye (`DECISIONES.md`).
- **Guarda**: no se toca. Es necesaria (anula los dispatches indirectos con argumentos fuera de
  rango) y ya se agrupa por tramo de dispatches indirectos; su coste es la latencia de pasadas
  pequeñas, 0,37 ms de media.

**Prototipo: retener las páginas no leídas de un MiB que leyó el front-end**
(`DS_NATIVE_HOLD_FRONT_PAGES`). Las retenciones (`native_rt::hold`) protegen la página en el
anfitrión y la liberan en el primer acceso de cualquier hilo (también los del port: el pre-walk ya
fallaba en páginas retenidas en el control -092306), así que la regla por MiB, heredada de las
retenciones de los borrados (sin protección), no hace falta para ellas. Con el prototipo la regla
pasa a ser por página: se excluyen solo las páginas que el front-end leyó (`front_read_pages`, que
antes solo llevaba el censo). Una página que el front-end lea después falla una vez, se libera con
el contenido del espejo y no se vuelve a retener.

Tres parejas alternadas en las 7 vistas, línea temporal en las vistas 2 y 6; páginas aterrizadas
por fotograma de las ventanas de las vistas (del log de importaciones):

| Pareja | Control / prueba | fps (fotogramas) | En un vblank | `gpu_busy_ms` | Páginas aterrizadas |
| --- | --- | --- | --- | --- | --- |
| 1 | -101827 / -102240 | 36,7 / 37,9 | 49,5 / 51,7 % | 19,81 / 19,14 | 3.091 / 2.250 |
| 2 | -102709 / -103125 | 36,4 / 37,4 | 48,9 / 51,8 % | 19,66 / 19,05 | 2.974 / 2.184 |
| 3 | -103552 / -104007 | 36,7 / 37,3 | 48,9 / 51,5 % | 19,64 / 19,24 | 3.093 / 2.139 |

Medias de las tres parejas, sin excluir ninguna sesión: 36,60 a 37,53 fps (27,32 a 26,65 ms por
fotograma, -0,67 ms), 49,1 a 51,7 % en un vblank, `gpu_busy_ms` 19,70 a 19,14 (-0,56 ms). Las
series no se tocan (control 36,4-36,7, prueba 37,3-37,9). En el perfil de GPU (-101153, con el
prototipo y diagnósticos) las recogidas bajan de ~1,8 a 0,90-1,47 ms por fotograma y la de 4 MiB
desaparece. Un control con una variable sin efecto (`DS_NATIVE_DUMMY=1`, -104923) dio 36,7 fps y
48,9 %, como los controles.

Caminando, dos parejas (4 minutos):

| Pareja | Control / prueba | fps (fotogramas) | En un vblank | Tirones de 40 ms o más |
| --- | --- | --- | --- | --- |
| 1 | -105426 / -110140 | 41,0 / 41,9 | 59,7 / 62,7 % | 669 / 681 |
| 2 | -110846 / -111606 | 40,2 / 41,5 | 57,8 / 61,6 % | 663 / 705 |

- `perf-report.py` cuenta más "tirones" en las pruebas (+177 y +236 caminando): son sobre todo
  fotogramas de 2 vblanks (34 ms) contados como tirón porque más ventanas tienen la mediana en
  17 ms. Pero los de 40 ms o más también suben en las dos parejas (669 a 681 y 663 a 705, +2 % y
  +6 %), y los de más de 50 ms dentro de las 24 ventanas del recorrido (`dsport-frames`, sin
  depender de la mediana) igual: 500 a 518 y 518 a 538 (+4 % en las dos). Con dos parejas no se
  separa del ruido. El único de más de 250 ms (-111606) es del arranque (fotograma 21).
- En las vistas pasa lo mismo con los tirones: 616 a 635, 624 a 647 y 627 a 724 por pareja. La
  subida es de fotogramas de 34 ms (194 a 294, 210 a 238, 229 a 282); los de 40 ms o más no suben
  de forma consistente (422 a 341, 414 a 409, 398 a 442) y los de más de 50 ms en las ventanas de
  las vistas bajan (352 a 275, 345 a 289, 331 a 322).
- Fallos por páginas retenidas: 57-81 por sesión de vistas con el prototipo frente a 19-35 en los
  controles, 1,5-2,4 ms de espera media (unos 0,15 s por sesión). Los de más son de hilos del
  port: lecturas del front-end (`shadow::Guest::read`, 9-14 por sesión, 19 en -113203) y copias
  de memoria (`VCRUNTIME140` memcpy, 7-17); cada página se libera una vez.
  - Las lecturas del front-end las hace el hilo del recorrido (`native-walk`), que está en el
    camino crítico. La espera más larga de un fallo (de cualquier hilo; el log no la da por hilo)
    fue 8,70, 9,94 y 12,48 ms en las pruebas y 19,75, 17,31 y 8,23 en los controles; caminando,
    5,42 y 6,60 frente a 2,95 y 23,63.
  - Cuándo: los contadores del log (cada ~600 flips) muestran que el recorrido falla en la carga
    del nivel (entre 65 y 82 s de sesión) y, en las vistas, en las cargas tras mover la cámara a
    las vistas 6 y 13. Caminando (-110140, -111606) sus 13 y 9 fallos caen todos entre 65 y 82 s,
    antes de la primera ventana del recorrido, y ninguno en los 4 minutos medidos. En ese tramo los
    tirones de 40 ms o más no suben (31 a 31 y 30 a 23): los fallos no explican la subida de
    tirones caminando. Para cruzar cada fallo con su fotograma haría falta registrar la hora y el
    hilo de cada uno (pendiente, no se hace ahora).
- Capturas: las diferencias entre control y prueba de cada pareja (máximo 0,3 % de píxeles, vista
  13, pareja 1) son del tamaño de las de control frente a control (0,7 % antes; -103552 frente a
  -104923, 0,1 %); sin manchas ni fallos del reescalador.
- Las sesiones de prueba de vistas duran 9-15 s más: la carga tras mover la cámara a la vista 6 y
  a la 13 tarda ~6 s más. Lo mismo pasó en las cuatro pruebas del paso 1 (otro prototipo) y, en la
  vista 6, en el control con una variable sin efecto (-104923, 16,3 s frente a 11 s): no se debe a
  este prototipo. Causa sin aclarar.

Conclusión: pasa las cuatro condiciones de la restricción 5 (gana en las vistas por encima del
ruido, gana caminando, capturas como entre controles, pruebas). Queda por defecto
(`DS_NATIVE_HOLD_FRONT_PAGES=0` para apagarlo); verificado sin variables con el binario final
(-113203: 38,1 fps, 53,0 % en un vblank, `gpu_busy_ms` 19,04, 2.192 páginas aterrizadas por
fotograma; capturas frente a -103552 con un máximo de 0,5 % en la vista 13). La GPU trabaja ~0,56 ms menos por fotograma y el
fotograma baja ~0,67 ms. Lo que queda del port en la GPU es sobre todo tráfico por el bus PCIe 3.0
x8 (~1,2 ms de recogidas y ~1,3 de subidas, ~6,5 GB/s), más la copia del anillo de registros que
este perfil no ve (~2,4 ms, paso 4): ~5,3 ms en total con la guarda.

### Plan de acción, paso 3: el coste de los shaders traducidos (2026-12-17, sin cambios)

**Catálogo.** Sesión de control -115242 (binario de `e1d2123f`), perfil de GPU del port en modo
completo, 4 fotogramas (`DS_NATIVE_GPROF_FLIPS=4`) en las vistas 2, 6, 10 y 13. Script nuevo
`scripts/gprof-programs.py`: ms de GPU por fotograma y programa, una columna por vista, y con una
segunda sesión la de cada vista al lado. Por fotograma: dispatches 8,36 ms y draws 2,74 ms, de
~19,1 ms de `gpu_busy_ms` (-113203). Los 12 dispatches más caros suman 4,70 ms (~25 % de
`gpu_busy_ms`; ~22 % del trabajo de GPU con la copia del anillo, ~21,9 ms en `gpu_busy_cal_ms` de
-140215):

| Programa | ms por fotograma (vistas 2/6/10/13) | Media | Notas |
| --- | --- | --- | --- |
| `b65ee39a31c6fa92` | 1,24 / 1,01 / 1,20 / 0,62 | 1,02 | 1 dispatch indirecto |
| `61c638df4c69edb5` | 0,67 / 0,73 / 0,57 / 0,58 | 0,64 | 1 indirecto |
| `cb83739fea041817` | 0,63 / 0,93 / 0,43 / 0,49 | 0,62 | cola 0x50, ~10.000 grupos |
| `7761ec896045ec47` | 0,53 / 0,48 / 0,55 / 0,54 | 0,53 | ruidoso: 0,32-0,63 por vista en 4 controles |
| `9bd4e2b821404a17` | 0,35 / 0,32 / 0,34 / 0,33 | 0,33 | ~55 dispatches pequeños, en lotes |
| `50fef57139662162` | 0,32 en todas | 0,32 | 28 dispatches |
| `923c122b30d4a7d1` | 0,27 / 0,33 / 0,24 / 0,24 | 0,27 | |
| `70a0b2657f6ae89e` | 0,18 / 0,51 / 0,14 / 0,11 | 0,24 | ~130 dispatches |
| `52d0f685f98e5777` | 0,28 / 0,22 / 0,17 / 0,18 | 0,21 | cola 0x48 |
| `bf0460d47979f8d3` | 0,29 / 0,17 / 0,10 / 0,19 | 0,19 | |
| `a91aab21188b3a2a` | 0,19 / 0,17 / 0,08 / 0,24 | 0,17 | |
| `3dfa62e0bca80b80` | 0,17 / 0,16 / 0,16 / 0,16 | 0,16 | |

Los draws más caros son `8c3e2137be9ee141` (0,49 ms en ~1.650 draws por fotograma) y
`3b31ceed6871c6c3` (0,23). Repetibilidad: entre sesiones (-094426, -100153, -115242, -122016) cada
programa da lo mismo en la misma vista con ±0,01 ms (`b65ee39a31c6fa92` hasta ±0,05), salvo
`7761ec896045ec47`; un cambio de 0,03 ms por programa ya se ve.

**Comparación con el original** (análisis completo en `local-data/analisis-t3`). Original: el
desensamblado RDNA2 de los `.prog`. Traducción: las estadísticas del driver para cada pipeline
(`native-gpu pipe-stats`, VK_KHR_pipeline_executable_properties) en la forma de la partida (la
ola como un subgrupo, bloques anidados, cargas ligeras y en grupos):

| Programa | Instrucciones (VALU) | VGPR / SGPR original | Modo | Registros traducido | Binario | Sin lockstep (cota) |
| --- | --- | --- | --- | --- | --- | --- |
| `b65ee39a31c6fa92` | 1.318 (995) | 130 / 94 | 2 carriles por invocación | 248 | 160 KB | 128 |
| `61c638df4c69edb5` | 814 (611) | 134 / 64 | 2 carriles | 165 | 80 KB | 109 |
| `cb83739fea041817` | 3.122 (2.227) | 241 / 83 | lockstep con votos (más de 3.000 instrucciones) | 168 | 224 KB | 128 |
| `7761ec896045ec47` | 1.273 (861) | 185 / 76 | 2 carriles | 168 | 197 KB | 96 |
| `923c122b30d4a7d1` | 822 (609) | 130 / 56 | 2 carriles | 153 | 78 KB | 96 |
| `52d0f685f98e5777` | 875 (643) | 134 / 96 | 2 carriles | 168 | 87 KB | 96 |
| `bf0460d47979f8d3` | 1.424 (1.088) | 130 / 96 | 2 carriles | 255 | 164 KB | 128 |
| `a91aab21188b3a2a` | 891 (683) | 134 / 64 | 2 carriles | 197 | 95 KB | 117 |
| `3dfa62e0bca80b80` | 601 (467) | 194 / 40 | 2 carriles | 114 | 62 KB | 63 |

- Son programas de ALU (75 % de VALU, casi todo multiplicaciones y sumas de coma flotante) con
  pocos accesos a memoria (4-40 de imagen o búfer). Ya en el original usan 130-240 VGPR.
- Registros: con 2 carriles por invocación el traducido usa 57-128 registros por carril, menos que
  los VGPR del original más sus SGPR: sin derroche evidente de registros. La ocupación es baja
  (8 warps por SM con 248-255 registros, 12 con 168), pero también en el original: con ~130 VGPR
  en olas de 64 caben ~3 olas por SIMD de RDNA2 (estimado).
- El binario es de unas 3-4,5 instrucciones de máquina por instrucción original y carril (160 KB
  son ~10.000 instrucciones de 16 bytes para 2 × 1.318). El SPIR-V de un tramo de VALU es limpio:
  un `if` por tramo con el bit de EXEC del carril, cargas y escrituras de variables que el driver
  pasa a registros, y una operación por operación. Las cargas escalares son lecturas directas de
  un búfer con dirección uniforme. No hay conversiones redundantes, comprobaciones de límites por
  instrucción ni accesos troceados.
- Las multiplicaciones y sumas llevan `NoContraction` (no se fusionan en FMA), a propósito: el
  hardware redondea `v_mad_f32` sin fusionar, y fusionarlas cambiaba los texeles elegidos en los
  bordes (comentario en `translate/mod.rs`). Cuesta ~260 instrucciones de más por carril en
  `b65ee39a31c6fa92` (~4 % del binario), pero quitarlo cambia la imagen. No se toca.

**Las formas de traducción medidas en esta tarjeta.** Las formas de traducción por defecto se
eligieron en una RTX 4090. Aquí se volvieron a medir por programa con el mecanismo de formas del
port (`native set form <n>`, `DS_NATIVE_FORMS`, sobre los 11 programas de
`DS_NATIVE_FORM_PROGS`): cada forma se compara con el control -115242 en la misma vista. Una forma
sin cambios (`same`, -122016) da la referencia del propio mecanismo: nada en los dispatches
únicos, pero `9bd4e2b821404a17` pierde sus lotes (de ~240 a ~2.100 dispatches por perfil) y sube
0,19 ms en cualquier forma. Esa subida no es efecto de la forma. Cambio en ms por fotograma, por
vista:

| Forma (run, vistas) | `b65ee39a31c6fa92` | `61c638df4c69edb5` | `cb83739fea041817` | `923c122b30d4a7d1` | `52d0f685f98e5777` | Resultado |
| --- | --- | --- | --- | --- | --- | --- |
| `now2`, sin la ola como un subgrupo (-115930, 4 vistas) | +0,31 / +0,23 / +0,35 / +0,13 | +0,09 de media | (no cambia) | +0,31 de media | +0,16 de media | peor (+1,3 ms en los 16 primeros) |
| `smemwide` (-120701, 2/6) | 0,00 / +0,01 | -0,05 / +0,01 | 0 | 0 | 0 | neutra |
| `nonest` (-120701, 10/13) | +0,98 / +0,59 | +0,02 / +0,05 | +0,95 / +0,83 | +0,08 / +0,07 | +0,03 / +0,03 | mucho peor |
| `noguards` (-121327, 2/6) | -0,08 / -0,05 | -0,09 / -0,04 | 0 | 0 | 0 | ganancia mínima |
| `nogroups` (-121327, 10/13) | +0,34 / +0,20 | +0,06 / 0,00 | 0 | 0 | 0 | peor |
| `nolean` (-122555, 10/13) | +0,20 / +0,08 | 0,00 / +0,12 | 0,00 / +0,07 | +0,01 / +0,01 | 0 | peor |
| `nolock`, cota (-122555, 2/6) | -0,02 / -0,04 | -0,12 / -0,10 | -0,26 / -0,39 | -0,12 / -0,16 | -0,07 / -0,04 | -0,65 ms entre los cinco |

- Las formas por defecto (la ola como un subgrupo, bloques anidados, cargas ligeras y en grupos)
  también son las mejores en esta tarjeta. La única ganancia segura, `noguards`, es de ~0,1 ms
  en dos programas.
- `cb83739fea041817` como un subgrupo (`DS_NATIVE_WAVESG_MAX_INSTS=3200`, -123209): igual en las 4
  vistas (±0,015 ms). Su pipeline tarda 3,2-4,1 s en crearse en lugar de 1,4. No se cambia.
- **Prototipo `DS_NATIVE_LANE_GUARDS=0`** (`noguards` en todos los programas de cómputo; descartado,
  parche en `local-data/patches/plan3-lane-guards.patch`). Primera sesión, que compila
  (-124244), y sesión con la caché caliente (-125059):
  - `b65ee39a31c6fa92` -0,06 ms, `a91aab21188b3a2a` -0,03 y `bf0460d47979f8d3` -0,02.
  - Pero `70a0b2657f6ae89e` +0,30 (vista 6: 0,51 a 1,56) y `3dfa62e0bca80b80` +0,02.
  - Dispatches en total: 8,32 a 8,65 ms por fotograma.

  No se midieron fps: sin ganancia de GPU, la condición (a) no se puede cumplir.

**La pérdida clara: el modo lockstep.** Sin lockstep (`nolock`, traducción por carril), los cinco
programas medidos gastan 0,65 ms menos por fotograma en las vistas 2 y 6 frente a -115242 (~0,6
frente al control más bajo de cada vista entre los cuatro: `61c638df4c69edb5` varía 0,62-0,67 en
la vista 2):
- `cb83739fea041817` -0,32: va con votos de grupo (una barrera por salto que depende del carril)
  porque pasa de 3.000 instrucciones;
- `923c122b30d4a7d1` -0,14;
- `61c638df4c69edb5` -0,11;
- `52d0f685f98e5777` -0,05;
- `b65ee39a31c6fa92` -0,03.

Pero esa forma no es correcta en ninguno: con `native-compile --inspect <hash> --nolock` (opción
nueva) la traducción avisa en todos ellos de aproximaciones:
- lecturas de un carril de la otra mitad de la ola de 64 (`v_readlane` de los carriles 31 y 63,
  usadas como valor escalar);
- accesos a LDS en código divergente que otros carriles leen después (`923c122b30d4a7d1`,
  `cb83739fea041817`, `52d0f685f98e5777`).

No se puede corregir con un cambio acotado en el traductor. Haría falta otro modelo de carriles:
lecturas entre mitades exactas y orden de la LDS sin lockstep, con barreras solo en puntos
uniformes. Si no, una barrera en código divergente cuelga la GPU o da carreras como la de la
reducción de luminancia que motivó los bloques de sincronización.

Conclusión: catálogo y comparación hechos, ningún cambio de traducción se queda.
- Sin derroche evidente en los 9 programas de cómputo comparados. El alcance es limitado:
  - Solo se analizaron dispatches de cómputo. Los draws (2,74 ms por fotograma; el mayor,
    `8c3e2137be9ee141`, 0,49 ms) y sus shaders de vértices y píxeles quedan sin analizar.
  - La comparación es indirecta. No hay un original ejecutable en PC, y las ~3-4,5 instrucciones
    de máquina por instrucción original no tienen una línea base que diga qué cifra sería buena.
    Muestra que no hay derroche evidente en el SPIR-V ni en los registros, no que no lo haya.
- Las formas por defecto son las mejores también en la RTX 5060 Ti.
- Lo único caro y medible es el modo lockstep: cota de ~0,6 ms de GPU en los programas medidos,
  ~0,45 ms de fotograma con la pendiente 0,75. Solo se puede recuperar con un rediseño del
  modelo de carriles, que queda como posible tarea propia.
- Pruebas: `-p dsport` 137 pasan, 0 fallan, 5 ignoradas; `-p native` 50 pasan.

### Plan de acción, paso 4: los huecos con el trabajo ya enviado (2026-12-17, sin cambios)

**Qué son.** El indicador `idle_submitted_ms` (GPU parada después de que el envío siguiente ya se
entregó a Vulkan) medía de más por dos motivos:

- **La alineación de relojes.** `timeline-stats.py` ponía los envíos en el reloj de la GPU con el
  arranque más temprano de la ventana. Pero los dos relojes se separan ~80 µs por segundo (el
  mínimo de arranque − envío sube 120 µs en 1,5 s en -113203). Además, un solo valor raro descuadra
  el indicador: 3,17 ms en -131427 y 8,55 en el control -133753, con el mismo binario.
- **El intervalo medido.** Cada envío empieza con command buffers que van antes de la marca de
  inicio del ejecutor: la copia del anillo de registros a la VRAM y los rellenos de páginas recién
  enlazadas.

Diagnóstico nuevo, activo solo con la línea temporal (`native timeline`):
- una marca de tiempo de GPU al principio del primer command buffer de cada envío;
- pares de relojes GPU/port cada 100 ms (VK_EXT_calibrated_timestamps, `Gpu::gpu_now_ns`).

`timeline-stats.py` reparte con ellos el mismo hueco (`sub_cal_ms`) en:
- `sub_lead_ms`: la GPU haciendo los command buffers de cabeza del envío;
- `sub_wait_ms`: la GPU sin nada empezado, partido en `queued` (el envío llegó antes de que la GPU
  acabara el anterior) y `wake` (llegó con la GPU ya parada).

La marca de cabeza es TOP_OF_PIPE: la GPU puede escribirla antes de acabar el envío anterior, así
que `sub_lead_ms` es una cota superior del tiempo de cabeza y `sub_wait_ms` una cota inferior de la
espera.

Medianas por fotograma, 118 fotogramas por sesión (vistas 2 y 6):

| Sesión | `sub_cal_ms` | `sub_lead_ms` | `sub_wait_ms` (en cola / al despertar) | Anillo copiado en esos envíos |
| --- | --- | --- | --- | --- |
| -131427 (diagnóstico) | 2,88 | 2,46 | 0,33 (0,25 / 0,08) | 13,1 MiB |
| -133753 (control) | 2,88 | 2,50 | 0,32 (0,25 / 0,07) | 13,4 MiB |
| -140215 (binario final) | 2,72 | 2,32 | 0,33 (0,26 / 0,08) | 12,5 MiB |

- ~53 huecos por fotograma: ~40 con el envío ya en cola y ~14 con la GPU ya parada.
- **La causa principal es la copia del anillo de registros por el bus.** Los registros de cada
  draw y dispatch se escriben en memoria del sistema y cada envío copia a la VRAM lo escrito desde
  el anterior: 9-19 MiB por fotograma en estas vistas, frente a 0,2-0,4 en el menú.
- El tiempo de cabeza va con los bytes (-131427, 3.107 y 3.679 envíos en las dos ventanas):

  | Bytes del anillo | Cabeza (mediana) |
  | --- | --- |
  | 1 B a 64 KiB | 5-7 µs |
  | 64 a 256 KiB | ~30 µs |
  | 256 KiB a 1 MiB | 69-82 µs |
  | 1 a 4 MiB | 290-345 µs, a 6,3-6,4 GB/s |

  Es el tope práctico del enlace PCIe 3.0 x8 del paso 2.
- El perfil de GPU del paso 2 no la veía: su primera marca va después de la copia. El tráfico del
  port por el bus es, por tanto, ~2,3-2,5 ms de anillo más las recogidas y subidas (~2,5 ms).
- Huecos de verdad con trabajo enviado: ~0,3 ms por fotograma.
  - Cambio de un envío al siguiente ya en cola: ~6 µs cada uno (~0,25 ms en ~40 huecos).
  - Latencia al despertar la GPU: 0,08 ms en total.
  - Barreras completas, esperas de semáforos y cambios de pase no aparecen como causa aparte. Las
    esperas de los envíos se toman en el anfitrión (`sat_waits`), antes del envío, y quedan del
    lado del port. Lo mismo dice una traza antigua de Nsight (-004843, otro binario): huecos en
    cola de ~5,6 µs (0,23 ms por fotograma). Nsight cuenta la copia como trabajo, porque cronometra
    el envío entero.
- En -131427 salió el fallo de la niebla (corregido en la revisión final). Comparada por parejas
  con el control -133753 difieren cinco vistas de siete: 01 5,1 %, 02 14,9 %, 06 87,8 %, 13 93,1 %
  y 15 13,9 % de píxeles (manchas cian en 01, velos parciales en 02 y 15, capturas casi enteras de
  un color en 06 y 13). El detector de una sola sesión solo marcó la 06. Pinta menos y va más
  rápida (39,1 fps), así que no se usa como control de fps. La vista 01 se capturó a los 106,9 s,
  antes de la primera `native timeline 60` (113,4 s): la marca nueva no estaba activa y queda
  descartada como causa. Las otras seis sesiones con la marca, comparadas por parejas, están
  limpias. Recuento antes y después de `e1d2123f` en la sección "Revisión final del plan".

**Prototipos** (una sesión de cribado cada uno frente al control -133753, vistas, 38,0 fps por
fotograma y 51,8 % en un vblank):

| Prototipo | Run | `sub_lead_ms` | `sub_wait_ms` | fps (fotogramas) | En un vblank | `gpu_busy_ms` |
| --- | --- | --- | --- | --- | --- | --- |
| Control | -133753 | 2,50 | 0,32 | 38,0 | 51,8 % | 19,03 (22,20) |
| Anillo en VRAM mapeada (`DS_NATIVE_RING_COPY=0`, `DS_NATIVE_RING_VRAM=1`, ya existían) | -132247 | 0,10 | 0,32 | 37,7 | 52,7 % | 19,44 (19,55) |
| Anillo alineado a 16 bytes en vez de 256 (`DS_NATIVE_RING_ALIGN=16`) | -133156 | 2,23 | 0,32 | 37,5 | 52,7 % | 19,15 (21,67) |
| Copia en una cola de transferencia propia, adelantada cada 1 MiB (`DS_NATIVE_RING_ASYNC=1`) | -134645 | 0,11 | 0,82 | 37,1 | 51,3 % | 19,44 (19,58) |
| La misma, solo al enviar (`DS_NATIVE_RING_ASYNC_KIB=0`) | -135227 | 0,11 | 1,26 | 36,0 | 46,2 % | 19,25 (19,41) |

Entre paréntesis, `gpu_busy_cal_ms` (añadido en la revisión final): `gpu_busy_ms` no cuenta la
copia del anillo. Con el anillo en VRAM, `gpu_busy_ms` sube 0,4 ms, pero la ocupación real de la
cola gráfica baja ~2,6 ms (22,20 a 19,55); la cola de transferencia saca la copia de la cola
gráfica (19,58).

- **VRAM mapeada**: la copia desaparece, pero el ejecutor escribe los registros a través del bus.
- **Alineación a 16**: quita el relleno hasta 256 bytes de cada registro, un 17 % de los bytes
  (13,4 a 11,1 MiB por fotograma).
- **Cola de transferencia**: los envíos gráficos esperan en la GPU el semáforo de la copia. Saca
  la copia de los huecos, pero la espera entre colas al despertar la GPU cuesta 0,5-0,9 ms, y el
  hilo de envío hace el doble de `vkQueueSubmit`. La GPU parada por fotograma no baja (16,20 ms
  frente a 16,07) y espera más al recorrido (`p2_idle_in_walk_ms` 6,17 frente a 5,44).
- Ninguno acorta el fotograma. Es la lección del paso 1: la GPU está esperando al port.
  Inferido: la copia solo pesa en el camino crítico en el último envío de cada cadena; lo que se
  le quita a la GPU lo vuelve a esperar al recorrido y al lister.
- No se hicieron las tres parejas: sin ganancia en el cribado, la condición (a) de la restricción
  5 no se puede cumplir. Revertidos; parche en
  `local-data/patches/plan4-anillo-alineado-y-asincrono.patch`. Las capturas de los prototipos
  son como entre controles (máximo 1,0 % de píxeles, vista 13, alineación a 16).

**Se queda (solo diagnóstico).**
- La marca de cabeza de cada envío, los pares de relojes y el reparto `sub_*` de
  `timeline-stats.py`. Sin la línea temporal no hacen nada, salvo activar la extensión de marcas
  calibradas (desde la revisión final, solo si el dispositivo da su propio reloj como dominio
  calibrable; `DS_NATIVE_CALIBRATED=0` la deja apagada).
- El indicador antiguo `idle_submitted_ms` se mantiene como estaba por continuidad. Para los huecos
  con trabajo enviado hay que usar `sub_cal_ms` y su reparto.
- Verificado con el binario final sin variables (-140215): 38,0 fps y 52,8 % en un vblank (control
  -133753: 38,0 y 51,8 %); capturas con un máximo de 0,1 % de píxeles distintos.
- Pruebas: `-p dsport` 137 pasan, 0 fallan, 5 ignoradas; `-p native` 50 pasan.

Conclusión: los ~2,3 ms de "GPU parada con trabajo enviado" son en realidad la copia del anillo de
registros por PCIe 3.0 x8 (GPU ocupada con el bus); la parada real es ~0,3 ms. Quitar la copia de
los huecos no acorta el fotograma mientras el límite sea la cadena del port (recorrido y lister).
Con una placa PCIe 4.0 la copia costaría la mitad, pero por lo medido aquí tampoco movería los fps
por sí sola.

### Revisión final del plan: qué mide `gpu_busy_ms` y el fallo de la niebla (2026-12-17)

**Qué incluye `gpu_busy_ms`.** `timeline-stats.py` cuenta la GPU ocupada desde la marca de inicio
del ejecutor de cada envío hasta su fin. Los command buffers que van antes de esa marca, sobre todo
la copia del anillo de registros a la VRAM (paso 4), cuentan como GPU parada en `gpu_idle_ms` y en
`p2_idle_in_walk_ms`. El perfil de GPU del port (`native gpuprofile`, paso 2) tampoco los ve. Nuevo
indicador `gpu_busy_cal_ms` = `gpu_busy_ms` + `sub_lead_ms`, solo cuando el log tiene los pares de
relojes (línea temporal con el binario del paso 4 o posterior). Los indicadores de antes no cambian
(salida idéntica en -234822 y -140215 salvo la línea nueva).

Medianas por fotograma, vistas 2 y 6, 118 fotogramas por sesión. Las columnas "con la cabeza" se
calcularon aparte (no en el script) poniendo el inicio de cada envío en su marca de cabeza:

| Sesión | `gpu_busy_ms` | `gpu_busy_cal_ms` | `gpu_idle_ms` / con la cabeza | `p2_idle_in_walk_ms` / con la cabeza |
| --- | --- | --- | --- | --- |
| -133753 (control) | 19,03 | 22,20 | 16,07 / 12,95 | 5,44 / 4,76 |
| -140215 (binario del paso 4) | 19,00 | 21,95 | 15,96 / 12,57 | 5,32 / 4,16 |
| -143103 (binario de esta revisión) | 18,91 | 21,91 | - | - |
| -132247 (anillo en VRAM) | 19,44 | 19,55 | 16,03 / 15,87 | 5,23 / 6,34 |

Cifras corregidas:
- El trabajo de GPU que añade el port no es ~3,5-3,8 ms sino ~6 ms antes del paso 2 (~3,5 +
  ~2,4 de anillo) y ~5,3 ms después (recogidas ~1,2, subidas ~1,3, guarda ~0,4, anillo ~2,4).
- La GPU trabaja ~22 ms por fotograma en las vistas, no ~19. Los 12 dispatches más caros del paso
  3 son ~22 % de ese trabajo, no ~25 %.
- La GPU parada de verdad por fotograma es ~12,6-13 ms en estas ventanas (no ~16), y en la parte 2,
  con el recorrido en ella, ~4,2-4,8 ms (no ~5,3-5,4). Los "~6 ms de huecos" de
  `reanudar.md` (~3,6 esperando al recorrido y ~2,3 entre envíos ya hechos) eran ~3,5 de parada
  real: los ~2,3 eran la copia.
- El anillo en VRAM (paso 4) sube `gpu_busy_ms` 0,4 ms pero baja la ocupación real ~2,6 ms; aun así
  no acortó el fotograma (37,7 frente a 38,0 fps), y la GPU espera más al recorrido.
- El objetivo de GPU del plan ("ms de trabajo de GPU por fotograma, hoy ~20, objetivo <= 14") se
  midió con `gpu_busy_ms`, que deja fuera la copia. Medido con `gpu_busy_cal_ms`, que es lo que
  ocupa la cola gráfica, hoy son ~22 ms: faltan ~8 ms, no ~5-6.

**El fallo de la niebla antes y después de `e1d2123f`.** `DS_NATIVE_HOLD_FRONT_PAGES` (retener por
página las páginas no leídas de un MiB que leyó el front-end) es el único cambio por defecto del
plan que podría dar lecturas viejas de memoria. Se recontaron todas las sesiones con capturas de
vistas de `local-data/runs` comparando por parejas (la medida de `perf-report.py <A> <B>`,
`picture_diff`): cada captura frente a las de la misma vista de todas las demás sesiones, y se
marca si la mediana de esas diferencias pasa del 3 %. Entre capturas limpias la mediana es
0,0-0,7 %; las del fallo dan 2,6-94 %, así que la separación es clara.

| Grupo | Sesiones | Con el fallo |
| --- | --- | --- |
| Sin la regla (todas las de antes de `e1d2123f`, desde 2026-12-16 16:32, más los controles del paso 2) | 49 | 1: -163201 (vistas 06 19,4 %, 13 2,6 %, 15 17,5 % y 18 3,6 %) |
| Con la regla (pruebas del paso 2 -101153, -102240, -103125, -104007; -113203; las 7 del paso 4, -131427 a -140215; las 4 de esta revisión, -143103, -143735, -144144, -144611) | 16 | 1: -131427 (vistas 01, 02, 06, 13 y 15) |

- Proporciones: ~2 % sin la regla (1 de 49) y ~6 % con ella (1 de 16). Con tan pocos fallos no se
  pueden separar: si los dos fallos cayeran al azar entre las 65 sesiones, la probabilidad de que
  al menos uno cayera en el grupo con la regla sería ~0,44. Para distinguir un 2 % de un 6-8 %
  harían falta cientos de sesiones por lado; en esta revisión se hicieron 4 más con la regla (todas
  limpias por parejas, máximo 0,3 % de píxeles).
- Las tres sesiones más antiguas del recuento (-163201, -164111, -165018) ya no están en
  `local-data/runs`: el juego guarda las 100 carpetas más recientes y las sesiones de esta revisión
  las desplazaron. Sus cifras son del recuento hecho antes. -131427 lleva ahora un archivo `KEEP`
  para que no se borre.
- La regla no es necesaria para el fallo: -163201 (binario 8d31e038) es anterior a que existiera.
  El censo de retenciones de -131427 no muestra nada distinto de sus vecinas con la regla (-132247,
  -133753): fallos 32-43 a mitad de sesión, ninguna reanudación fallida.
- La marca de cabeza del paso 4 queda descartada (vista 01 de -131427 capturada antes de encender
  la línea temporal). La extensión de marcas calibradas sí estaba activa, pero solo se usa con la
  línea temporal y estuvo activa en las otras seis sesiones del paso 4 y en las de esta revisión,
  todas limpias.
- Conclusión: con los datos que hay, nada implica a la regla, pero tampoco se puede descartar que
  suba la frecuencia del fallo. Se mantiene por defecto. Si vuelve a salir, compararla con
  `DS_NATIVE_HOLD_FRONT_PAGES=0`.

**Límite del detector.** El detector de una sola sesión (`color_fault` en `perf-report.py`) cuenta
píxeles verdes, cian o amarillos muy saturados. No ve el fallo cuando es de otro color o poco
saturado: en -131427 solo marcó la vista 06 (97,9 %); las manchas cian apagadas de la 01 (0,3 %) y
el velo azul de la 13 (0,3 %) pasaron como limpias. Hasta mejorarlo (tarea aparte), las capturas
hay que comprobarlas por parejas frente a un control (`perf-report.py <A> <B>`), como se hizo
aquí.

**Verificación.** Binario de esta revisión (`DS_NATIVE_CALIBRATED`, la extensión solo con el
dominio DEVICE): -143103 con la línea temporal en las vistas 2 y 6 arranca, da 41 pares de relojes
y 37,5 fps (fotogramas) con 51,2 % en un vblank; las tres sin línea temporal, -143735, -144144 y
-144611, 37,9, 38,3 y 37,8 fps con 52,8 % (control -140215: 38,0 fps y 52,8 %). Capturas frente a
-140215 con un máximo de 0,3 % de píxeles. Pruebas: `-p dsport` 137 pasan, 0 fallan, 5
ignoradas; `-p native` 50 pasan.

## El límite de 60 y el trabajo real por fotograma (2026-12-17)

Pregunta: la documentación del port dice que en ciertas pantallas el juego muestra 60. ¿Cuánto
dura de verdad cada fotograma sin la rejilla de 60 Hz?

Equipo: monitor 2560x1440 a 239,99 Hz, juego en pantalla completa exclusiva
(`Setting_PC_WindowMode = 2`; el presentador propio la muestra sin bordes). En el log: "variable
refresh (`tune vrr` 2): taken as off; ... no driver answer", y el reloj de pantalla no puede
esperar los vblanks del monitor (estado 0xc01e0006), así que el vblank del juego va con su propio
temporizador de 59,94 Hz (o de 240 Hz sin límite). La frase de la documentación (48 o 55 fps en
ventana a 144 o 165 Hz) es de ritmo de presentación: este monitor (4 × 60) no tiene ese problema.

Pareja de vistas fijas con DLSS, consecutiva, binario `aedba08f` (= `7fb4c3e5` en código):
20261217-163144 con el límite de 60 (control) y 20261217-162513 con `-PcSettings @{
Setting_PC_FrameRateLimit = '2' }` (Uncapped). Sin límite el juego ya no se cierra al cargar
(el cierre del 2026-12-16, run 20261216-110656, no se repite). Sin límite los fotogramas caen en
la rejilla de 240 Hz (pasos de 4,17 ms), así que su duración es casi la real.

| Vista | Límite 60: fps, p50 / p99 ms | Sin límite: fps, p50 / p90 / p99 ms |
| --- | --- | --- |
| v01 | 31,7, 33,5 / 66,5 | 34,6, 29,0 / 33,0 / 33,5 |
| v02 | 39,3, 17,0 / 66,9 | 44,2, 21,0 / 25,0 / 29,0 |
| v06 | 24,8, 33,5 / 67,0 | 26,7, 37,5 / 41,5 / 42,0 |
| v08 | 48,7, 16,6 / 66,6 | 57,4, 16,5 / 20,6 / 21,0 |
| v10 | 44,3, 17,0 / 50,0 | 48,0, 21,0 / 21,1 / 25,0 |
| v13 | 47,3, 16,9 / 50,0 | 52,5, 20,5 / 21,0 / 25,0 |
| v15 | 39,8, 17,0 / 66,5 | 43,8, 21,0 / 25,0 / 29,0 |
| Sesión | 37,5 fps; 1 % bajo 15,0 | 41,4 fps; 1 % bajo 34,5 |

Lo que dice (una pareja; las diferencias son mucho mayores que el ruido de ±0,4 fps):

- El trabajo real por fotograma es de ~17-21 ms en cinco de las siete vistas (v02, v08, v10,
  v13, v15): les faltan 1-5 ms para entrar en un vblank, no los ~10 que sugiere la media de
  ~26 ms con límite (que incluye la espera al siguiente vblank). Las vistas pesadas, v01
  (~29 ms) y v06 (~37 ms), están lejos.
- El límite de 60 añade fotogramas de 3 y 4 vblanks (50 y 67 ms) que sin límite no existen: en la
  sesión con límite hay 603 tirones (144 de 50 ms y 157 de 66-67 ms, casi todos sin causa larga
  anotada) frente a 77 sin límite. Ese ritmo, no el trabajo, es lo que hunde el 1 % bajo a 15 fps.
  **Corregido en la tarea 1 del plan 2** (sección siguiente): no es el ritmo del límite. Esta
  pareja mezcló el límite con la presión de VRAM (la sesión sin límite casi no la tuvo); los
  fotogramas de 3-4 vblanks son los drenajes de slabs con la VRAM sobre el 90 % del presupuesto.
- Con VRR (G-SYNC o FreeSync) activo, el port mostraría cada fotograma a su tiempo real con el
  límite de 60, como en la fila "sin límite" pero sin pasar de 60. El port no ha podido saber si
  este monitor lo tiene.

Consecuencia para el plan 2: se añade antes que nada una tarea para el ritmo con límite de 60
(los fotogramas de 3-4 vblanks), y el objetivo de trabajo pasa a medirse por vista con el
p50/p90 sin límite.

## Plan 2, tarea 1: los fotogramas de 3-4 vblanks con el límite de 60 (2026-12-17)

Pregunta: ¿por qué con el límite de 60 hay fotogramas de 50 y 67 ms (3 y 4 vblanks) que sin
límite no aparecen (pareja 20261217-163144 / -162513)? ¿Se pierden en el ritmo (el temporizador de
59,94 Hz, la presentación) o en el trabajo?

### Traza del ritmo (`DS_PACE_TRACE=1`)

Nueva variable de diagnóstico, sin coste si no está puesta (una carga cacheada por flip): durante
las ventanas de la ruta escribe una línea `pace: flip N` por flip mostrado con, en ms desde el
arranque, la entrega del juego (`hand`, cuando el juego entregó el envío que lleva el flip), la
reserva del flip en el ejecutor (`queued`), el flip listo (`ready`, la GPU lo pasó), el vblank que
lo tomó (`tick`), la entrega al presentador y la llamada y vuelta de `vkQueuePresentKHR`, más los
vblanks desde el flip anterior. Añade líneas `pace: display buffer wait` (el lister retenido por el
WaitUntilSafeForRendering del juego), `pace: eviction round` y `pace: mirror trim` (las rondas de
memoria del ejecutor). Análisis con los scripts de la tarea (fuera del repositorio): por flip, si
estaba listo uno o más ticks antes del que lo tomó (el temporizador lo retuvo) o si llegó tarde.

Tres sesiones de vistas fijas con límite, DLSS Calidad, binario a749460e + traza: 20261217-165612,
-170420 y -171623.

| Tramo | Medido (fotogramas de 3+ vblanks, 289-370 por sesión) |
| --- | --- |
| El temporizador retiene un flip listo | 4-6 por sesión; en todos los flips, 19-27 de ~5.000-5.800 (0,4 %) |
| Presentación | `vkQueuePresentKHR` p50 0,2 ms, p99 1,0-1,1 ms; tick a la llamada p50 0,4 ms |
| Espera del buffer de pantalla (2 buffers) | 958 de 960 esperas en fotogramas de 1-2 vblanks (p50 2,5 ms); 2 en los de 3+ |
| Trabajo | El flip llega listo ~38 ms después del tick anterior (p50): entrega del juego +14 ms, recorrido-lister-ejecutor ~12 ms, GPU ~10,5 ms (en los de 1-2 vblanks: ~6 y ~8 ms) |

El ritmo no es la causa: el temporizador de 59,94 Hz, el reloj de pantalla que no puede esperar
los vblanks del monitor (0xc01e0006) y la cadena FIFO de 3 imágenes no añaden vblanks. Ningún
intervalo entre flips bajó de 16,61 ms: nunca más de 60 por segundo.

### La causa: las rondas de memoria con presión de VRAM

- Los fotogramas largos caen cada 15 flips (en la sesión de control, 249 de los ~300 de 45 ms o
  más en flips ≡ 9 mod 15; en otras sesiones con límite, otro resto, siempre uno). Cada 15 flips,
  con la presión de video memoria encendida (VRAM sobre el 90 % del presupuesto, ~6,4-6,6 de
  ~7,1 GB), el ejecutor drena un slab de imágenes (`Reg::evict_slabs`, hasta 64 imágenes y 64 MiB)
  y recorta el espejo. Las texturas en uso del slab drenado se hacen y rellenan de nuevo en el
  fotograma siguiente ("texture ... filled at its first use", siempre las mismas direcciones).
- En -171623, 128 de las 150 rondas con drenaje (85 %) van seguidas de un flip de 3+ vblanks en
  los 100 ms siguientes.
- Por tramos de presión (las tres sesiones con traza): con la presión encendida el 13,7-22,1 % de
  los flips son de 3+ vblanks y el 2,8-3,7 % de 4+; apagada, el 0,3-0,7 % y el 0,07-0,13 %.
- La presión depende de la sesión, no del límite: todas las sesiones con límite de las tareas
  anteriores (desde -100153) tienen 42-53 líneas de drenaje y 5.300-13.700 subidas de texturas; las
  dos sin límite (-161629, -162513) ninguna, porque su presión llegó al final de la ruta (387 s en
  -162513). La comparación de la sección anterior mezcló el límite con la presión: lo que hunde
  el 1 % bajo a 15 fps es la presión.
- Sí afecta a fotogramas cuyo trabajo cabe en 16,7 ms: v08 (sin límite p50 16,5 ms) tiene 39
  fotogramas de 3+ vblanks y p99 66,6 ms con presión (-180156), y 0 y p99 33,5 ms sin ella o con
  el arreglo (-180620); con DLSS Ultra Rendimiento y sin presión (-185639), v08 y v13 dan el 100 %
  de los fotogramas en un vblank.

### Prototipos (`DS_PACE_FIX`, hoy `DS_NATIVE_DRAIN_BY_USE`)

1. Repartir el drenaje: una quinceava parte cada flip (5 MiB y 5 imágenes) en lugar de la ronda
   cada 15 flips. Quita casi todos los de 4+ vblanks pero el coste de rehacer las texturas en uso
   se reparte por todos los fotogramas y empuja más a 3 vblanks. Tres parejas alternadas
   control / prueba:

| Pareja | Control: ms/flip, 3+, 4+ (presión) | Prueba: ms/flip, 3+, 4+ (presión) |
| --- | --- | --- |
| 1 | -173127: 26,82, 380, 103 (173 s) | -173538: 28,16, 479, 15 (205 s) |
| 2 | -174017: 26,99, 419, 107 (175 s) | -174431: 25,00, 174, 0 (84 s) |
| 3 | -174852: 27,26, 437, 147 (184 s) | -175312: 29,40, 612, 22 (210 s) |

   Peor en dos de tres parejas en la media y en los de 3+: descartado (parche
   `local-data/patches/pace-fix-1-spread-drain.patch`).

2. Elegir el slab a drenar por los bytes de sus texturas usadas en los últimos `keep` flips (las
   que habría que rehacer), y después el más vacío (antes: solo el más vacío). Las rondas siguen
   cada 15 flips con el mismo tope. Tres parejas alternadas (vistas fijas):

| Pareja | Control: ms/flip, 3+, 4+, 1 % bajo mediana | Prueba: ms/flip, 3+, 4+, 1 % bajo mediana |
| --- | --- | --- |
| 1 | -180156: 28,24, 503, 128, 14,9 fps | -180620: 25,46, 280, 43, 29,8 fps |
| 2 | -181043: 26,71, 389, 94, 15,0 fps | -181454: 25,27, 258, 57, 29,8 fps |
| 3 | -181918: 26,99, 422, 115, 15,0 fps | -182333: 24,99, 241, 4, 29,8 fps |

   -1,4 a -2,8 ms por flip sin solaparse (control 26,7-28,2; prueba 25,0-25,5), los de 3+ vblanks
   de 389-503 a 241-280 y el 1 % bajo de la ventana mediana de 15 a 29,8 fps. La presión duró menos
   en las pruebas (68-131 s frente a 161-184 s): drenar slabs con texturas sin usar libera VRAM sin
   rehacer nada, y la VRAM baja antes del 85 %. Capturas por parejas: máximo 0,2 % salvo la 13 de
   la pareja 2 (1,2 %), que es del control -181043 (frente a -180156: 1,0 %; la prueba -181454
   frente a las otras cuatro sesiones: 0,0-0,4 %). Ningún `VK_ERROR_DEVICE_LOST`.

Caminando (`-RouteMinutes 4`), dos parejas:

| Pareja | Control: ms/flip, 3+, 4+, 1 % bajo mediana (presión) | Prueba: ms/flip, 3+, 4+, 1 % bajo mediana (presión) |
| --- | --- | --- |
| 1 | -182907: 24,17, 772, 180, 19,8 fps (354 s) | -183618 (`DS_PACE_FIX=2`): 23,66, 539, 212, 15,0 fps (347 s) |
| 2 (no vale) | -184323: 20,93, 64, 20 (31 s) | -184947 (`DS_PACE_FIX=2`): 22,82, 499, 100 (331 s) |
| 3 (binario final) | -191204 (`DS_PACE_FIX=0`): 23,88, 677, 244, 15,0 fps (347 s) | -191910 (por defecto): 23,62, 507, 134, 19,9 fps (345 s) |

La pareja 2 no compara el arreglo: el control casi no tuvo presión. Se repitió (pareja 3). Con
presión en los dos lados, caminar no empeora: -0,3 a -0,5 ms por flip y 170-233 fotogramas de 3+
vblanks (50 ms o más; los de 40 ms o más caen ahí con el límite) menos por sesión. Los de 4+ y el
1 % bajo van en sentidos opuestos en las dos parejas (180 → 212 y 244 → 134; 19,8 → 15,0 y 15,0 →
19,9 fps): sin cambio claro.

Carga ligera (en lugar de un PC más rápido; DLSS Ultra Rendimiento solo para esta pareja, el
ajuste se restaura al acabar): -185639 (control) y -190105 (`DS_PACE_FIX=2`). Casi sin presión en
las dos (26 s y 1 s), así que el arreglo no entra en juego y salen iguales (21,57 y 21,63 ms por
flip):

| Vista | Sin límite (-162513, DLSS Calidad) p50 / p99 | Control: % en un vblank, 3+ | Prueba: % en un vblank, 3+ |
| --- | --- | --- | --- |
| v01 | 29,0 / 33,5 | 48 %, 1 | 46 %, 0 |
| v02 | 21,0 / 29,0 | 84 %, 1 | 84 %, 1 |
| v06 | 37,5 / 42,0 | 3 %, 59 | 2 %, 51 |
| v08 | 16,5 / 21,0 | 100 %, 1 | 100 %, 3 |
| v10 | 21,0 / 25,0 | 93 %, 0 | 93 %, 1 |
| v13 | 20,5 / 25,0 | 100 %, 0 | 100 %, 0 |
| v15 | 21,0 / 29,0 | 78 %, 0 | 78 %, 0 |

Con el trabajo dentro de 16,7 ms el límite da 60 exactos y estables (v08 y v13: 59,84-59,94 flips
por segundo, p99 17,1 ms) y nunca más de 60. Los de 3+ que quedan en v06 son su trabajo (~34 ms
con Ultra Rendimiento).

### Decisión

El arreglo 2 pasa a ser el valor por defecto (`DS_NATIVE_DRAIN_BY_USE=0`, antes `DS_PACE_FIX=0`,
que se sigue aceptando, vuelve al slab más vacío); el 1
queda descartado. La meta de la tarea (ningún fotograma más largo que el máximo de la vista sin
límite redondeado al vblank) se cumple solo sin presión: con presión quedan rondas que rehacen
texturas en uso cuando todos los slabs las tienen (4-57 de 4+ vblanks por sesión). Lo que queda
es memoria, no ritmo: bajar la VRAM por debajo del umbral (texturas reducidas de inicio en tarjetas
de 8 GB, pendiente del usuario) o rehacer las texturas sin rellenarlas desde la memoria del juego
(copiarlas en la GPU de slab a slab) serían los siguientes pasos.

### Revisión final: sin `DS_NATIVE_TEX_LESS` (2026-12-18)

La validación de arriba usó `DS_NATIVE_TEX_LESS=1` en todas las sesiones. Un usuario normal no la
pone: con 7.123 MiB de presupuesto (más que `TEX_AUTO_BELOW_MIB`, 6.144) las texturas empiezan
completas y se reducen en marcha, así que la VRAM pasa más del presupuesto. Pareja de vistas
fijas sin esa variable, binario c213a8e3 (la política ya renombrada): control con
`DS_NATIVE_DRAIN_BY_USE=0` (el slab más vacío), prueba por defecto.

| Sesión | ms por flip (7 vistas) | 3+ / 4+ vblanks | Presión (rondas de drenaje) | VRAM pico | Texturas reducidas | DLSS a TAA (sin VRAM) |
| --- | --- | --- | --- | --- | --- | --- |
| Pareja 1, control -075352 (no vale) | 35,24 | 1.157 / 206 | 331 s (43) | 8.697 MiB | a 209 s | a 183 s |
| Pareja 1, prueba -080225 | 30,46 | 643 / 95 | 276 s (46) | 8.599 MiB | a 136 s | a 81 s |
| Pareja 2, prueba -080853 | 29,69 | 513 / 64 | 265 s (46) | 8.897 MiB | a 131 s | a 77 s |
| Pareja 2, control -081510 | 30,07 | 566 / 101 | 279 s (44) | 8.976 MiB | a 131 s | a 72 s |

Por vista (pareja 2, control → prueba): ms por flip y fotogramas de 3+ vblanks.

| Vista | ms por flip | 3+ vblanks |
| --- | --- | --- |
| v01 | 34,9 → 34,8 | 70 → 72 |
| v02 | 30,1 → 27,9 | 62 → 24 |
| v06 | 43,4 → 43,5 | 327 → 321 |
| v08 | 23,1 → 22,6 | 29 → 20 |
| v10 | 26,5 → 27,1 | 24 → 41 |
| v13 | 24,0 → 23,9 | 16 → 7 |
| v15 | 28,5 → 28,0 | 38 → 28 |

- La pareja 1 no vale: el control fue la primera sesión tras compilar, arrancó lento (pantalla de
  título a 48 s frente a 14 s), con 106 tirones por shaders y 110 de más de 250 ms (28 y 42 en la
  prueba) y 3 avisos de `stall watch`. Se repitió en orden inverso (pareja 2), con presión igual
  en los dos lados (265 y 279 s).
- Pareja 2: la prueba no empeora. -0,38 ms por flip, 3+ vblanks 566 → 513 y 4+ 101 → 64, 1 % bajo
  de la ventana mediana 14,9 → 19,8 fps, tirones 487 → 457. Por vista va en los dos sentidos
  (v10 peor, v02 mejor). La ganancia es mucho menor que con `DS_NATIVE_TEX_LESS=1` (-1,4 a
  -2,8 ms): con texturas completas la VRAM pasa el presupuesto toda la sesión (pico 8,6-9,0 GB
  de 7,1) y casi todos los slabs tienen texturas en uso.
- Seguridad: ningún `VK_ERROR_DEVICE_LOST`, ningún cierre ni error del driver en las cuatro
  sesiones, a pesar de ir 1,5-1,9 GB sobre el presupuesto.
- Capturas por parejas (`perf-report.py <control> <prueba>`): máximo 0,2 % de píxeles en la
  pareja 2 y 0,7 % en la 1 (vista 6). Sin manchas.
- En las cuatro sesiones DLSS arrancó y a los 72-183 s cayó a TAA por falta de VRAM
  (`slEvaluateFeature(DLSS) failed (eWarnOutOfVRAM)`), antes o durante la primera vista: las vistas
  se midieron con TAA en los dos lados. No depende de la política de drenaje. Es la tarea abierta
  de reintentar DLSS, ligada a la decisión del usuario sobre las texturas en tarjetas de 8 GB.

Decisión: el drenaje por uso se queda por defecto también sin `DS_NATIVE_TEX_LESS`: no empeora ni
es menos seguro, aunque ahí gana poco.

## Plan 2, tarea 2: cuánto trabajo se repite entre fotogramas (2026-12-17)

Pregunta: ¿qué parte del trabajo del recorrido (`native-walk`) y de los registros procesa órdenes
idénticas a las del fotograma anterior? Decide la tarea 3 (caché del recorrido) con la regla del
plan: "caché: sí" si en las dos rutas al menos el 50 % del tiempo del recorrido cae en fragmentos
repetidos y al menos el 30 % de los registros son idénticos.

### El diagnóstico que ya existía no medía nada (paso 1)

Vistas fijas con `DS_NATIVE_STREAM_REUSE=1` (run 20261217-193218, binario `fff41cc0`): todas sus
líneas dicen "0 of 0 chunks". El diagnóstico estaba solo en `walk()`, que el camino por defecto ya
no usa: con la lista del recorrido (`DS_NATIVE_WALK_LIST`, por defecto) el pre-recorrido decodifica
los fragmentos y el recorrido trabaja sobre la lista (`walk_list`). Ahora el pre-recorrido marca en
la lista el comienzo de cada fragmento encadenado (y la vuelta a él tras una llamada) con el hash
de sus dwords, y el recorrido cuenta sobre esas marcas: `DS_NATIVE_STREAM_REUSE` vuelve a funcionar
con la lista y `DS_NATIVE_CMD_REUSE` se apoya en lo mismo.

### `DS_NATIVE_CMD_REUSE=1` (paso 2)

Solo diagnóstico, sin coste si no está puesta. Por cada 600 flips, la línea fija que usará la
tarea 3 (`native shadow: reuse over the last 600 flips: chunks a/b, dwords c/d, commands same
stream e/f, same record g/f, walk ms on same-stream chunks h of i`): fragmentos y dwords iguales a
uno del flip anterior, draws y dispatches dentro de esos fragmentos, draws y dispatches cuyo
registro (las palabras de `native::record` de todas sus etapas, con su programa) es el del mismo
comando del flip anterior (clave: hash del fragmento e índice del comando en él), y el tiempo del
recorrido en fragmentos repetidos (el de cada fragmento, sin el de sus llamadas). Añade:

- `records by place`: el registro del n-ésimo draw o dispatch del flip comparado con el n-ésimo
  del flip anterior, y si aparece en cualquier parte del flip anterior. Hace falta porque los
  fragmentos no se repiten nunca (abajo) y entonces la clave de la tarea da 0 por construcción.
- `reuse over window "<vista>"`: la misma línea por ventana de la ruta (600 flips por vista).
- En el pre-recorrido, cada fragmento contra el del mismo lugar del flip anterior si mide lo mismo:
  dwords que cambian y en qué paquetes (op y, en los SET_*_REG, el registro).

El diagnóstico encarece el recorrido (hash de cada registro, mapas por flip): v01 14,0 → 24,7 ms
por flip, v06 23,5 → 34,3 (-193218 frente a -200020). Los porcentajes no dependen de eso; los ms
absolutos de estas sesiones no sirven como medida del recorrido. El tiempo que reparten las marcas
cubre casi todo el del recorrido (v01: 24,3 de 24,7 ms por flip).

### Medido (paso 4)

Sesiones con `DS_NATIVE_STREAM_REUSE=1` y `DS_NATIVE_CMD_REUSE=1`, DLSS Calidad, sin presión de
VRAM (ninguna ronda de drenaje en el log), sin `VK_ERROR_DEVICE_LOST`: vistas fijas
20261217-200020 y caminando 20261217-200853 (binario final de la tarea). Sesiones previas con el
diagnóstico a medias, mismas cifras: -194247 (sin las líneas por lugar) y -194943 (sin las de
ventana).

Vistas fijas, por ventana (-200020):

| Vista | Draws y dispatches por flip | Fragmentos repetidos | Registros iguales (clave fragmento + índice) | Tiempo del recorrido en fragmentos repetidos | Registro igual al del mismo lugar del flip anterior | Registro presente en el flip anterior |
| --- | --- | --- | --- | --- | --- | --- |
| v01 | 18.121 | 0 de 23.400 | 0,0 % | 0,0 % | 28,1 % | 71,2 % |
| v02 | 10.658 | 0 de 26.400 | 0,0 % | 0,0 % | 39,0 % | 61,0 % |
| v06 | 26.614 | 0 de 23.400 | 0,0 % | 0,0 % | 29,1 % | 75,2 % |
| v08 | 7.495 | 0 de 22.800 | 0,0 % | 0,0 % | 54,6 % | 64,2 % |
| v10 | 9.937 | 0 de 25.800 | 0,0 % | 0,0 % | 34,3 % | 52,1 % |
| v13 | 9.654 | 0 de 23.400 | 0,0 % | 0,0 % | 47,9 % | 61,3 % |
| v15 | 11.735 | 0 de 21.600 | 0,0 % | 0,0 % | 55,0 % | 69,5 % |

Caminando (-200853, 24 líneas de 600 flips en partida): fragmentos repetidos 0 en todas,
registros iguales por la clave 0,0 %, tiempo del recorrido en fragmentos repetidos 0,0 %;
registro igual al del mismo lugar 3,0-18,6 % (9,0 % en conjunto) y presente en el flip anterior
30,8-64,2 % (45,3 %); ~7.500 draws y dispatches por flip. En las vistas, en conjunto: 35,1 % y
66,9 %.

Por qué ningún fragmento se repite: de los fragmentos del mismo tamaño que el del mismo lugar del
flip anterior (90 % en las vistas, 78 % caminando) cambia el ~8,5 % de los dwords en cada flip.
Los que más cambian, por este orden: SET_SH_REG del registro 0x240 (los datos de usuario del
cómputo), los paquetes 0x63, 0x9f y 0x5e, SET_SH_REG 0x8c y 0xc, WAIT_REG_MEM (0x3c) y WRITE_DATA
(0x37). Son direcciones y valores que el juego cambia en cada fotograma: cada fragmento (de miles
de dwords) lleva alguno.

### Decisión (paso 5): caché: no

Regla del plan, en las dos rutas:

| Ruta | Tiempo del recorrido en fragmentos repetidos (≥ 50 %) | Registros idénticos (≥ 30 %) |
| --- | --- | --- |
| Vistas fijas (-200020) | 0,0 % | 0,0 % |
| Caminando (-200853) | 0,0 % | 0,0 % |

No se cumple ninguna de las dos condiciones: caché: no. Una caché por fragmento no acertaría
nunca. Aun midiendo los registros por su lugar en el flip, caminando solo el 9 % es igual al del
flip anterior (35 % en las vistas). Que el 45-67 % de los registros aparezca en algún sitio del
flip anterior apunta a otra cosa: el mismo programa con los mismos datos repetido dentro del
fotograma (no medido aquí), no recorridos que se repitan de un fotograma a otro.

## Plan 2, tarea 3 (caché: no): recorrido y lister a la vez (2026-12-17, descartado)

Pregunta: el plan 1 vio que un recorrido un 11 % más rápido no acorta el fotograma porque la
espera pasa al lister. ¿Lo acorta abaratar los dos a la vez?

Prototipos (todos a la vez en la prueba, binario `ce5d3bbf` + parche):

- Recorrido: el parche del plan 1 (`DS_NATIVE_LEAN_DRAW=1`, `DS_NATIVE_WALK_SUMS=1`,
  `DS_NATIVE_WALK_PREFETCH=1`), rehecho a mano sobre `walk_list` (la tarea 2 había añadido las
  marcas `PreCmd::Chunk`).
- Lister (`DS_NATIVE_LIST_REUSE=1`): reutilizar búferes en vez de reservarlos. Dónde se reserva se
  sacó de las pilas de la traza -004843 (perfil `release-fp`): el asignador es el 6,7 % de las
  muestras del lister, repartido entre muchos sitios, ninguno de más del 0,6 %. Se atacaron los
  que son búferes por envío o por orden: las listas de órdenes diferidas (`DList`, que el hilo de
  grabación devuelve vacías con su capacidad en lugar de crecer de cero en cada envío), las
  copias y rangos de cada dispatch y sus rangos escritos (`dispatch_stretch`, `dispatch_run`), el
  vector de efectos de cada punto de guest (`guest_point_in`) y la clave de pipeline gráfica
  (escrita encima en lugar de clonar el estado de píxel). Las liberaciones de lo que reserva el
  recorrido (las órdenes que el lister suelta) no se tocaron: no son reservas del lister.

Tests con el prototipo: `-p dsport` 139 pasan, 0 fallan, 5 ignorados; `-p native` 50 pasan.

Vistas fijas, parejas alternadas control / prueba (`DS_NATIVE_TEX_LESS=1` en las dos, línea
temporal en las vistas 2 y 6). ms por fotograma: media de las 7 ventanas (4.200 fotogramas).
Recorrido y órdenes: media de las ventanas de vista (`the walk ... ms a flip`). Lister: media de
sus líneas `busy ... ms` dentro de las ventanas (6-8 por sesión). Presión: segundos con la presión
de memoria encendida y líneas de drenaje de slab.

| Pareja | Control / prueba | ms por fotograma | En un vblank | 3+ vblanks | Recorrido (órdenes) | Lister | `p2_walk_ms` | Presión (drenajes) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | -203130 / -203709 | 25,23 / 25,27 | 55,8 / 55,8 % | 270 / 275 | 12,09 (7,20) / 10,80 (6,01) | 12,69 / 14,11 | 10,67 / 8,34 | 141 s (25) / 133 s (22) |
| 2 | -204115 / -204545 | 25,69 / 26,19 | 54,5 / 53,0 % | 318 / 348 | 12,20 (7,21) / 11,23 (6,26) | 11,57 / 14,52 | 10,13 / 9,91 | 138 s (31) / 123 s (27) |
| 3 (no vale) | -204955 / -205430 | 25,94 / 27,63 | 53,7 / 48,9 % | 330 / 492 | 12,07 (7,13) / 12,61 (7,83) | 13,78 / 12,95 | | 168 s (36) / 147 s (27) |
| 4 (repite la 3) | -213004 / -213445 | 25,49 / 25,76 | 54,7 / 55,3 % | 262 / 338 | 12,10 (7,13) / 10,91 (6,06) | 13,43 / 13,17 | 10,75 / 10,16 | 143 s (25) / 120 s (27) |

La prueba -205430 salió lenta entera: su recorrido, con los prototipos puestos, fue más lento que
el del control (12,61 frente a 10,8-11,2 ms de las otras pruebas), como la sesión lenta del plan 1
(-091609). Se repitió la pareja (la 4). Todas las sesiones tuvieron presión parecida (120-168 s,
22-36 drenajes): las parejas son comparables en eso. DLSS en todas, ningún
`VK_ERROR_DEVICE_LOST`.

- Con las parejas 1, 2 y 4: el recorrido baja un 9,5 % (12,13 a 10,98 ms por fotograma) y sus
  órdenes un 15 % (7,18 a 6,11), como en el plan 1; `p2_walk_ms` de 10,52 a 9,47 de media.
- El lister no baja: 12,56 frente a 13,93 ms (dos parejas suben, una baja; con tan pocas líneas
  por sesión la medida es ruidosa, ±1 ms entre controles). El recorte de reservas, si gana algo,
  queda por debajo de ese ruido (cota: los sitios atacados suman ~3 % de las muestras del lister, ~0,4 ms).
- El fotograma no mejora: +0,04, +0,50 y +0,27 ms en la prueba (25,47 frente a 25,74 de media).
  La GPU parada por fotograma tampoco (`gpu_idle_ms` 15,81 frente a 16,65) ni el trabajo de GPU
  (`gpu_busy_cal_ms` 22,23 frente a 21,96). Falla la condición (a).
- Capturas por parejas (`perf-report.py <control> <prueba>`): 0,0-0,7 % de píxeles distintos por
  vista, como entre controles; ninguna mancha.

Caminando (`-RouteMinutes 4`), dos parejas (ms por fotograma de las ventanas de la ruta, ~14.800
fotogramas):

| Pareja | Control / prueba | ms por fotograma | En un vblank | 3+ vblanks (≥ ~42 ms) | Recorrido (órdenes) | Lister | Presión (drenajes) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | -210010 / -210714 | 23,75 / 24,02 | 63,1 / 60,8 % | 604 / 570 | 8,14 (5,14) / 8,17 (4,91) | 10,02 / 10,09 | 325 s (91) / 349 s (98) |
| 2 | -211422 / -212137 | 24,50 / 23,47 | 60,0 / 63,7 % | 761 / 517 | 8,15 (5,12) / 7,78 (4,65) | 10,16 / 9,62 | 359 s (99) / 243 s (68) |

La pareja 1 tiene presión comparable y sale +0,27 ms peor; la 2 sale -1,03 ms mejor, pero su
prueba tuvo un tercio menos de presión (243 frente a 359 s), que por sí sola explica fotogramas
de 3+ vblanks menos (tarea 1). Caminando el recorrido apenas baja (8,14 a 8,17 y 8,15 a 7,78 ms):
allí cuesta menos por fotograma y los prototipos ganan poco. No empeora de forma clara, pero
tampoco hay ganancia que compense la (a).

Conclusión: descartado y revertido; parche en
`local-data/patches/plan2-tarea3-recorrido-y-lister.patch` (las cuatro variables). Abaratar el
recorrido un 10 % y quitar reservas del lister no acorta el fotograma: el lister no baja de forma
medible y el fotograma sigue igual dentro del ruido. Las reservas del lister están repartidas en
muchos sitios pequeños (ninguno pasa del 0,6 % de sus muestras), así que quitarlas no da el recorte
que pedía la tarea. Para acortar el lister haría falta quitarle trabajo, no reservas: lo que más
pesa en su perfil (-004843) es `Lister::draw` (66 %) con `redo_tsharps` (12 %), `Exec::place`
(6 %) e `images::Reg::prepare` (5,5 %).

## Plan 2, tarea 4: menos datos por el PCIe, el anillo de registros (2026-12-17, descartado)

Pregunta: ¿de qué se compone el anillo de registros que cada fotograma se copia a la VRAM por el
PCIe 3.0 x8 (9-19 MiB por fotograma en las vistas, ~2,4 ms de GPU, plan 1 paso 4), cuánto es igual
al del fotograma anterior en el mismo sitio, y acorta el fotograma copiar solo lo que cambia?

### Censo del anillo (`DS_NATIVE_RING_CENSUS=1`, paso 1)

Diagnóstico nuevo, apagado por defecto (`crates/native/src/exec/ring.rs`). Cada escritura en el
anillo (`Exec::ring_put`: registros de dispatches y draws, tablas de los runs y de los draws
unidos, tablas de la guarda) se clasifica por tipo de palabra con el reparto del traductor
(`rdna::translate`: datos de usuario, cargas escalares resueltas en la CPU, bloques de recursos
(información y direcciones), dirección del programa y palabras de LOD, handles nativos, y las
cargas que la GPU copia desde el espejo) y se compara con la del fotograma anterior en el mismo
lugar (dwords desde la primera reserva del flip, con las reservas redondeadas a 256 bytes como el
anillo). Una línea `ring census` por cada informe de tiempos (por ventana de la ruta). El censo
encarece el lister (sesión de vistas a 33,1 ms por fotograma): sus ms no valen como medida.

Vistas fijas (20261217-220428), MiB por fotograma:

| Vista | Reservado (= copiado hoy) | Escrito | Palabras iguales al flip anterior | Registros iguales enteros |
| --- | --- | --- | --- | --- |
| v01 | 13,17 | 9,42 | 37 % | 0,27 (3 %) |
| v02 | 8,56 | 5,89 | 48 % | 0,60 (10 %) |
| v06 | 18,97 | 13,67 | 44 % | 1,30 (9 %) |
| v08 | 4,74 | 3,17 | 76 % | 1,03 (33 %) |
| v10 | 8,00 | 5,18 | 49 % | 0,32 (6 %) |
| v13 | 6,30 | 4,28 | 60 % | 0,79 (18 %) |
| v15 | 9,89 | 6,65 | 63 % | 1,80 (27 %) |

Caminando (20261217-221226, 24 ventanas de 600 flips, 15.401 flips): 6,57 MiB reservados, 4,34
escritos, 41 % de las palabras iguales, 0,14 MiB (3 %) en registros iguales enteros.

- Por tipo (v06, igual en las demás): datos de usuario 3,36 MiB (62 % iguales), cargas escalares
  5,11 (40 %), bloques de recursos 4,35 (40 %), dirección del programa y LOD 0,21 (21 %), handles
  0,26 (16 %), tablas 0,32 (7 %), cargas copiadas por la GPU 0,01, tablas de la guarda 0,05. Las
  cargas escalares y los bloques de recursos son el 70 % de los bytes.
- **Un ~30 % de lo que se copia no se escribe nunca** (32 % en las vistas, 34 % caminando): el
  redondeo de cada registro a 256 bytes y las tablas de los runs, que reservan 8 KiB (1.024
  entradas) aunque usen unas pocas. La copia lo lleva igual, porque copia el tramo entero del
  anillo escrito desde el envío anterior.
- Casi ningún registro se repite entero (3-33 %): cambian unas pocas palabras de cada uno. Una
  copia por diferencias tiene que ir por palabras, no por registros.

### Prototipo `DS_NATIVE_RING_DELTA=1` (paso 2)

- Cada flip empieza el anillo desde el principio (una vuelta por flip, solo en el carril 0), así
  que cada registro cae donde estaba el del mismo lugar del flip anterior.
- Una sombra en la CPU guarda lo que tiene la copia en VRAM (32 MiB, más 1 MiB de bits de
  validez). Cada escritura se compara con ella: un registro igual entero no se escribe ni se copia;
  de uno que cambia se copian solo los tramos de palabras distintas, unidos a través de huecos de
  hasta `DS_NATIVE_RING_DELTA_GAP` bytes (64 por defecto).
- Las palabras que la GPU copia desde el espejo (las cargas del registro) quedan sin validez, para
  que no se tomen por iguales en el flip siguiente.
- No añade VRAM: usa la copia en VRAM del anillo que ya existía. Las esperas por sitio en el anillo
  no cambiaron (2-5 por sesión, como el control).
- Test unitario `exec::ring::tests::delta_gives_the_gpu_the_same_ring`: el contenido del anillo que
  lee la GPU es el mismo con y sin delta en tres flips con cambios parciales (registros iguales,
  una palabra cambiada, cargas por la GPU que desaparecen, una tabla que crece) y con huecos de 0,
  64 y 256 bytes. Falla (RED) si las palabras cargadas por la GPU quedan válidas.

Cribado en vistas fijas, dos parejas con la línea temporal en las vistas 2 y 6 (DLSS en todas,
ningún `VK_ERROR_DEVICE_LOST`). ms por fotograma: media de las 7 ventanas. Anillo: MiB por flip en
las ventanas de vista. `gpu_busy_cal_ms`, `sub_lead_ms` y anillo por fotograma: medianas de 118
fotogramas.

| Pareja | Sesión | ms por fotograma | En un vblank | Lister (ms) | Anillo copiado / no copiado (MiB por flip) | Anillo por fotograma (KiB) | `sub_lead_ms` | `gpu_busy_cal_ms` | Presión (drenajes) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | control -222324 | 25,40 | 55,5 % | 11,25 | 9,99 / 0 | 13.183 | 2,41 | 22,34 | 138 s (26) |
| 1 | delta (forma 1) -222804 | 29,84 | 40,8 % | 20,66 | 3,55 / 4,40 | 4.944 | 1,32 | 20,74 | 117 s (20) |
| 2 | delta (forma 2) -223637 | 27,70 | 46,1 % | 18,32 | 3,72 / 4,28 | 5.455 | 1,31 | 20,26 | 2 s (1) |
| 2 | control -224327 | 25,30 | 56,0 % | 13,10 | 9,98 / 0 | 12.885 | 2,48 | 22,00 | 100 s (21) |

- La copia baja un 63-64 % (10,0 a 3,6-3,7 MiB por flip): ~4,3 MiB que la VRAM ya tenía y ~2 MiB
  de relleno que ya no se copia. `sub_lead_ms` se queda en la mitad y la GPU trabaja ~1,6-1,7 ms
  menos por fotograma (`gpu_busy_cal_ms` 22,0-22,3 a 20,3-20,7). Para el objetivo de GPU del plan
  (<= 14 ms) es la mayor bajada medida hasta ahora en una sola pieza, pero sola no llega.
- El fotograma empeora: +4,4 y +2,4 ms. La comparación con la sombra corre en el hilo del lister,
  que pasa de 11-13 a 18-21 ms por flip. El lister está en el camino crítico (pendiente ~0,37).
  - La forma 1 comparaba palabra a palabra con los bits de validez.
  - La forma 2 compara primero el registro entero de una vez, y los bits por rangos.
  - Inferido: el coste es sobre todo mover ~10 MiB por flip de sombra (leer y escribir), que en
    un 5800X compite por la caché L3 de 32 MB con el resto del lister.
- La prueba de la pareja 2 tuvo casi sin presión de VRAM (2 s frente a 100 s) y aun así salió peor:
  la presión no explica la pérdida.
- Capturas por parejas (`perf-report.py <control> <prueba>`): máximo 0,4 % de píxeles en la pareja
  1 y 0,6 % en la 2 (vista 13), como entre controles. Sin manchas, ni objetos fuera de sitio.
- No se hicieron la tercera pareja ni las sesiones caminando. Con -2,4 y -4,4 ms en el cribado,
  la condición (a) de la restricción 5 no se puede cumplir (como en el plan 1, paso 4).

### Decisión

- La copia por diferencias queda descartada y revertida. El parche con las dos formas y su test
  está en `local-data/patches/plan2-tarea4-anillo-delta.patch` (hecho sobre 12835f4c: no aplica
  directamente sobre HEAD).
- El censo se queda como diagnóstico, apagado por defecto: el módulo `exec/ring.rs` con su test
  `census_compares_by_place`, y `Exec::ring_put` con las partes del registro (`rec_parts`) en las
  pipelines. Sin la variable, cada escritura escribe igual que antes, con una comprobación más.
- Lo que deja la medida:
  - El trabajo de GPU del anillo sí se puede bajar ~1,6 ms por fotograma, pero no con la
    comparación en el lister.
  - La parte barata es el ~30 % que nunca se escribe. Copiar solo los bytes escritos no necesita
    sombra ni comparación: basta con apuntar los tramos al escribir, o con tablas de los runs a su
    medida. Sería un prototipo aparte, más pequeño.
  - El plan 1 (paso 4) ya vio que quitar toda la copia (-2,6 ms de GPU) no acortó el fotograma,
    porque la GPU espera al recorrido y al lister. Lo que quite este trabajo cuenta para el
    objetivo de GPU (<= 14 ms), no para los fps de hoy.

Verificación del binario final, sin las variables de diagnóstico (20261217-225412, vistas): 25,17
ms por fotograma y 56,8 % en un vblank (controles -222324 y -224327: 25,40 / 25,30 ms y 55,5 / 56,0 %), presión 132 s
(25 drenajes), DLSS, ningún `VK_ERROR_DEVICE_LOST`. Capturas frente a -224327: máximo 0,1 % de
píxeles. Tests: `-p dsport` 139
pasan, 0 fallan, 5 ignorados; `-p native` 51 pasan (50 + el test del censo).

## Plan 2, tarea 5: por qué tardan los shaders, Nsight Graphics (2026-12-17/18, sin prototipo)

Pregunta: ¿en qué se van los ~22 ms de GPU por fotograma, programa a programa, y por qué paran
los warps (memoria, sincronización, cálculo)?

### Herramienta: `scripts/ngfx-frame.py`

- La exportación automática de GPU Trace (`ngfx\BASE\*.xls`) trae:
  - el fotograma (`GPUTRACE_FRAME.xls`: una métrica por línea, una columna por fotograma
    trazado; `FRAME.xls`: los ms de cada fotograma);
  - con `DS_NATIVE_LABELS=all`, una fila por rango `cs <hash>` (`GPUTRACE_REGIMES.xls`, sin
    duraciones).
- Los rangos con su tiempo se leen de la traza misma (`.ngfx-gputrace`), con el servidor de
  consultas que trae Nsight Graphics 2026.4.1 (`ngfx-mcp.exe`, junto a `ngfx.exe`, por stdio).
  Por cola: cada pipeline con sus draws o dispatches, y cada orden aparte (copias, limpiezas,
  los rangos de DLSS `NVIDIA SDK`). Además, las muestras de las métricas (~5 µs cada una) y el
  perfilador de shaders (motivos de parada por shader y por línea de SPIR-V).
- Por grupo de rangos (los pipelines con los mismos módulos: un programa de draws en muchos
  estados cuenta una vez):
  - ms por fotograma, con el tiempo repartido entre los rangos que coinciden en la GPU;
  - medias ponderadas de `sm__throughput`, VRAM, L2, L1TEX y warps activos;
  - bytes por el PCIe;
  - los motivos de parada de sus shaders.
- Esta GPU (GB206, conjunto "Top-Level Triage") no exporta `dram__throughput` ni
  `sm__warps_active`. Se usan `dram__sectors` (porcentaje del pico de la VRAM) y la suma de los
  cuatro contadores de warps activos (vértices, píxeles, las dos colas de cómputo).
- Nombres de programa del port: por los rangos `cs <hash>` (`DS_NATIVE_LABELS=all`) y, con
  `--spv <carpeta>` (el volcado `DS_NATIVE_SPV_DUMP`), por los bytes del SPIR-V.
- Una traza sin datos del perfilador da sus rangos y métricas sin motivos de parada. Una métrica
  que falta sale como `-`, no como 0.
- Tests sin datos del juego: `python scripts\test_ngfx_frame.py` (9 pasan).
- `perf-run.ps1`:
  - `-RouteView <n> -RouteDwell <s>`: una vista sola durante `s` segundos de juego.
  - La salida de `ngfx.exe` (con `--verbose`) queda en `ngfx\ngfx-stdout.txt`.
  - Límite de traza a 900 s.
  - Si Nsight sigue abierto 60 s después de que el juego acabe, se cierra.

### Las trazas

- Los contadores de la GPU solo los lee un administrador. Sin la app elevada, Nsight cerró el
  juego a los ~10 s (20261217-230924 y -231101, `GPU Performance Counters unavailable`). Con la
  app elevada (2026-12-18) sí se pudo.
- Sesiones elevadas, vista 15 sola durante 150 s de juego, DLSS Calidad en todas
  (`DLSS Quality at 2560x1440 ... 1708x960`). Ningún `VK_ERROR_DEVICE_LOST`, y DLSS no quedó
  marcado como roto.

| Run | Arranque de la traza | Resultado |
| --- | --- | --- |
| 20261218-064927 | 200 s | Sin traza: la sesión de Nsight acabó sin generarla. |
| 20261218-070348 | 90 s | Traza durante la carga del nivel (prueba; no vale para el catálogo). |
| **20261218-070710** | 360 s | **Traza A**, dentro de la v15 (168,6-402,4 s). |
| 20261218-071724 | 360 s | Sin traza: la vista acabó antes (132,5-367,5 s). |
| **20261218-072539** | 250 s | **Traza B**, dentro de la v15 (desde 141,6 s). |

- Con Nsight el arranque y la carga varían mucho (la v15 empezó entre 132 y 269 s). Por eso se
  sujeta una sola vista.
- `:noshader` no apaga el perfilador de shaders en esta versión: las cinco trazas lo tienen
  (`REPRO_INFO.xls`: "Real-Time Shader Profiler Enabled"), también con un archivo de ajustes por
  arquitectura que lo apaga. No hay traza real sin perfilador; ese camino de la herramienta solo
  está probado con datos sintéticos.
- Las dos trazas buenas son del mismo tipo (3 fotogramas, relojes de la GPU fijados a los de
  base por Nsight, perfilador activo). Los programas grandes del juego coinciden en ~0,01-0,04 ms
  entre A y B (`b65ee39a31c6fa92` 0,89 / 0,89, `61c638df4c69edb5` 0,86 / 0,86,
  `cb83739fea041817` 0,68 / 0,69). Otros varían más: la guarda del port 1,36 / 0,99 (0,37 ms),
  `50fef57139662162` 0,69 / 0,45 (0,24) y las recogidas 2,10 / 2,23 (0,13). Sus cifras de
  abajo son el intervalo entre las dos trazas, no un valor repetible.
- Lo que deforma la medida:
  - Los relojes de base alargan los ms frente a una sesión normal.
  - Las muestras del perfilador salen por el PCIe (~3,7 GB/s de TX) y compiten con las
    recogidas, que escriben en la memoria del anfitrión. Las recogidas salen más caras que sin
    traza (2,1-2,2 ms frente a ~1,2-1,8).

### Catálogo: los 10 rangos más caros (vista 15, DLSS Calidad)

ms por fotograma (trazas A / B; el resto de cifras, de A). La GPU está ocupada 23,4 / 21,9 ms
de los 28,6 / 28,0 ms del fotograma trazado (~80 %).

| # | Rango | ms | SM % | Warps % | Motivo dominante de sus warps | Qué es |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `vkCmdCopyBuffer` (~330 por fotograma) | 3,76 / 3,58 | 0,1 | - | (copia: el bus) | port: anillo de registros y subidas, 21,5 MiB leídos por el PCIe |
| 2 | shader del port `0x686f29c8bcc1263b` (~40) | 2,10 / 2,23 | 0,2 | 15 | LGSB 98 % (en los `OpStore` de la copia) | port: recogidas, escrituras en la memoria del anfitrión |
| 3 | `NVIDIA SDK` (13 rangos) | 1,52 / 1,53 | 75 | 48 | (shader propio de NVIDIA: MATHTH 21 %, LGSB 21 %) | DLSS |
| 4 | shader del port `0x21a08563a73980a3` (~640-800 dispatches) | 1,36 / 0,99 | 1,4 | 2 | SHRTSB 38 %, LGSB 36 % | port: la guarda de los argumentos indirectos (dispatches de un grupo) |
| 5 | `b65ee39a31c6fa92` | 0,89 / 0,89 | 35 | 15 | WAIT 27 %, LGSB 25 %, SELECT 20 %, BRANCH 12 % | juego, cómputo |
| 6 | `61c638df4c69edb5` | 0,86 / 0,86 | 46 | 23 | LGSB 33 %, WAIT 27 % | juego, cómputo |
| 7 | `50fef57139662162` (28-37) | 0,69 / 0,45 | 30 | 18 | WAIT 27 %, SELECT 16 % | juego, cómputo |
| 8 | `cb83739fea041817` | 0,68 / 0,69 | 44 | 23 | WAIT 26 %, LGSB 22 %, SELECT 16 %, BRANCH 12 % | juego, cómputo (lockstep con votos) |
| 9 | `7761ec896045ec47` | 0,46 / 0,50 | 29 | 18 | LGSB 32 %, WAIT 23 %, BRANCH 16 % | juego, cómputo |
| 10 | `vkCmdCopyImageToBuffer` | 0,40 / 0,40 | 0 | - | (copia) | port |

Draws: 2,72 / 2,47 ms en ~270 grupos. Ninguno entra en los 10. Los mayores:
- fragmentos `0x7f13df3646108f8f` (0,36 ms, SM 75 %, NOTSEL 37 %, LGSB 29 %);
- `0x652019019c8bfc97` (0,25 ms, SM 85 %);
- vértices `0xcd576f5d53a6ed05` (0,23 / 0,16 ms en 150-240 draws, SM 20 %, LGSB 33 %).

Los draws van al 39-42 % de SM y ~43 % de warps, mejor que el cómputo del juego. Los grandes
están limitados por emisión (NOTSEL alto, SM 75-85 %), y los pequeños por memoria. Otros 0,8-1,0
ms son pipelines sin shaders en el catálogo de la traza.

Por tipo (A / B):

| Tipo | ms | SM % | Warps % |
| --- | --- | --- | --- |
| Copias y limpiezas del port | 4,71 / 4,54 | 0,4 | 27 |
| Shaders del port (recogidas y guarda) | 3,46 / 3,22 | 0,6 | 10-12 |
| DLSS | 1,52 / 1,53 | 75 | 48 |
| Dispatches del juego | 9,95 / 9,42 | 33-34 | 23 |
| Draws del juego | 2,72 / 2,47 | 39-42 | 43-45 |

Los 10 dispatches del juego más caros suman 4,90 ms. Son los del catálogo del plan 1 (que medía
4,70 ms para los 12 primeros a relojes normales) y en el mismo orden.

### Por qué el SM va al ~10-11 %

El ~10-11 % es el de las tuberías de ALU y FMA. Los tres fotogramas de cada traza varían mucho
(A: 35,6 / 14,3 / 35,7 ms; B: 35,9 / 31,2 / 16,9 ms). Las tuberías van al 10-11 % en los
fotogramas largos (A: dos de ~35,7 ms; B: los de 35,9 y 31,2 ms) y al 14-18 % en el corto de
cada traza. `sm__throughput` está al 17-28 %.

1. La GPU está parada ~20 % del fotograma trazado: espera al port.
2. De lo ocupado, ~35 % no calcula casi nada: copias del anillo y subidas (4,5-4,7 ms) y los
   dos shaders del port (3,2-3,5 ms), todos al 0,1-1,4 % de SM. Son el bus y la latencia, no
   cálculo.
3. El cómputo del juego va al 33 % de SM con un 23 % de los huecos de warps ocupados. Pocos
   warps, porque los programas usan 168-255 registros por hilo (plan 1). Con tan pocos warps
   no se tapa la latencia: en todo el fotograma los warps muestreados están parados un 40-41 %
   por memoria (long scoreboard, L1TEX) y un 12 % por dependencias de latencia fija (wait), y
   solo un 8 % emiten.
4. DLSS (75 %) y los draws grandes (75-85 %) sí van llenos, pero son ~2,5 ms.

### Líneas calientes de los 5 programas del juego más caros frente al plan 1

Se miraron `b65ee39a31c6fa92`, `61c638df4c69edb5`, `50fef57139662162`, `cb83739fea041817` y
`7761ec896045ec47`, con el perfilador y la fuente SPIR-V de la traza. Cada línea caliente se
rastreó hasta la instrucción de memoria de la que depende.

- **El coste está muy repartido.** Las 200 líneas más calientes de cada programa son solo el
  25-35 % de sus muestras (47 % en `50fef57139662162`, el más pequeño). Ninguna línea ni patrón concentra el tiempo.
- **Las paradas por memoria son sobre todo latencia de textura.** En las líneas calientes, el
  40-71 % del long scoreboard de los cuatro programas grandes cae en el primer uso del resultado
  de un `OpImageFetch` (el resto, sobre todo valores que pasan por variables y no se pudieron
  rastrear). Delante va su cadena: índice del recurso leído del búfer de registros,
  descriptor y lectura. Es la latencia que no tapan tan pocos warps.
- **Las cargas escalares por carril** (supuesto del plan 1) pesan poco. Las paradas sobre cargas
  por dirección física o del búfer de registros (las cargas escalares traducidas) son el 10-11 %
  del long scoreboard de las líneas calientes en `b65ee39a31c6fa92`, `61c638df4c69edb5` y
  `7761ec896045ec47`, y el 27 % en `cb83739fea041817`: con el long scoreboard en el 22-33 % de
  sus muestras, son ~3-6 % de cada programa (<0,05 ms cada uno). En `50fef57139662162` son casi
  todo su long scoreboard, pero allí manda WAIT.
- **El lockstep se ve, pero acotado.** En `cb83739fea041817`:
  - los votos (`OpAtomicOr` en LDS, SHRTSB/WAIT) son ~1,3 % de sus muestras cada uno;
  - su barrera (THDBAR), ~1,1 %;
  - `BRANCH`, el 7-16 % de las muestras en los cinco: los `if` por carril.

  Encaja con la cota del plan 1 (~0,6 ms en los programas medidos). Recuperarlo pide el modelo
  de carriles sin lockstep, que queda como tarea propia.

### Decisión: sin prototipo del traductor

- Ningún motivo es claro y corregible en el traductor. Lo que más pesa, la latencia de textura
  con baja ocupación, depende de los registros, y el plan 1 ya midió las formas de traducción que
  los mueven (`now2`, `nonest`, `nogroups`, `nolean`: todas peores). Las cargas escalares pesan
  poco. El lockstep tiene su cota medida (~0,6 ms) y queda para el modelo de carriles.
- Lo que la traza sí señala como trabajo de GPU recuperable es del port, no de los shaders del
  juego. Es para la fase 2 del objetivo de GPU, no para esta tarea:
  - **La guarda de los argumentos indirectos:** 1,0-1,4 ms por fotograma, el intervalo entre
    las dos trazas (1,36 en A y 0,99 en B). ~640-800 dispatches de un grupo por fotograma, de
    contar sus acciones: 2.396 y 1.906 en los 3 fotogramas, dentro de 438 y 362 rangos de
    pipeline. El perfil del port del plan 1 le daba 0,37 ms; la diferencia, por
    ver. Unirlos en un dispatch por tramo es el candidato más claro.
  - Las recogidas (2,1-2,2 ms en la traza; ~1,2-1,8 sin el perfilador), limitadas por el
    PCIe 3.0 x8.
  - La copia del anillo (~3,6-3,8 ms con las subidas), ya medida en el plan 2, tarea 4.

## Plan 2, tarea 6: fallos del recorrido en páginas retenidas y tirones (2026-12-17, sin prototipo)

Pregunta: con `DS_NATIVE_HOLD_FRONT_PAGES` (por defecto desde `e1d2123f`) el recorrido
(`native-walk`) falla en páginas retenidas ~14 veces por sesión y los fotogramas de 40 ms o más
caminando subieron un poco en las dos parejas del plan 1 (+2 % y +6 %, sin separarse del ruido).
¿Caen esos fallos en los fotogramas largos?

**Registro** (`DS_NATIVE_HOLD_FAULT_LOG=1`, apagado por defecto): el servicio de liberación
guarda cada fallo que atiende (hora del fallo en el reloj del log, hilo, página y espera hasta
reanudar el hilo) y el ejecutor escribe en cada flip una línea por fallo, `held page fault: t
<ms> thread <nombre> page <dirección> waited <ms>` (el servicio no escribe en el log: un hilo que
espera podría tener su cerrojo). Sin la variable, una lectura en caché por fallo y otra por flip.
Script nuevo `scripts/hold-faults.py <run>`: cruza cada fallo (su parada, de t a t + espera) con
los fotogramas de 40 ms o más de las líneas `hitch:` (los de `perf-report.py`), marca los que
caen en una ventana de presión de VRAM o tras una ronda de drenaje de slab (tarea 1) y, si el log
tiene líneas `pace:` (`DS_PACE_TRACE=1`), repite el cruce con todos los fotogramas, porque una
línea `hitch:` necesita 1,5 veces la mediana de los últimos 60 y en la carga del nivel (mediana
~29-33 ms) un fotograma de 45 ms no la tiene.

Tres sesiones caminando (`-Route 1-1 -RouteMinutes 4`, binario `a2737bbe` + el registro, DLSS
Calidad en todas, ningún `VK_ERROR_DEVICE_LOST`); la tercera, además con `DS_PACE_TRACE=1`:

| Sesión | Presión (drenajes) | Fotogramas de 40 ms o más (en presión) | Fallos del recorrido | En un fotograma de 40 ms o más | Espera del recorrido: total, máxima | Cuándo |
| --- | --- | --- | --- | --- | --- | --- |
| -233048 | 252 s (70) | 456 (409) | 9 | 1 (en presión) | 6,2 ms, 1,02 | 7 entre 70,8 y 73,6 s; 289,7 y 319,6 s |
| -233927 | 25 s (7) | 112 (42) | 7 | 2 (sin presión) | 11,7 ms, 7,05 | 71,9-75,5 s |
| -234639 | 28 s (8) | 86 | 8 | 2 (sin presión; con todos los fotogramas, igual) | 11,7 ms, 4,44 | 70,6-73,4 s |

- Regla de la tarea (al menos la mitad de los fallos del recorrido en un fotograma de 40 ms o
  más): 1 de 9, 2 de 7 y 2 de 8; 5 de 24 en total (21 %). No se cumple: sin prototipo
  `DS_NATIVE_HOLD_SKIP_WALK`.
- Los 4 fallos que coinciden caen de dos en dos en un único fotograma de la carga del nivel (250
  y 234 ms, a los 3-4 s de la ruta, `GPU wait`), con esperas de 0,5-7 ms: no lo causan. El
  quinto (-233048, 319,6 s) es un fotograma de 50 ms dentro de la ventana de presión, con 0,45 ms
  de espera.
- Casi todos los fallos del recorrido son de los primeros ~6 s de la ruta (la carga del nivel),
  como vio el plan 1 con los contadores; solo -233048 tiene dos más tarde. Todos son páginas del
  búfer de 4 MiB del juego en 0x1007b00000 (el que motivó la regla de `e1d2123f`), y cada página
  se libera una vez (varios hilos pueden pararse en ella a la vez). Los hilos de registros (`native-records`, `native-records2`) fallan en las mismas
  páginas a la vez que el recorrido (6-10 cada uno por sesión, esperas de hasta 6 ms).
- Con todos los fotogramas (-234639, líneas `pace:` de 68,1 a 79,5 s, que cubren todos sus fallos
  del recorrido) sale lo mismo que con las líneas `hitch:`: 2 de 8. En esta ruta no hay fotogramas
  largos que las líneas `hitch:` se salten justo donde falla el recorrido.
- Por azar: los fotogramas de 40 ms o más ocupan el 6,8 % (-233048) y el 1,8 % (-233927) del
  tiempo de la ruta, y el 5,4 y el 9,1 % de sus primeros 12 s. Que 5 de 24 fallos coincidan es
  algo más que eso porque los fallos van en ráfagas dentro de la carga, donde hay fotogramas de
  más de 200 ms.

**Cierre de la duda del plan 1.** Los fallos del recorrido no explican la subida de tirones
caminando de `e1d2123f`: son ~8 por sesión, casi todos en la carga del nivel, con ~1 ms de espera
típica (máximo 7 ms, ~12 ms en total por sesión), y solo 5 de 24 tocan un fotograma de 40 ms o más,
que ya era largo por otra causa. Las dos parejas del plan 1 (-105426 / -110140 y -110846 / -111606)
tuvieron además la misma presión de VRAM (365 / 358 s y 370 / 360 s, 99-100 drenajes), así que la
presión tampoco separa control y prueba: la subida de +2 % y +6 % queda como ruido. Lo que sí
mueve los fotogramas de 40 ms o más caminando es la presión (456 con 252 s de presión frente a
86-112 con 25-28 s), como mostró la tarea 1.

Tests: `-p dsport` 139 pasan, 0 fallan, 5 ignorados (no se tocó `native`);
`python scripts/test_hold_faults.py`, 4 pasan.

## Modelo de dos caminos, comprobación 2×2 (2026-12-18)

Pregunta: ¿el fotograma lo marcan dos caminos de duración parecida (cadena del port en CPU y
trabajo de GPU), de modo que recortar uno solo no se nota? Si es así, el recorrido más rápido
debería acortar el fotograma con la GPU descargada, aunque no lo haga con la GPU normal.

Diseño: binario `b1b90778` más el parche de la tarea 3 del plan 2 rehecho sobre él
(`local-data/patches/plan2-tarea3-recorrido-y-lister-sobre-b1b90778.patch`, interruptores
`DS_NATIVE_LEAN_DRAW`, `DS_NATIVE_WALK_SUMS`, `DS_NATIVE_WALK_PREFETCH`, `DS_NATIVE_LIST_REUSE`).
Factores: GPU (Q = DLSS Calidad, 1708x960; U = DLSS Ultra Rendimiento, 853x480) × parche (0/1).
Vistas fijas sin límite de fps (`Setting_PC_FrameRateLimit = 2`: duración real del fotograma en la
rejilla de 240 Hz), texturas reducidas (el Automático nuevo), una sesión de calentamiento
descartada y 3 rondas con el orden rotado (lista en `local-data/dos-caminos-runs.txt`, todas con
KEEP; -130650 a -134907). El parche funcionó: recorrido 11,0-12,0 → 9,8-10,0 ms por fotograma.

ms por fotograma (media de las 3 sesiones de cada variante, 1000 / fps de la ventana de la vista):

| Vista | Q0 | Q1 | U0 | U1 | Parche con Q | Parche con U | GPU (U0 − Q0) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| v01 | 30,90 | 30,88 | 25,78 | 25,54 | −0,01 | −0,24 | −5,12 |
| v02 | 24,49 | 24,56 | 19,35 | 19,26 | +0,07 | −0,10 | −5,14 |
| v06 | 39,26 | 40,17 | 34,11 | 34,26 | +0,91 | +0,15 | −5,15 |
| v08 | 17,48 | 17,51 | 14,80 | 14,77 | +0,03 | −0,02 | −2,68 |
| v10 | 21,18 | 20,93 | 17,67 | 17,57 | −0,25 | −0,10 | −3,50 |
| v13 | 18,93 | 18,86 | 15,71 | 15,70 | −0,07 | −0,02 | −3,21 |
| v15 | 23,29 | 23,14 | 20,34 | 20,13 | −0,16 | −0,21 | −2,95 |
| Media | 25,08 | 25,15 | 21,11 | 21,03 | +0,08 | −0,08 | −3,97 |

Entre rondas, la media de cada variante varía ±0,15 ms. En un vblank: Q 58,6-61,3 %, U 73,6-75,5 %.

- **El modelo de dos caminos iguales no se sostiene.** Descargar la GPU acorta el fotograma
  ~4 ms de media y ~5 ms en las vistas pesadas (v01, v02, v06): hoy el trabajo de GPU que
  depende de la resolución sí está en el camino crítico. La conclusión antigua "con la GPU
  descargada no pasa de ~42 fps" era de antes de la 0.2.3 y de las mejoras de VRAM: hoy, sin
  límite, U da ~47 fps de media, y v08 y v13 bajan de 16,7 ms (60 reales).
- **El recorrido no está en el camino crítico, ni con la GPU descargada:** 1,2 ms menos de
  recorrido no cambian el fotograma (−0,08 ms con U, dentro del ruido). Que retrasarlo lo alargue
  (pendiente ~0,47) solo dice que tiene poco margen, no que acelerarlo gane. Línea descartada.
- Con U el fotograma sigue en ~21 ms (34 en v06). Qué lo marca ahí no está medido: el lister,
  el trabajo de GPU que no depende de la resolución (el del port, ~5 ms, el cómputo del juego,
  DLSS) o la CPU del propio juego.

Consecuencias: repartir el lister entre hilos queda en espera hasta saber si el lister marca el
fotograma con la GPU descargada. La palanca medida más grande es el trabajo de GPU de los draws
a la resolución de render (~4-5 ms entre Calidad y Ultra Rendimiento).

### Qué marca el fotograma con la GPU descargada (2026-12-18)

La escala de render al 50 % no se aplica con DLSS (853x480 en las cuatro sesiones -140137 a
-141223): esa prueba no vale. En su lugar, líneas temporales de 30 fotogramas en cada vista
(`-RouteControl "<vista>:native timeline 30"`), sin límite, DLSS Calidad (-141744) frente a
Ultra Rendimiento (-142138), `timeline-stats.py`, medianas de 203 fotogramas:

| | Calidad | Ultra Rendimiento |
| --- | --- | --- |
| Fotograma | 22,71 | 20,23 |
| GPU ocupada (`gpu_busy_cal_ms`) | 19,19 | 15,38 |
| GPU parada | 5,35 | 6,27 |
| El juego produce la parte 2 (`part2_title_ms`) | 7,48 | 7,26 |
| Fin del recorrido tras la última entrega del juego (`walk_tail_ms`) | −2,77 | +0,45 |
| Última entrega → grabada (lister, ejecutor, grabación: `hand_to_rec_ms`) | 3,68 | 4,47 |
| Grabada → terminada en GPU (`rec_to_done_ms`) | 7,75 | 4,73 |
| Parada del juego (`stop_ms`) | 10,89 | 8,64 |

- Con Calidad, la cola del fotograma la marca la GPU (7,75 ms desde la última grabación hasta
  terminar). Con Ultra Rendimiento esa parte baja a 4,73 ms y la GPU queda parada ~6 ms por
  fotograma: ya no es el límite.
- El recorrido sigue al juego: termina ~0,5 ms después de la última entrega con Ultra
  Rendimiento, porque espera a que el juego entregue. Por eso acelerarlo no gana nada.
- Con la GPU descargada quedan dos piezas en el camino crítico: el juego produciendo la parte 2
  (~7,3 ms de su propia CPU, igual con las dos calidades) y el port procesando su última entrega
  (lister, ejecutor y grabación, ~4,5 ms). Esa latencia de la última entrega, no el trabajo total
  del lister, es lo que un lister repartido entre hilos tendría que acortar.

Orden que sale de aquí: (1) trabajo de GPU dependiente de la resolución, que hoy marca la cola
del fotograma; (2) después, la latencia de la última entrega en el port (~4,5 ms) y si el port le
quita CPU al juego mientras produce la parte 2 (~7,3 ms).

## La cola del fotograma: qué trabajo de GPU crece con la resolución (2026-12-18)

Perfil de GPU del port (`native gpuprofile`, 4 flips, `DS_NATIVE_GPROF_FLIPS=4`) en las 7 vistas,
sin límite, DLSS Calidad (-184602, -185956) frente a Ultra Rendimiento (-185235, -185606), en
orden Q, U, U, Q. Lista en `local-data/gprof-qu-runs.txt`. El perfil pone una marca de tiempo tras
cada orden y alarga el fotograma (~28 ms por flip en Calidad frente a ~25 sin perfil): sus ms
valen para comparar, no como absolutos.

**Por tipo** (ms por flip, media de las 7 vistas y de las dos sesiones de cada calidad):

| Tipo | Calidad | Ultra Rendimiento | Diferencia |
| --- | --- | --- | --- |
| Dispatches | 8,18 | 5,34 | +2,84 |
| Draws | 2,67 | 2,04 | +0,63 |
| Barreras | 1,95 | 1,60 | +0,36 |
| DLSS (ganchos: evaluación `0xa1` y composición `0xa4`) | 1,82 | 1,88 | −0,05 |
| Subidas y copias de importaciones | 1,32 | 1,34 | −0,03 |
| Recogidas | 1,10 | 1,14 | −0,04 |
| Guarda | 0,36 | 0,36 | 0 |

- Lo que crece con los píxeles es el trabajo de los shaders del juego. Lo del port y DLSS no
  cambia.
- Los que más crecen son los cómputos caros del catálogo del plan 1, ×3-4 de Calidad a Ultra
  Rendimiento (4 veces menos píxeles):
  - `b65ee39a31c6fa92`: 1,00 a 0,29 ms;
  - `61c638df4c69edb5`: 0,65 a 0,17;
  - `cb83739fea041817`: 0,62 a 0,20;
  - `923c122b30d4a7d1`: 0,27 a 0,08;
  - `52d0f685f98e5777`: 0,21 a 0,07;
  - unos 25 programas más pequeños.
- `7761ec896045ec47` (0,45 / 0,42) no depende de la resolución.
- Los 30 que más crecen suman 3,1 de los 3,5 ms de diferencia.

**Dónde caen: la cola del fotograma.** Script nuevo `scripts/gprof-tail.py <run>...`. Toma el
trabajo de GPU desde la última espera larga (≥ 0,3 ms en el inicio de un búfer de órdenes)
hasta la marca del flip, en los 42 flips de cada calidad:

| Tramo (ms por flip, con perfil) | Calidad | Ultra Rendimiento |
| --- | --- | --- |
| Cola entera tras la última espera | 9,86 | 6,61 |
| … hasta DLSS: iluminación y posproceso del juego | 6,91 | 3,76 |
| … DLSS | 1,58 | 1,63 |
| … de DLSS al flip: interfaz y composición | 1,38 | 1,22 |
| Espera de la GPU justo antes de la cola | 0,78 | 0,88 |

- La cola tiene todos los cómputos que crecen con la resolución. Antes de DLSS hay 5,3 ms de
  dispatches, 0,57 de barreras, 0,44 de subidas y 0,38 de draws.
- Es la misma cola que `rec_to_done_ms` de las líneas temporales: 7,75 / 4,73 ms sin perfil.
- Entre las subidas de la cola hay copias de importaciones de 3-9 MiB por flip del montón de GPU
  del juego (`Default TaggedArena (GPU)`), de 0,2-0,9 ms cada una. Una de 3,4 MiB va justo antes
  de `cb83739fea041817` (0,55 ms).

**El arranque del fotograma siguiente.** El culling del fotograma N+1 (colas de cómputo
0x48/0x50/0x20/0x28) espera a la etiqueta de fin de fotograma de N (0x1041757e00/e20, con su
contador). El ejecutor la ve cumplida en cuanto graba el final de N y graba el arranque de N+1
justo detrás, en la misma cola de Vulkan. Así ese arranque espera en la GPU a toda la cola de N.
Desde el flip hasta la etiqueta del culling que espera la CPU (0x1016fff180 o 0x135b2fef00,
alternas, ~240 marcas después):

| Calidad | Ultra Rendimiento |
| --- | --- |
| Trabajo 1,39 ms, espera 0,28 ms | Trabajo 1,50 ms, espera 0,43 ms |

En Calidad, 0,49 ms son subidas, 0,34 recogidas y solo 0,42 dispatches del culling.

**Lo que esto dice del camino crítico** (Calidad, ms reales aproximados):
1. Arranque hasta la etiqueta del culling: ~1,4.
2. El juego produce la parte 2: ~7,5.
3. Espera de la GPU al port en la última entrega: ~0,8. La latencia del port, ~3,7 ms, queda casi
   toda tapada por el trabajo que la GPU ya tiene.
4. Cola de GPU: ~7,75. Dentro, shaders del juego ~4,3, DLSS ~1,5, interfaz ~0,5, barreras y
   subidas ~1.

- Acortar la latencia del port solo gana hasta ~0,8 ms en Calidad (~0,9 en Ultra Rendimiento).
  Rebaja la prioridad de un lister repartido entre hilos.
- Los cómputos que crecen con la resolución son el trabajo ya catalogado en el plan 1 y en la
  tarea 5 del plan 2. Allí ninguna forma de traducción ganó: las formas por defecto son las
  mejores, el lockstep tiene una cota de ~0,6 ms y no hay derroche evidente. Esta medida no
  cambia esa conclusión. Sí cambia su peso: están en el camino crítico, así que cada ms que se les
  quite acorta el fotograma casi entero.
- La palanca mayor no es un shader: es la serie "cola de N → arranque de N+1". El arranque de N+1
  ya está grabado mientras la GPU hace la cola de N, pero espera la etiqueta de fin de fotograma
  que pide el juego. Si pudiera ir en paralelo, el fotograma pasaría a depender del trabajo total
  de la GPU (~19 ms en Calidad, ~15,4 en Ultra Rendimiento) en lugar de la serie (~22,7 / ~20,2).
  Eso pide saber qué protege esa espera: si el arranque de N+1 escribe algo que la cola de N lee.
  El juego alterna dos estructuras por fotograma (las dos etiquetas del culling), una pista de
  que sus datos por fotograma van por duplicado.

### Núcleos apartados para el port (2026-12-18, descartado)

¿Le quita el port CPU al juego mientras produce la parte 2? Hilos del port en las CPU lógicas
10-15 (`DS_NATIVE_AFFINITY=fc00`, el recorrido en su núcleo 14-15) y el juego en las 0-9
(`DS_GUEST_CPUS=1023`), frente al reparto por defecto. Vistas sin límite, DLSS Calidad, líneas
temporales de 30 fotogramas por vista, en orden C, S, S, C (`local-data/cpu-sep-runs.txt`),
medianas de 203 fotogramas:

| | Control -191227 / -192526 | Apartados -191640 / -192057 |
| --- | --- | --- |
| Fotograma | 22,67 / 22,27 | 26,44 / 25,83 |
| El juego produce la parte 2 | 7,47 / 7,23 | 9,12 / 9,35 |
| Última entrega → grabada | 3,76 / 3,57 | 5,14 / 4,71 |
| Grabada → terminada en GPU | 7,63 / 7,76 | 8,07 / 7,93 |
| GPU ocupada | 19,20 / 19,13 | 19,01 / 18,95 |

Con 10 CPU lógicas para sus 13 trabajadores, el juego tarda ~1,9 ms más en la parte 2. Con 4 para
sus hilos (más el núcleo del recorrido), el port tarda ~1,3 ms más en la última entrega. Compartir
todas las CPU es mejor que apartarlas. Se descarta esta línea; el reparto por defecto se queda.

### ¿Puede ir el arranque del fotograma N+1 antes que el DLSS y la interfaz del N? (2026-12-18, no)

Cuando el ejecutor graba el arranque gráfico de N+1 (hasta la etiqueta del culling), a la GPU le
queda aún la cola de N. Mediana del tramo ocupado por delante, que incluye ~1,4 ms del propio
arranque: 4,76 ms en Calidad (-141744) y 2,15 en Ultra Rendimiento (-142138). Ponerlo antes del
DLSS, el posproceso a tamaño de salida y la interfaz de N (~2,4 ms) adelantaría la etiqueta que
espera la CPU unos 1,5-2,5 ms en Calidad. Eso pide que los dos tramos no compartan memoria.

**Censo nuevo** (`DS_NATIVE_HAZARD_CENSUS=<flip del recorrido>[:<flips>]` o la orden de control
`native hazard`; apagado por defecto). En cada dispatch y draw recorrido anota:
- los rangos de búfer leídos y escritos y las cargas escalares;
- las bases de las imágenes muestreadas y escritas;
- los render targets de color y profundidad, los argumentos indirectos y los índices;
- las escrituras de etiquetas, las copias y rellenos DMA, los inicios de envío y los flips.

Lo escribe en `hazard-<flip>.tsv` del run. `scripts/hazard-census.py` separa dos tramos en el
orden del recorrido y lista sus solapes:
- A: de N, del dispatch del TAA del juego (donde entra DLSS) al flip;
- B: de N+1, del flip a la etiqueta del culling.

Sesión -193211 (vistas 2, 6 y 15, Calidad sin límite), los tres censos iguales:
- A tiene ~1.300 filas y B ~5.500. Hay 162-184 solapes, todos en búferes, ninguno en imágenes ni
  render targets.
- B escribe lo que A lee: `9bd4e2b821404a17` escribe en B un bloque de constantes en
  0x100ed7fcb0 (+0x2d0). Lo leen 11 programas de draws de A, la interfaz y el posproceso a tamaño
  de salida. El mismo programa escribe ese bloque también en A. Toca además
  0x1008880000, 0x1007b00000 (4 MiB) y 0x10090b0000.
- B lee lo que A escribe: `a451ee412d10a29e` lee en B 126-138 rangos de 0x1008880000 que A
  escribe.

Conclusión: el juego reutiliza, de un fotograma al siguiente, búferes que escribe la GPU (un
bloque de constantes por pase, sin duplicar). Para que valgan, cuenta con que su cola gráfica va
en orden. Adelantar el arranque de N+1 a la cola de N, en la misma cola de Vulkan o en otra en
paralelo, haría que la interfaz de N leyera constantes de N+1. Se descarta sin prototipo.
Renombrar esos búferes en el port sería un cambio de fondo en la memoria espejo, sin una cota
que lo justifique.

## Proyecto de shaders, fase 0: el banco (2026-12-18/19)

### 0a. A/B dentro de una sesión

- `DS_NATIVE_PROG_TIMER=<hash>+…` (`tail`: los nueve programas caros de la cola): dos marcas de
  tiempo de la GPU alrededor de cada dispatch de esos programas y el tiempo ocupado de la GPU por
  flip, a `prog-timer.tsv` del run.
- `DS_NATIVE_FORM_ALT=<n>,<n>,…`: la forma cambia cada flip, la lista de ida y vuelta
  (0,1,1,0,…). Cada variante cae en un flip par y uno impar de cada ronda y en el mismo instante
  medio. `native set formalt 0|1` la para y la reanuda.
- Formas nuevas: `same` (ningún cambio, para el A/A), `fma` (sin `NoContraction`), `nonan` (sin
  `SignedZeroInfNanPreserve`), `roots` (recíprocos y raíces a partir de 1/raíz aproximada). Un
  cambio puede ser de un solo programa: `noguards@<hash>`. No tocan el traductor: se aplican al
  SPIR-V ya traducido, y la caché de traducciones sigue valiendo.
- `scripts/prog-ab.py <run> --names …`: diferencias emparejadas por ronda, por programa y vista,
  con su intervalo.

Comprobación (-232547, 7 vistas, 20 s cada una, 693 rondas de 12 flips):
- A/A: 0,006 ms como mucho (`7761ec896045ec47`, el ruidoso); el resto, ≤0,001. Pedido: <0,01.
- `noguards` en `b65ee39a31c6fa92`: −0,061 ms. En el plan 1 daba −0,06.
- La GPU ocupada por flip entera tiene un ruido de ±0,04 ms.

### 0b. Detector de glitches

`perf-run.ps1 -Route 1-1 -RouteViews -RouteAbShots <formas>` saca en cada vista, en la forma de
control, en cada forma pedida y otra vez en la de control, 3 capturas fijas y 3 durante un giro de
cámara de 24°. `scripts/glitch-check.py <run>` compara cada forma con los dos controles de su misma
sesión. Alarmas: puntos negros o brillantes, colores imposibles, manchas, exposición y parpadeo.
Lo que cambia solo (fuego, niebla, agua) lo dan los dos controles entre sí.

Comprobación (-233858, 7 vistas, 294 capturas):

| Forma | Vistas con alarma |
| --- | --- |
| A/A | 0 de 7 |
| `nolock` en los 7 programas de exposición (fallo conocido) | 6 de 7: 13-80 puntos de brillo de 255 |

Los umbrales se ajustaron una vez con estas mismas capturas: la vista 6 oscila sola y daba una
falsa alarma en el A/A. La vista que no marca el fallo conocido es la 10.

### 0c. Qué es cada programa caro

De la biblioteca de shaders del juego (`native-compile --find ""`):

| Programa | Pase del juego |
| --- | --- |
| `b65ee39a31c6fa92`, `bf0460d47979f8d3` | iluminación directa (`runtimelightingcompute`) |
| `61c638df4c69edb5`, `a91aab21188b3a2a` | iluminación indirecta por octree (`girender_ambient`) |
| `cb83739fea041817` | niebla volumétrica (`fogscatter`) |
| `7761ec896045ec47` | actualización de las sondas de iluminación indirecta (`giupdate_renderprobes`) |
| `923c122b30d4a7d1` | reflejos por sondas (`iblfullscreen`, especular) |
| `52d0f685f98e5777` | sombras ambientales (`ambientshadows`) |
| `3dfa62e0bca80b80` | TAA del juego (`temporalaa`) |
| `3b31ceed6871c6c3` (draw) | composición de la interfaz (`shaderuicompose`) |
| `8c3e2137be9ee141` (draw) | material PBR de la geometría |

## Proyecto de shaders, fase 1: lo que costaba la traducción (2026-12-19)

### Interruptores de precisión, con el A/B en sesión

ms de GPU por fotograma frente al control, media de 7 vistas (-232547, -000218):

| Cambio | Suma de los 9 programas | Resultado |
| --- | --- | --- |
| FMA (sin `NoContraction`) | −0,13 | aceptado en cómputo y píxeles |
| Sin conservar NaN | 0,00 | descartado: no cuesta nada |
| Sin guardas por carril (`noguards`) | −0,13 (empeora el TAA: +0,018) | no hace falta: por carril no las hay |
| Recíprocos y raíces aproximados (`roots`) | +0,06 | descartado: el driver ya usa la forma corta |
| Sin lockstep (`nolock`) en todos | −0,57 | con glitch; ver abajo |

FMA no se aplica a los vértices: dos pases pueden colocar el mismo vértice con programas distintos
y a dos profundidades.

### Por carril sin glitch

`nolock` en la niebla (`cb83739fea041817`) quitaba la niebla de una franja en el borde derecho. La
causa: el compilador del juego reduce un valor en toda la ola (OR, mínimo o máximo), con todos los
carriles encendidos, y lee el resultado en los carriles 31 y 63. Traducido por carril, el que ya
salió del código (fuera de la imagen) no está y se leía 0: el grupo entero perdía sus luces.

- Arreglo (`crates/rdna/src/translate/reduce.rs`): el patrón se reconoce y se emite una sola
  reducción de subgrupo sobre los carriles presentes. Cada mitad de la ola hace la suya, que es lo
  que el programa comprueba después carril a carril.
- La LDS que solo guarda registros (`ds_write_addtid`) pasa a ser privada de cada invocación.
- Regla automática, `rdna::translate::per_lane_exact`: solo pasan los programas que dan lo mismo.
  157 de los 8.921 de cómputo de la biblioteca (`native-compile --per-lane` da el motivo de los
  demás). Pasan los dos de iluminación, los dos de GI, la niebla y las sondas.
- No pasan `923c122b30d4a7d1` y `52d0f685f98e5777`: se pasan listas de luces entre carriles por la
  LDS. Por carril ganarían ~0,11 y ~0,04 ms, pero con carreras.

### El registro de cada orden como búfer uniforme

`native-gpu pipe-stats --code` y `scripts/sass.py` sacan el código máquina de un programa de la
caché del driver, sin Nsight ni la app elevada. En `a91aab21188b3a2a`, 220 de ~3.060 instrucciones
eran lecturas sueltas de constantes de la memoria de vídeo, cada una con su dirección y su
comprobación de límites. El registro de cada orden (datos del programa, constantes, descriptores)
se leía del anillo como búfer de almacenamiento.

- Ahora se enlaza en cada dispatch y en cada draw como búfer uniforme con desplazamiento dinámico
  (`exec::record_ubo`). NVIDIA lee esas palabras como operandos.
- Quedan fuera las series de dispatches agrupados y los draws unidos con tabla: leen varios
  registros en una orden.

Los tres cambios juntos (-004052, A/B en sesión): −41 y −57 % los dos de GI, −47 % la niebla,
−19 % las sondas, −13 y −18 % los de iluminación. Unos −1,07 ms en los diez programas.
`scripts/glitch-check.py`: ninguna alarma en 6 vistas, tampoco en el A/A.

Cuidado al medir: las formas desagrupan las series. `70a0b2657f6ae89e` (culling, ~130 dispatches)
pasó de 0,24 a 17,9 ms al incluirlo en `DS_NATIVE_FORM_PROGS`.

### Por defecto en NVIDIA, sesiones completas

`DS_NATIVE_UBO`, `DS_NATIVE_LANES` y `DS_NATIVE_FMA` (`=0` los quita). La preparación de shaders
se repite una vez (~23 min en frío en este PC).

Tres parejas alternadas en cada ruta, DLSS Calidad, límite 2 (sin límite). Listas en
`local-data/fase1-runs.txt` y `fase1-walk-runs.txt`. V: sin los tres cambios; N: con ellos.

| | V | N |
| --- | --- | --- |
| Vistas: fps (fotogramas / tiempo) | 40,1 | 42,5 |
| Vistas: fotograma medio | 24,96 ms | 23,56 ms |
| Vistas: p99 medio | 37,0 ms | 36,0 ms |
| Caminando: fps | 44,6 | 47,6 |
| Caminando: fotograma medio | 22,42 ms | 21,03 ms |
| Caminando: p99 medio | 46,9 ms | 41,4 ms |

- Las seis parejas mejoran: −1,0 a −2,0 ms en vistas, −0,6 a −2,4 caminando.
- Cola del fotograma (`gprof-tail.py`, dos sesiones de cada): 9,88 a 8,50 ms con perfil. Dispatches
  5,51 a 4,32; draws 0,93 a 0,82. El arranque del fotograma siguiente, 1,56 a 1,32.
- Capturas: N y V difieren lo mismo que dos sesiones iguales entre sí; ni puntos sueltos ni colores
  nuevos. Ningún `DEVICE_LOST`, cierre ni fallo de DLSS en las 6 sesiones N.
- Un parón de 3,6 s en una sesión N (-020749, tramo 22), el único de más de 1,5 s en 38 sesiones
  caminando. Todo estaba ocioso (GPU, ejecutor, sin pipelines en marcha) y coincide con un
  mantenimiento de Windows (Service Control Manager, 02:13:16 a 02:13:46). Causa probable, no
  demostrada: vigilar si vuelve.
- Sin probar: una sesión con la caché de pipelines vacía, otras zonas del juego y otras tarjetas.

## Proyecto de shaders, fase 4 (2026-12-19)

### El registro como búfer uniforme en lo que faltaba: sin efecto en los fps

- **Draws unidos** (~2.450 draws en ~390 multi-draws por fotograma): el registro de píxeles es el
  mismo para todos los de un multi-draw, así que su etapa es la de un draw suelto. La de vértices
  sigue leyendo el anillo con su tabla.
- **Series de dispatches** (`Spec::sgpr_ubo` 3, una ventana de 64 KiB del anillo): 0,94 a 0,92 ms
  en todos los programas agrupados. No compensa el código; retirado
  (`local-data/patches/fase4-ventana-uniforme-series.patch`).
- **Tabla de cada serie:** reservaba y copiaba 8 KiB para unas 15 entradas, 160-220 veces por
  fotograma. Con 256 entradas, 1-1,5 MiB menos de copia del anillo por fotograma en las vistas
  cargadas (9,9 a 8,7).
- Corregido: si el anillo daba la vuelta al reservar la tabla, el command buffer de la serie ya se
  había enviado y la serie se perdía. Visto al leer el código, no en partida.

Tres parejas en vistas (`local-data/fase4-runs.txt`, con la ventana): 42,7 / 42,7 / 41,4 fps sin el
cambio y 41,6 / 40,9 / 42,6 con él. En v08, v10, v13 y v15 son iguales; v01, v02 y v06 dependen de
si la VRAM pasa del 90 % (3 de 3 sesiones con el cambio y 1 de 3 sin él; 5 de 6 en las parejas de
la fase 1, con y sin sus cambios).

### Lecturas escalares enteras y en grupos en los programas por carril

El código máquina de `b65ee39a31c6fa92` tenía 125 lecturas de 32 bits y ~900 instrucciones de
límites y direcciones. Las lecturas enteras y en grupos (`Spec::lean_loads`, `smem_groups`) solo se
activan en los programas en un subgrupo o `per_lane`: los 157 pasados a por carril en 600da3d7 las
habían perdido.

A/B en sesión (-100508, 519 rondas, 7 vistas):

| Programa | Enteras y en grupos | Enteras sin grupos |
| --- | --- | --- |
| `b65ee39a31c6fa92` (0,858 ms) | −0,142 (−16,5 %) | +0,126 |
| `bf0460d47979f8d3` (0,161 ms) | −0,023 (−14 %) | +0,027 |
| `7761ec896045ec47` (0,345 ms) | −0,001 | +0,044 |
| `cb83739fea041817` (0,331 ms) | 0 | +0,024 |
| Los otros seis | 0 | 0 |

- Por defecto en esos programas (`spec.smem_wide` en `cs_spec`).
- `glitch-check.py` (-101154): una alarma de exposición en v06, igual en el A/A. Ninguna propia.
- Lo mismo en los draws: 2,57-2,59 ms con ellas y 2,52-2,59 sin ellas. Descartado.

### Nivel suave de presión de VRAM: muchos menos tirones

Con la VRAM sobre el 90 % del presupuesto (6.410 de ~7.123 MB) se vaciaba un slab de imágenes cada
15 flips aunque tuviera texturas en uso; rehacerlas daba fotogramas de 60-75 ms en v01, v02 y v06.
Ahora, hasta el 96 %, solo se vacían slabs sin texturas usadas hace poco
(`DS_NATIVE_DRAIN_SOFT_PCT`, 96 por defecto; 0 = lo de antes). Por encima del 96 %, o si el driver
niega memoria, todo sigue como antes.

Tres parejas alternadas en cada ruta, el mismo binario (`local-data/fase4c-runs.txt`):

| | Antes (0) | Nivel suave (96) |
| --- | --- | --- |
| Vistas: fps | 42,9 / 44,1 / 41,8 | 43,4 / 43,3 / 44,1 |
| Vistas: tirones por sesión | 251 / 109 / 253 | 96 / 86 / 95 |
| Vistas: p99 medio de v01 / v02 / v06 | 44,5 / 37,6 / 54,3 ms | 33,5 / 25,2 / 41,8 ms |
| Vistas: peor p99 de una vista | 54,5 / 45,9 / 75,0 ms | 42,0 / 42,0 / 41,5 ms |
| Caminando: fps | 51,7 / 48,9 / 44,9 | 51,2 / 49,2 / 49,4 |
| Caminando: tirones por sesión | 115 / 408 / 623 | 65 / 63 / 86 |
| Caminando: p99 mediano | 25,4 / 50,0 / 58,5 ms | 29,0 / 25,4 / 25,5 ms |
| Caminando: fotogramas en un vblank | 88,8 / 81,9 / 78,1 % | 89,3 / 87,9 / 87,7 % |
| Pico de VRAM sobre el presupuesto | 87,2-91,7 % | 89,6-91,8 % |

- Los fps medios no se separan del ruido en ninguna ruta. Lo que cambia es la regularidad: las
  sesiones malas de antes no aparecen en las seis del nivel suave.
- La VRAM nunca pasó del presupuesto. Ningún `DEVICE_LOST`, cierre ni fallo de DLSS en las 12;
  capturas de las vistas sin diferencias propias.
- Sin probar: el tramo por encima del 96 % con el nivel suave puesto (ninguna sesión llegó),
  texturas completas en 8 GB y otras zonas del juego.

## Proyecto de shaders, fase 2: las opciones internas del juego (2026-12-19)

`perf-run.ps1 -RouteOptions` y `scripts/options-ab.py` alternan cada opción con el valor del juego
dentro de una sesión, dos veces por vista. Las direcciones de las 486 opciones encontradas en el
ejecutable quedan en `local-data` (`DS_CONVAR_FILE`). Primera pasada, 28 opciones en v01, v06 y v10
(-120033); la base repite con una desviación de 0,14-0,32 ms. Casi todas son cotas (el sistema
apagado entero), no propuestas:

| Opción | Media (ms) | v01 | v06 | v10 |
| --- | --- | --- | --- | --- |
| `r_enableCascadeShadows=0` (sin sombras del sol) | −2,25 | −0,80 | −3,38 | −2,57 |
| `r_projectedDecalEnable=0` (sin calcomanías) | −1,18 | −1,95 | −3,30 | +1,70 |
| `GIEnableUpdates=0` (luz indirecta congelada) | −0,88 | −0,88 | −0,80 | −0,97 |
| `fog_enable=0` | −0,78 | −1,12 | −0,88 | −0,35 |
| `GIEnableRender=0` | −0,51 | −0,45 | −0,60 | −0,47 |
| `sunShadowMaxDistance=100` (de 250) | −0,27 | −0,27 | −0,07 | −0,47 |
| `r_bloomEnable=0` | −0,23 | −0,17 | −0,20 | −0,32 |

El resto queda entre −0,16 y +1,03: teselación, viento, agua, sombras de contacto, desenfoques,
iteraciones de reflejos y cómputo asíncrono no ganan. El juego ya usa los valores de su modo
Rendimiento en teselación y cascadas. Ninguna opción se activa: ni apagando sistemas enteros se
llega a 16,7 ms. Queda sin probar una segunda pasada con reducciones suaves.

### Lo que cuestan las calcomanías no es GPU: el juego espera en la parte 2

En v06 (perfil de GPU y línea temporal, -124648 con ellas y -125115 sin ellas) los draws bajan solo
0,5 ms, pero la segunda parte del juego pasa de 15,0 a 7,3 ms.

- `jobtrace on|off` y `scripts/title-jobs.py`: cada trabajo del juego con su hilo y sus tiempos. En
  la parte 2 hay 1,8 / 1,9 / 3,3 / 2,7 / 2,6 ms por fotograma (v01, v02, v06, v10, v15) sin ningún
  trabajo en marcha. Es una segunda espera a la GPU dentro del fotograma.
- En el fotograma mirado a mano, la espera acaba con un dispatch de la cola 0x30, cuya etiqueta ya
  estaba cumplida 3,9 ms antes: iba detrás de una orden gráfica de 54.912 palabras.
- Descartado adelantar esas colas (partir la orden gráfica en sus etiquetas): de los huecos, lo
  evitable es como mucho ~1,0 ms en v06 y menos de 0,1 en las otras cuatro. No se hizo prototipo.

### Los hilos ociosos del juego estorban a los que trabajan: siesta con centinelas

Los 13 hilos de trabajos del juego, sin nada que hacer, miran la cola y duermen 0,2 ms (`jobidle`).
Alternando los ajustes en sesión:

| Ajuste | Media (ms) | Nota |
| --- | --- | --- |
| Sin dormir (`job_idle=0`) | +16,06 | v01, v06, v10 |
| Mirar 3 ms antes de dormir (`job_idle=3000`) | +3,10 | ídem |
| Dormir 10 ms (`job_sleep=10000`), todos | +0,04 | 7 vistas: −1,95 en v06, +0,4 a +0,7 en v02, v08, v10 y v13 |
| Despertar al crear o liberar un trabajo, solo | −0,04 | 7 vistas |
| Siesta de 10 ms, 3 centinelas, sin despertar | −0,27 | +0,1 a +0,2 en v08, v10 y v13 |
| **Siesta de 10 ms, 3 centinelas y despertar** | **−0,27** | v06 −0,75; la peor, v08, +0,03 |

La primera medida de "dormir 10 ms" (−0,79) era de cuatro vistas, sin las ligeras: no valía.

Por defecto la última (`DS_JOB_NAP=10000`, `DS_JOB_SENTINELS=3`, `DS_JOB_PUSH_WAKE=1`; con
`DS_JOB_NAP=0 DS_JOB_PUSH_WAKE=0` queda como antes). Dos ganchos nuevos en el juego: donde mete un
trabajo en la cola y donde un contador libera uno. Los centinelas siguen mirando cada 0,2 ms porque
hay trabajos que esperan un valor en memoria y nada avisa de ellos.

Caminando, tres parejas alternadas (`local-data/siesta-runs.txt`):

| | Antes | Siesta |
| --- | --- | --- |
| fps | 50,8 / 48,8 / 49,3 | 54,2 / 52,0 / 49,8 |
| Fotogramas en un vblank | 86,2 / 85,9 / 85,8 % | 87,6 / 93,4 / 90,1 % |
| p99 mediano | 29,0 / 28,8 / 28,9 ms | 29,1 / 25,3 / 28,9 ms |
| Tirones | 67 / 103 / 62 | 94 / 80 / 64 |

Mejoran las tres parejas (+3,4, +3,2 y +0,5 fps). Los tirones no cambian. Sin probar: procesadores
con otro número de núcleos y otras zonas del juego.

**Corregido el 2026-12-22: la siesta cortaba el sonido.** El juego mezcla el audio en estos mismos hilos,
en bloques de 5,3 ms, y con los demás en siesta de 10 ms llegaba tarde. En las pruebas de arriba, sin siesta hubo
0, 6 y 0 cortes por minuto; con ella, 537, 777 y 88 (no se miró entonces). Una partida del usuario
tuvo 26 s de silencio en 99. Ahora nadie duerme la siesta si la cola de audio baja de dos tercios
(`audio::running_low`). Cortes por sesión, con `local-data/audio-table.py`:

| Caminando por 1-1, 2026-12-22 | fps | Fotogramas a 60 fps | Cortes/min |
| --- | --- | --- | --- |
| Siesta con la regla, sin FG | 53,2 | 70,2 % | 0 |
| Sin siesta, sin FG | 52,9 | 65,6 % | 2 |
| Siesta con la regla, con FG (2) | 43,4 / 42,1 | 8,7 / 1,0 % | 0 / 0 |
| Sin siesta, con FG | 42,3 | 0,6 % | 0 |

Con FG el día 20 daba 45,7-46,5 fps. Hoy la GPU trabaja ~1 ms más por fotograma, también sin siesta: no es por la
regla; causa sin buscar. Una sola pareja sin FG: la ganancia de la siesta no se puede volver a medir con ella.

### Luz indirecta: las sondas, en uno de cada dos fotogramas

La actualización de las sondas cae entera en la cola del fotograma (`7761ec896045ec47` y los
programas de selección). El juego ya la reparte entre fotogramas. `convar <opción> every:<n>` pone
una opción a "no" en la copia de los ajustes que el juego hace al empezar cada fotograma
(`dispmode::hook_snapshot`), así que cada fotograma ve un solo valor.

7 vistas, en sesión (-152556, base con desviación de 0,06-0,31 ms):

| Cada | Media (ms) | Por vista |
| --- | --- | --- |
| 2 | −0,43 | −0,28 a −0,58 |
| 3 | −0,54 | −0,30 a −0,90 |
| 4 | −0,58 | −0,40 a −0,85 |
| Nunca | −0,79 | −0,55 a −0,95 |

Por defecto cada 2 (`DS_GI_EVERY=1` como el juego): decisión del usuario. Comparó las dos en
partida con una tecla (-161708, 11 cambios) y no notó diferencia. El rebote de la luz tarda el doble
en seguir un cambio.

Caminando no se ve diferencia, con cinco sesiones válidas de seis: 51,5 y 52,4 fps como el juego
(-162352, -165342); 52,0, 52,0 y 50,7 cada 2 (-163118, -163712, -165939). Sin errores del port. En la
sexta (-164311, como el juego) la ruta no pasó del menú y el juego repitió el vídeo de inicio.

Otras sustituciones miradas con el perfil de las 7 vistas (-151726) y descartadas o pendientes:
- ordenación de partículas (`50fef57139662162`, 0,32 ms): nada en la cola, no acorta el fotograma;
- relleno de memoria (`9bd4e2b821404a17`, 0,31 ms): solo 0,10 en la cola;
- ordenación del histograma de exposición (`b7e3163eb143e89c`, 17 pasadas): 0,12 en la cola, pendiente;
- `923c122b30d4a7d1` y `52d0f685f98e5777` por carril: cota de 0,14 y 0,05 ms con una forma
  incorrecta; no compensa el riesgo.

### Caídas al mirar lejos: el tamaño en pantalla con que el juego decide qué dibuja

El juego decide el nivel de detalle de cada objeto, y si lo dibuja, por los píxeles que ocupa,
contados con una altura de pantalla fija: `r_forceViewportHeightForPixelSizeCalc`, 1080. Bajarla
hace que los objetos lejanos pasen antes a su versión sencilla o desaparezcan. En sesión, las cinco
vistas más abiertas (-170546; base v01 26,44, v02 20,05, v06 35,18, v13 16,79, v15 20,89 ms, con
desviación de 0,09-0,13; el control A/A da +0,01):

| Opción | Media (ms) | v01 | v02 | v06 | v13 | v15 | Imagen |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `r_pixelSizeOverrideEnable=1`, 10 | −3,96 | −4,75 | −3,47 | −7,12 | −1,90 | −2,55 | muros toscos, parapetos que faltan |
| altura 540 | −3,01 | −4,05 | −1,55 | −6,80 | −0,83 | −1,80 | agujero en la ladera, valla disuelta, hiedra |
| altura 720 | −1,97 | −2,98 | −0,82 | −4,17 | −0,75 | −1,10 | faltan cajas y barriles lejanos |
| `r_pixelSizeOverrideEnable=1` (35) | −1,84 | −2,10 | −1,78 | −2,95 | −0,72 | −1,65 | como la de 10 |
| `r_fadeOutInstanceOverDistance=5` (de 15) | −0,47 | −0,57 | −0,18 | −1,30 | −0,03 | −0,30 | por mirar |
| `sunShadowMaxDistance=150` (de 250) | −0,17 | −0,15 | −0,15 | −0,25 | −0,05 | −0,25 | |
| `r_virtualGeometryFadeMultiplier=0.5` | −0,08 | −0,18 | 0,00 | −0,15 | +0,03 | −0,12 | |
| `r_ModelFadeOutOverrideEnable=1` | +0,77 | +0,80 | +0,50 | +1,60 | +0,15 | +0,80 | |

Es la primera palanca que acorta mucho justo las vistas lentas. Descartadas por la imagen 540 y
`r_pixelSizeOverrideEnable`.

Valores intermedios en las 7 vistas (-173329; medias): 960 −0,29, 900 −0,69, 840 −0,92, 780 −1,29,
720 −1,50 ms; con `r_fadeOutInstanceOverDistance=5`, 840 da −1,42 pero quita parapetos. Caminando, dos
parejas con 720: 50,7 y 52,1 a 53,7 y 51,5 fps; fotogramas en un vblank 88,2 y 84,4 a 96,1 y 89,8 %.
**La opción del juego no vale**: con 780 y 720 la sala en penumbra de v08 sale iluminada.

La escala se calcula una vez por fotograma (eboot+0xa11aae) y la lee cada vista (vigilada por
hardware, -183212): el recorte en CPU (eboot+0xaaec0c, y eboot+0xab4760 para la cámara) y las
constantes de cada vista, que usa el recorte en GPU (eboot+0xa03d0e). `viewscale.rs` la cambia solo en
las partes que se pidan (`tune far_lines`, `far_parts`). Con 720 (-183804):

| Parte | v01 | v06 | v08 | Sala de v08 |
| --- | --- | --- | --- | --- |
| Todas (63) | −2,82 | −3,75 | −0,58 | iluminada |
| Cámara, CPU y GPU (3) | −2,93 | −4,05 | −0,55 | iluminada |
| Cámara en CPU (1) | −0,90 | −0,65 | −0,50 | iluminada |
| **Cámara en GPU (2)** | **−2,40** | **−3,28** | +0,10 | **como el juego** |
| Sombras (12) | +0,05 | −0,15 | −0,05 | como el juego |

La luz la cambia el recorte de la cámara en CPU, no las sombras (hipótesis previa, falsa).

Solo el recorte en GPU, 7 vistas (-185154):

| Líneas | Media (ms) | v01 | v02 | v06 | v08 | v10 | v13 | v15 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 900 | −0,41 | −0,78 | −0,08 | −1,60 | +0,05 | 0,00 | −0,05 | −0,40 |
| 840 | −0,62 | −1,30 | −0,30 | −2,18 | +0,10 | 0,00 | −0,10 | −0,57 |
| **780** | **−0,85** | −1,82 | −0,50 | −2,85 | +0,10 | +0,03 | −0,17 | −0,75 |
| 720 | −0,93 | −1,97 | −0,58 | −3,28 | +0,15 | +0,12 | −0,15 | −0,83 |

Desde 840 se ven dos detalles: un fuego lejano sin su pedestal (v06) y un hueco pequeño entre rocas
(v01). Por defecto 780 (`DS_FAR_LINES=1080` como el juego): decisión del usuario, vistas las capturas.

Caminando, tres parejas alternadas (`local-data/far-runs.txt`): 51,4, 51,0 y 52,2 fps como el juego;
52,5, 51,0 y 52,1 con 780. No se separan. Sin errores del port.

### Qué frena las vistas lejanas, ya con 780 (2026-12-19)

Líneas temporales de v06 (-195837) y v01 (-200100), 59 fotogramas cada una, ms por fotograma
(medianas):

| | v06 | v01 |
| --- | --- | --- |
| Fotograma | 32,7 | 26,6 |
| GPU parada | 15,2 | 10,8 |
| ... esperando al port | 9,5 (recorrido 5,1) | 6,2 (recorrido 0) |
| ... con trabajo ya enviado | 4,3 | 3,8 |
| ... esperando al juego | 0,9 | 0,4 |

v06 lleva 16.272 draws por fotograma en el recorrido (18,4 ms), 8.348 tras unirlos y 6.731
dispatches. Acelerar solo el recorrido no acortaba v06 (2×2 del 2026-12-18); menos objetos sí.

Opciones de culling del juego, 7 vistas en sesión (-200321):

| Opción | Media | v01 | v02 | v06 | v08 | v10 | v13 | v15 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `doIndexBufferCulling=0` | −0,81 | −2,72 | +0,32 | −1,75 | −0,68 | +1,07 | −1,00 | −0,95 |
| la misma y la de las sombras | −0,81 | −2,88 | +0,25 | −1,62 | −0,60 | +1,08 | −0,90 | −1,00 |
| `doSunShadowIndexBufferCulling=0` | +0,03 | | | | | | | |
| `cullZeroIndexIndirectCalls=1` | +0,20 | +0,90 | +0,03 | +0,12 | +0,03 | +0,12 | +0,03 | +0,15 |

**`doIndexBufferCulling=0` por defecto** (`DS_INDEX_CULL=1` como el juego). Solo quita triángulos que
no se ven. Medido otra vez porque el port ha cambiado desde la fase 1c:

| Vistas, una sesión cada una | v01 | v02 | v06 | v08 | v10 | v13 | v15 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Con el recorte (-202023), ms | 25,39 | 20,12 | 32,95 | 15,96 | 19,38 | 16,94 | 20,45 |
| Sin él (-202358), ms | 25,20 | 20,08 | 32,29 | 15,30 | 18,83 | 16,58 | 20,44 |

| Caminando, tres parejas (`local-data/ic-runs.txt`) | Con el recorte | Sin él |
| --- | --- | --- |
| Fotogramas a 60 fps (%) | 50,6 / 60,1 / 44,6 | 63,9 / 66,7 / 59,7 |
| fps | 52,0 / 54,0 / 51,3 | 53,6 / 54,1 / 53,2 |
| Fotogramas de menos de 25 ms (%) | 91,1 / 95,1 / 92,4 | 91,6 / 86,1 / 90,3 |
| Tirones | 57 / 58 / 61 | 84 / 79 / 67 |

Suben los tirones contados: la cuenta es relativa a la mediana, que baja, pero también hay algún
fotograma más por encima de 25 ms. Pendiente de mirar. Al cambiar la opción en sesión v10 empeoraba
(+1,07) y v01 ganaba 2,7; entre sesiones no: los cambios en caliente de esta opción no son fiables.

### Reducciones suaves de efectos: ninguna gana (2026-12-19, 7 vistas, `suaves-1`)

`sunShadowMaxDistance=150` −0,16; `r_enableAmbientShadowing=0` −0,04; la de luces locales −0,03;
`GIEnableMultiBounce=0` −0,01; `r_ssrRoughnessConeEnable=0` +0,02; `loadfilter` del port +0,10;
`r_enableLightOcclusionCulling=0` +0,21 ms. `r_enableIBLOcclusion`, `r_enableAmbientShadowingReflectionOcclusion`
y `GIUpdateNumIteraions` ya estaban en ese valor. Línea cerrada.

Los fotogramas tarde en las zonas rápidas caminando (`DS_PACE_TRACE=2`, -211852, `local-data/late.py`):
el juego entrega cada ~17,1 ms y cada 6-20 fotogramas uno sale un refresco tarde; los de 25 ms caen en
los giros de cámara de la ruta. No hay un fallo periódico del port.

### Cerrojos y reservas de memoria en las funciones de dibujo del port (2026-12-19)

Muestreo propio de los hilos en v06 (`DS_PROFILE_GUEST=1`, -220326; las muestras cada 14 ms, contadas
por hilo despierto): los trabajos del juego que emiten los draws suman ~8,4 ms por fotograma entre
todos los hilos, ~5,4 de ellos en `sceAgc*` del port. Cada draw tomaba dos cerrojos globales con una
tabla hash, solo para no repetir una línea del log, y cada `SET_SH_REG` pasaba por un `Vec`. Ahora,
lecturas atómicas y los paquetes escritos en su sitio (`Once`, `emit_with` en `agc_cmd.rs`).

Ejecutables alternados (`local-data/cerrojo-runs.txt`), dos sesiones de vistas cada uno: v01 +0,21,
v02 0,00, v06 −0,42, v08 −0,30, v10 −0,17, v13 −0,23, v15 −0,37; media −0,18 ms. Caminando, tres
parejas: 62,9 % de fotogramas a 60 fps antes y 60,5 % después, 53,7 y 53,0 fps: dentro del ruido. Se
queda por ser menos trabajo con las mismas órdenes, no por los fps.

## Frame Generation x2 en 8 GB (2026-12-20)

El port ya traía DLSS Frame Generation (y la de FSR en otras tarjetas), sin ejecutar nunca en este PC.
Con texturas reducidas, DLSS Calidad y límite de 60 fallaba de tres maneras:

**1. DLSS se apagaba y la sesión se hundía (-001050).** Al rozar el presupuesto, Streamline devuelve
`eWarnOutOfVRAM` (39) en vez de `eOk` *después* de evaluar bien (`commonInterface.cpp`, público). El port
lo tomaba como fallo: TAA del juego a 4K, 8,4 GB y 2 fps. Ahora es un éxito con aviso. Vale también sin
FG: era la causa de las caídas a TAA con texturas completas.

**2. Pérdida de la GPU.** Lectura de una dirección imposible, casi siempre al cargar el nivel y con los
mismos programas en marcha. Arranques cortos:

| | Pérdidas |
| --- | --- |
| Por defecto | 9 de 15 |
| `DS_NATIVE_UBO=0` (sola o con los otros dos) | 0 de 15 |
| `DS_NATIVE_LANES=0` | 1 de 9 |
| Por defecto, con lectura uniforme explícita en cada barrera | 1 de 1 |

Los registros como búfer uniforme (600da3d7) no conviven con DLSS-G; por qué, sin saber. Arrancando con
FG los registros van como búfer de almacenamiento (`gpu::ubo_default`). Si se activa en partida, espera
al siguiente arranque y lo avisa. La clave de la preparación de shaders cambia con FG: se repite.

**3. Memoria por encima del presupuesto toda la sesión** (7,0-7,5 de 7,0 GB; 230-895 drenajes, 41 fps
propios, 150-940 tirones). FG ocupa ~1,1-1,3 GB. Dos recortes sin cambio de imagen:
- Los slabs de imágenes, de 256 a 64 MiB: ~1,0 de 2,5 GB no tenían nada. **Se queda.**
- La hoja de la interfaz del juego (0x1193b00000, 4096x4096x5 RGBA8 de un nivel, 320 MiB, llena al 90 %)
  en memoria del sistema. Con los slabs pequeños no hace falta y cuesta +0,83 ms con FG y +0,57 sin él
  (7 vistas, dos sesiones de cada, `local-data/atlas-runs.txt`). **Retirada**
  (`local-data/patches/hoja-en-ram.patch`).

| Caminando con FG x2 | fps propios | Tirones | Drenajes | Pico de VRAM |
| --- | --- | --- | --- | --- |
| Solo 1 y 2 arreglados (4 sesiones) | 41,4 | 147-941 | 226-895 | 6.981-7.567 |
| + hoja en RAM (3) | 42,4 | 56 / 208 / 404 | 3 / 106 / 273 | 6.679-7.137 |
| + slabs de 64 MiB (-040210) | 44,6 | 83 | 6 | ~6.550 |
| **Final: slabs de 64 MiB, hoja en la VRAM (3)** | **45,7** | 98 / 149 / 101 | 1 / 19 / 1 | 6.642-6.798 |
| Sin FG, misma versión (-045825) | 52,9 | 57 | 0 | 6.106 |

Final: ninguna pérdida de la GPU ni aviso de memoria en 3 paseos y 2 sesiones de vistas con FG. En los
paseos se muestran 72-119 imágenes por segundo en juego. FG cuesta al juego ~1,6 ms por fotograma
(23,0 frente a 21,4 de media en las vistas). Con FG hay más tirones que sin él (98-149 frente a 57).
Sin probar: otras zonas del juego, partidas de horas, la imagen generada en movimiento (las capturas no
la recogen), la latencia medida, FSR FG y otras tarjetas.

Salida del juego al tamaño de la pantalla (`DS_OUTPUT_SIZE=2560x1440`): rompe la interfaz (sus piezas son
las de 4K). Descartada.

**Por qué más tirones con FG.** Los recuentos de arriba incluyen la carga (26-42 por sesión, con o sin FG).
Solo en juego: 30 sin FG (-045825) y 56 / 121 / 75 con FG (-044435, -045151, -050418); de más de 50 ms,
12 y 11 / 21 / 19. Con FG se crean ~350 imágenes por cada 600 fotogramas (78 sin FG). Causa probable, sin
probar: con la VRAM en ~6,5 de 7,0 GB el port suelta texturas sin uso reciente y las rehace; por tramos,
tirones e imágenes creadas van juntos (correlación 0,60-0,82), pero entrar en una zona nueva también mueve
las dos. Además la GPU tarda más por fotograma (8,6 frente a 6,4 ms en la cadena, un paseo de cada).
Prueba pendiente: con FG, empezar a soltar texturas más tarde. Aparcada salvo que el usuario los note.

## Carga de los mapas: abrir los archivos por adelantado (2026-12-23)

La primera vez que se abre un archivo desde que arrancó Windows cuesta ~3,5 ms (el antivirus lo mira, probablemente);
leerlo, 0,2 ms. El juego pide ~15.000 por mapa y el port los abría de uno en uno en el hilo de lectura. Ahora 16 hilos
abren cada archivo en cuanto el juego escribe su lectura (`open_ahead`, `DS_APR_AHEAD=0` lo quita).

| Mapa sin leer | Sesión | Lecturas por segundo | Carga |
|---|---|---|---|
| 4-2, sin el cambio | -173900 | 200-300 | sin acabar tras más de 40 s (la ruta se cortó) |
| 2-2, con el cambio | -174307 | ~1.000 | 33,3 s, 20,9 de ellos esperando shaders |

- Son mapas distintos (cada uno solo se lee por primera vez una vez): lo comparable son las lecturas por segundo.
- Con los archivos ya abiertos antes, 1-1 carga en 11-13 s con el cambio y sin él.
- La carga de 47 s del usuario (-155301) no espera shaders; sin medir aún con el cambio.
- Descartado: abrirlos al resolver sus rutas. El juego resuelve los 223.333 archivos de todos los mapas al arrancar (-174901).
- Las cargas de una primera visita en sesiones de desarrollo llevan esperas de shaders que el usuario no tiene
  (`scripts/load-times.py` las da): hasta 64 de 73 s en 4-3.

**Niebla de la pantalla de carga**: sin reproducir. En 1-1 y 4-3 con FG de NVIDIA (-174901, `scripts/burst-flicker.py`) la
diferencia media entre imágenes seguidas no pasa de 0,6 niveles de 255 ni la de ningún punto de 8.

**Hundimiento tras cambiar de mapa**: en la partida -20261222-194357 el trabajo de la GPU pasa de 21 a 80 ms por fotograma en
la carga de los 412-425 s, vuelve a 22 ms a los 536 s y sube otra vez con la carga siguiente. No es la paginación (casi sin
lecturas de disco). Sin reproducir en la ruta 1-1, Nexo, 1-1, Nexo, 1-1 (-175726: 15-19 ms), con ~500 MB más de presupuesto de VRAM.
Tampoco sale con 704 MiB de VRAM ocupados (`scripts/vram-ballast.py`, -180150: hasta el 100 % del límite) ni con el FG de AMD y
512 MiB (-180536): GPU 16-22 ms en las cinco visitas. Con el FG de AMD el 50 % de los fotogramas de la niebla de carga son copias
del anterior (1 % con el de NVIDIA).

## Hundimiento al cambiar el modo de DLSS o apagar el antialiasing: arreglado (2026-12-23)

1-1 caminando, 512 MiB de VRAM ocupados, FG de NVIDIA; de Rendimiento a Native AA, a Equilibrado, sin antialiasing y vuelta:

| Tramo | Antes (-181445) | Con el arreglo (-182414 / -183201) |
|---|---|---|
| Native AA | 17,9 fps | 24,2 / 24,7 |
| Sin antialiasing | 9,0 fps, VRAM 8.007 de 6.629 MiB | 31,9 / 38,9, VRAM 6.627 / 6.800 |
| Tras volver a DLSS (primer tramo) | 38,6 fps | 25,0 / 25,5 |

- Para volver al tamaño propio del juego, el port pasaba dos fotogramas por el modo de pantalla 4 sin tamaño puesto: un juego
  entero de imágenes a 3840x2160. Ahora pide el tamaño (`dispmode::tick`).
- Las imágenes del tamaño dejado se guardaban ~120 fotogramas, 27 s a 4 fps. Ahora se devuelven a los ~8 (`evict_left`,
  `DS_LEFT_FREE=0` lo quita).
- Un tamaño mayor espera 1,5 s sin cambios (`DS_SIZE_WAIT`): el menú pasa por Native AA al recorrer la lista.
- Queda: ~15-20 s a ~25 fps tras volver a DLSS. En ese tramo la sesión de antes iba mejor (38,6): sin explicar.
- Imágenes de los cinco tramos revisadas: sin fallos visibles.

## Caída de fps con la memoria de vídeo llena: causa y primer arreglo (2026-12-24)

Reproducida siempre con `scripts/vram-ballast.py 1300`, 1-1 caminando, DLSS Equilibrado y FG de NVIDIA. La GPU pasa de ~21 a ~55 ms con la
frecuencia (2.700 / 14.001 MHz) y el PCIe (gen3 x8) al máximo y el consumo de ~100 a ~57 W: espera memoria. Windows cuenta ~5.700 MiB
nuestros en la tarjeta cuando pedimos 6.200-6.400: 500-600 MiB están en la RAM. Con 1.050 MiB ocupados cae unas veces y otras no.

| 1.300 MiB ocupados, 2 sesiones cada una | fps medios | Tirones |
| --- | --- | --- |
| Sin cambios | 25,6 / 26,5 | 136 / 143 |
| Prioridad alta a las imágenes de la GPU | 22,8 / 28,2 | 133 / 193 |
| Y liberar deprisa desde el 97 % del límite | 29,4 / 39,3 | 330 / 364 |
| Y liberar deprisa desde el 92 % | 33,6 / 29,0 | 349 / 276 |

- Liberar deprisa (`DS_NATIVE_VRAM_CRITICAL_PCT`, 97 por defecto) mejora: las cuatro sesiones superan a las cuatro sin ello. No basta: el
  juego sigue pidiendo 100-300 MiB más de lo que cabe y la caída aún aparece a ratos. Más tirones, por lo que se suelta y se rehace.
- La prioridad (`DS_NATIVE_IMAGE_PRIORITY`) sola no hace nada medible. Se deja: las sesiones de arriba la llevan.
- DLSS y FG de NVIDIA reservan ~800 MiB que el port no controla.
- Sin memoria ocupada no cuesta nada: 48,2 fps en dos sesiones con FG.
- El arreglo del sonido no cuesta fps con FG: 48,2 / 48,2 con él y 47,9 / 48,4 sin él (`DS_JOB_NAP_SOUND=0`), y sin él 659-1.612 cortes por minuto.
- El registro lleva cada 10 s la línea `the card:`: frecuencias, PCIe, vatios y nuestra memoria en la tarjeta y en la RAM.

### Cuánto quitan los demás programas y cómo evitarlo (2026-12-24)

`local-data/vram-pulso.py 6800` hace de juego: pide 6.800 MiB y los usa cada 50 ms. Firefox con una página que dibuja sin parar:

| Firefox | Retiene | Pasada |
| --- | --- | --- |
| A la vista | 757 MiB | 193 ms |
| Tapado por una ventana a pantalla completa | 757 MiB | 188 ms |
| Minimizado | 40 MiB | 17-27 ms |
| Página quieta, a la vista | 30 MiB | 17 ms |
| Cerrado | 0 | 17 ms |

Paseo por 1-1 con FG, dos parejas: tapado 42,9 / 35,8 fps (fotogramas a 60 fps 7,6 / 2,0 %; peor ventana 33,9 / 21,3); minimizado
47,9 / 48,1 (23,2 / 30,9 %; 39,2 / 38,1). Sin Firefox, 48,2. Parte de la diferencia puede ser la GPU que gasta la página, no solo su memoria.

- Solo retienen memoria los programas que dibujan. A los quietos se la quita Windows en cuanto el juego la pide.
- Minimizar no libera nada mientras nadie pide memoria (822 MiB minimizado): hay que medirlo con presión.
- `IDXGIAdapter3::SetVideoMemoryReservation` da E_INVALIDARG con 3.600 y 5.000 MiB: no sirve aquí.
- El contador fiable es `GPU Process Memory\Local Usage`. `Dedicated Usage` cuenta varias veces lo compartido (1.037 MiB con 568 en uso): el
  número «of other programs'» del registro sale de él y exagera. Escritorio vacío: ~570 MiB.
- El launcher lo hace con un interruptor (`launcher-core/src/windows.rs`, `minimize_others` en `launch.txt`).

## Menos VRAM sin tocar las texturas (2026-12-24)

De qué son los ~6.400 MiB del proceso en 1-1 con FG a 2560x1440 (`DS_NATIVE_MEM_REPORT=2`, `DS_NATIVE_IMAGE_CENSUS=1`, -090116):

| | MiB |
| --- | --- |
| Texturas del juego (reducidas) | ~1.240 |
| Imágenes que escribe la GPU | ~1.015 (atlas de sombras 1024x1024x80 D32 320, sondas de luz 180 + 101, 4K 64 + 2 x 32) |
| Hoja de la interfaz 4096x4096x5 sin comprimir | 320 |
| Copia de la memoria del juego (mirror) | 1.100-1.250 en 1.660 de bloques: 410-480 de huecos durante minutos tras cargar |
| Huecos de los slabs de imágenes | 250-370 |
| Imagen final, 5 huecos en 4K, con sus 5 sin interfaz y 5 de transparencia | 400 |
| DLSS y FG de NVIDIA | ~700 (guía de NVIDIA: FG 489 a 1440p; DLSS ~144) |
| Pipelines / interno del driver | 243 / 266-522 (salta de 256 en 256 al cargar) |

- **Imagen final al tamaño de la ventana** (`present::slot_size`, `DS_NATIVE_SLOT_FIT=0` la deja en 4K): pico 6.454 / 6.404 frente a 6.657 /
  6.600 MiB; 49,3 / 48,5 frente a 47,3 / 47,9 fps. Es el mismo escalado de antes, hecho al guardar y no al mostrar. Con el FG de AMD sigue en 4K.
- **Huecos del mirror** (`mirror_squeeze`, `DS_NATIVE_MIRROR_SQUEEZE=0` lo quita): con la VRAM sobre el 90 % del límite, 128 páginas (8 MiB) del
  bloque más vacío cada 15 fotogramas.

Los dos juntos, con 1.300 MiB ocupados por `vram-ballast.py`:

| | fps medios | Peor ventana | GPU máxima |
| --- | --- | --- | --- |
| Con los dos | 46,3 / 44,4 | 34,9 / 35,6 | 22,1 / 21,3 ms |
| Sin ellos | 36,6 / 40,6 | 23,4 / 27,9 | 33,6 / 31,9 ms |

Siguiente, sin medir: hoja de la interfaz en BC7 (-240 MiB), sombras en D16 (-160, riesgo de defectos), huecos de los slabs de imágenes.

Comprobado: seis cambios de ventana en partida (-095128) y FG de AMD con dos (-095401), sin errores; imagen equivalente (nitidez 4,08 / 4,01).

- **Imágenes de la GPU con memoria propia desde 4 MiB** (`gpu_own_min`, `DS_NATIVE_GPU_OWN_MIB=16` como antes). Las que el juego crea al arrancar y
  luego sustituye dejaban bloques de 64 MiB retenidos por 1 MiB en uso. Dos parejas, 1-1 con FG: huecos 83 / 107 frente a 254 / 260 MiB; pico
  6.163 / 6.224 frente a 6.343 / 6.403 MiB; 47,7 / 47,4 frente a 47,3 / 46,9 fps.

Cuatro mapas seguidos (1-1, 2-1, 4-1, 3-1) con 1.300 MiB ocupados, una sesión de cada (-102004 con los tres ahorros, -102656 sin ellos): GPU máxima
22,3 frente a 54,6 ms (sin ellos cae en 4-1 y en 3-1, a 15-20 fps); VRAM 93-100 frente a 95-103 % del límite. La primera sesión tardó 51 s en
cargar 2-1 (19 la segunda) porque el driver compilaba sus shaders por primera vez: 40,6 s de etapas de píxeles frente a 4,7. No están en la
preparación («not in the preparation»): es la tarea de los pipelines hechos en partida.

Confirmado: repetida con los ahorros y la VRAM llena (-103507), 2-1 carga en 17,1 s y va a 47-49 fps. La carga lenta era la primera compilación
del driver en la carpeta de desarrollo.

## Port original frente a la versión actual, el mismo día (2026-12-24)

| Paseo de 2 min por 1-1, sin FG, 2026-12-24 (2 sesiones de cada) | fps medios | Peor ventana | Fotogramas de menos de 25 ms | Fotogramas a 60 fps |
| --- | --- | --- | --- | --- |
| Port original (v0.2.3), texturas completas, como venía | 18,8 / 14,2 | 4,0 / 3,4 | 18 / 22 % | sin dato |
| Port original con texturas reducidas | 48,4 / 47,7 | 38,3 / 37,4 | 78 / 78 % | sin dato |
| **Versión actual** | **54,7 / 54,8** | **40,3 / 41,0** | **91 / 91 %** | **78,0 / 78,6 %** |

- Sesiones alternadas (-134112, -134726, -135059, -135456, -140110, -140442), DLSS Equilibrado a 2560x1440, monitor simulado a 240 Hz, el
  límite de 60 puesto, el juego solo. `local-data/original-vs-actual.ps1`.
- El original es 30470540 (v0.2.3 recién fusionada) con `DS_NATIVE_SLAB_CLASSES=0`, que quita la separación de slabs, ya nuestra. La
  segunda fila añade `DS_NATIVE_TEX_LESS=1`. La versión antigua no cuenta los fotogramas de 18,75 ms: de ahí el "sin dato".
- Tal cual, el original pierde DLSS por falta de memoria a los 87-88 s (`eWarnOutOfVRAM`) y se queda a 3-6 fps.
- Con las mismas texturas, la versión actual gana 6,7 fps. Tirones de más de 50 ms en juego: 15 / 14 frente a 17 / 19, casi igual.
- 0-1 cortes de sonido por minuto en las seis.

**Tirones de las partidas del usuario** (`local-data/tirones-tipo.py`): de 913 en cinco partidas (21 a 23 de diciembre), 9 llevan 8 ms o más de
pipelines. La tarea de los pipelines hechos en partida se cierra; el orden nuevo está en `plan-3.md`.

## Shaders a fondo: los registros sin enlazar nada en cada orden (2026-12-24)

Catálogo de hoy (`local-data/sh-catalogo.ps1`, DLSS Equilibrado, 3 perfiles de 4 fotogramas): cómputo 6,14 ms y dibujos 3,11 sin FG; 7,32 y 3,48
con FG. La cola dura 7,87 y 9,47 ms.

**Por qué los shaders costaban más con FG.** Los registros como búfer uniforme (600da3d7) estaban apagados con FG por las pérdidas de la GPU. Sin
ellos, cada palabra es una lectura de memoria con su dirección y su comprobación: `61c638df4c69edb5` +43 %, `a91aab21188b3a2a` +31 %,
`52d0f685f98e5777` +21 %, `b65ee39a31c6fa92` +13 %; +0,30 ms en diez programas (-143301).

**La pérdida, reproducida** (`local-data/perdida.ps1`, arranques cortos con FG hasta cargar 1-1): 7 de 13 con el búfer uniforme. El fallo es
una lectura en una dirección hecha con basura del registro. No la evitan ni una barrera completa alrededor de la copia del anillo (4 de 6) ni poner
en turno todos los envíos y presentaciones, también los de Streamline (1 de 1). Causa sin demostrar. Un desarrollador describe algo igual: un
dispatch recibe lo enlazado para el anterior mientras otra cola envía trabajo (foro de NVIDIA, hilo 387982, 2026-11-04).

**Solución: no enlazar nada en cada orden** (`Decl::windows`, `Spec::sgpr_ubo` 5). La tabla de descriptores compartida lleva 1.024 búferes uniformes
de 48 KiB, uno cada 32 KiB del anillo, escritos una vez. El shader elige el suyo con la posición que ya iba en las push constants. El código
máquina es el mismo (1.882 instrucciones frente a 1.878 en `61c638df4c69edb5`) y 12 de 12 arranques con FG van bien.

| 7 vistas, 2 sesiones de cada | Antes | Con las ventanas |
| --- | --- | --- |
| Con FG: fotograma medio | 21,80 ms | 21,31 ms (−0,38 a −0,57 en cada vista) |
| Con FG: fotogramas a 60 fps | 35,5 % | 40,7 % |
| Sin FG: fotograma medio | 20,42 ms | 20,29 ms |

Imagen: 0,0-0,2 % de píxeles distintos (-161958 / -162346), como entre dos sesiones iguales. Por defecto en NVIDIA, con y sin FG
(`DS_NATIVE_UBO=0` o `1`, las formas de antes). Los shaders son los mismos con y sin FG: cambiarla ya no repite la preparación.

**Grupos de lecturas escalares sin rama** (`Spec::sgpr_ubo` 6, por defecto en el cómputo en NVIDIA). Cada grupo comprobaba sus límites y saltaba a un camino
de reserva. En los arrays cuyas entradas distan un múltiplo conocido (384 bytes una luz, `sreg_multiple`) ahora se elige la dirección, la suya o la
página de ceros, y se lee sin saltar. `b65ee39a31c6fa92` baja de 4.272 a unas 3.000 instrucciones. A/B en sesión (-171057, 694 rondas): −5,1 % ahí,
−3,7 % en las sondas, −2,9 % en `bf0460d47979f8d3`, −1,8 % en la niebla; −0,043 ms en total. Los programas sin esas lecturas, 0,0 %.
`glitch-check.py`: 0 alarmas en 7 vistas.

**Descartado: los búferes de las lecturas escalares como búferes uniformes** (`local-data/patches/constantes-escalares.patch`). Es el equivalente de los
registros escalares de la consola. Donde una rama por carril los lee, el compilador de NVIDIA vuelve a leer memoria palabra a palabra. Con
los datos bien, niebla +11 %, sondas +45 %, reflejos +14 %. **Cuidado:** las dos primeras sesiones daban −24, −32 y −18 %, y era falso: el prototipo
leía datos equivocados y había menos luces que calcular. Lo delató `61c638df4c69edb5`, que no tiene esas lecturas y también «mejoraba» un 5 %.
Regla: en un A/B, si cambia un programa que la forma no toca, la imagen ha cambiado.

**La cola tiene dos copias de memoria del port tan caras como un shader:** 0,75 ms de media por fotograma sin FG y 1,09 con ella, de 3-5 MiB cada
una (`Default TaggedArena (GPU)`), antes de la niebla y tras DLSS (`local-data/cola.py`). Es la tarea 2 del plan 3.

## Shaders de dibujo: la imagen final al tamaño de la ventana (2026-12-24)

**Reparto real.** El perfil normal pone una marca tras cada dibujo e infla los ~7.000 del fotograma. Por tramos (`DS_NATIVE_GPROF_SEGMENTS=1`, media de 6
fotogramas de las vistas, DLSS Equilibrado): geometría 1,97 ms, interfaz 0,14, composición del juego 0,075, pasada final 0,19 a 4K.

**Los materiales no son el problema.** Con DLSS Ultra Rendimiento (tres veces menos píxeles) la geometría solo baja de 1,97 a 1,75 ms (-182440 /
-182806). Los shaders de píxel de los 455 programas suman como mucho ~0,3 ms. El resto es coste fijo por orden y vértices. No se tocan.

**La pasada final (`3b31ceed6871c6c3`) dibujaba a 3840x2160 y el port la reducía a la ventana.** Con FG, tres veces: imagen, imagen sin interfaz y
máscara de la interfaz. Ahora se dibujan al tamaño de la ventana (`Lister::output_fit`, `DS_NATIVE_OUTPUT_FIT=0` lo quita) y la copia no reduce nada.

| 7 vistas, 2 sesiones de cada, alternadas (-175026 a -181507) | A 4K | Al tamaño de la ventana |
| --- | --- | --- |
| Con FG: fotograma medio | 21,27 ms | 21,07 ms |
| Con FG: fotogramas a 60 fps | 42,1 % | 44,5 % |
| Sin FG: fotograma medio | 20,47 ms | 20,24 ms |
| Sin FG: fotogramas a 60 fps | 47,2 % | 48,4 % |

**Imagen**, el mismo fotograma dibujado de las dos formas (-183500): 0,3-0,75 % de píxeles cambian más de 8 niveles de 255; menos del 0,01 %, más de 32.
La primera versión dejaba dentados los bordes de la interfaz: la pasada lee esa capa, de 3840x2160, con una muestra sin filtrar. Ahora usa un filtro
bilineal propio (`HEAP_SAMPLER_OWN`). Las cifras de toda la imagen no lo delataban (0,03 % de píxeles): hay que mirar la interfaz ampliada.

La versión definitiva, con ese filtro (-185821 a -190535, con FG): 20,85 y 21,09 ms, y 46,0 y 45,2 % a 60 fps, frente a 21,31 ms y 40,9 % a 4K.

En 400 fotogramas de juego seguidos nadie lee los búferes de pantalla (`DS_NATIVE_EXEC_IMAGE_USERS`, -190905). Si algo dibuja encima, la imagen vuelve
antes al búfer del juego; si algo lo escribe después, se muestra ese.

Se queda a 4K con el FG de AMD, en ventanas de menos de la mitad de 4K y si la escena tiene más resolución que la ventana. Probado cambiando el
tamaño de la ventana en marcha con FG (1280x720, 1904x1041, 2084x1261, 1584x861).

**Sin tocar:** la composición propia del juego (`5441a06dcb5a70df`, 0,07 ms). Solo la lee la pasada final, que usa la del port, pero si DLSS fallara un
fotograma se vería una imagen antigua. Las estadísticas de texturas tampoco cuestan: 18 de ~46.000 órdenes las llevan.

**Paseos con FG del trabajo de cómputo (`DS_NATIVE_UBO=0` frente a la versión nueva, 2 de cada): no concluyen.** Fotogramas a 60 fps: 37,6 y 38,5 %
antes, 61,6 y 34,5 % ahora. La mejora de esos shaders se apoya en las vistas fijas.

## Copias de memoria del port en paralelo con el dibujo (2026-12-24)

El port copia a la VRAM las páginas que la CPU del juego escribe: 1.750-2.350 páginas por fotograma en las vistas, 7-9 MiB, casi todo de `Default
TaggedArena (GPU)`. Iban en la cola gráfica, en su orden, y todo lo que venía detrás las esperaba.

**Cuánto pesan.** Hechas tres veces (-201554 a -202637), el fotograma medio de las vistas pasa de 20,11 a 21,97 ms y los fotogramas a 60 fps, del 49,7 al
33,9 %. Cada copia cuesta ~0,93 ms, igual en todas las vistas.

**Solución** (`Exec::copy_ahead`, `DS_NATIVE_COPY_AHEAD`, por defecto en NVIDIA). Las copias van por una cola de solo transferencia, con hilo propio
(`native-copies`), y salen en cuanto se conocen, si juntan 32 KiB (`DS_NATIVE_COPY_AHEAD_KIB`). El envío que las necesita las espera en la GPU; los anteriores
siguen a la vez. Las pequeñas que queden van al principio del envío.

- **Por qué es seguro adelantarlas** aunque trabajo anterior lea la misma página: en la consola la CPU y la GPU comparten memoria, así que el juego
  solo escribe donde la GPU ya terminó. Las etiquetas que lo dicen salen aquí cuando la GPU acaba de verdad.
- **Lo que no se adelanta** (~10 % de los MiB): páginas con resultados de la GPU sin llegar a la memoria del juego, tomas con etiquetas que reescribir
  encima, páginas recién reservadas (se ponen a cero al empezar el envío) y las que otro trabajo nuestro sin terminar escribe enteras.
- **`gpu_dirty` no significa «pendiente»:** son las escrituras de la GPU desde el último vaciado completo, y casi nunca hay uno. Pendiente es
  `dirty_gather` o `pending_union` (`needs_drain`).

| Prueba | Sin | Con |
| --- | --- | --- |
| Alternando en la misma sesión, 7 vistas, con FG (-215036) | | -0,36 ms |
| Alternando en la misma sesión, 7 vistas, sin FG (-215741) | | -0,28 ms |
| Paseos de 2 min con FG, fotogramas a 60 fps (-223236 a -224349) | 55,0 / 56,0 % | 66,2 / 63,4 % |
| Paseos de 2 min con FG, fps medios | 52,4 / 52,6 | 52,7 / 53,2 |
| 2-1, 3-1, 4-1 y 5-1, 4 min con FG, fotogramas a 60 fps (-225133 / -225830) | 69,7 % | 70,4 % |
| Trabajo de la GPU por fotograma, sin FG (-214057 / -214429) | 15,10 ms | 14,01 ms |

La GPU ahorra todo lo que costaban, pero en las vistas cargadas manda la CPU (la GPU para ~12 ms) y no llega entero a los fps. Imagen: 0 alarmas en 42 capturas
alternas (-220411). 8 de 8 arranques con FG bien, sin cortes de sonido.

La primera sesión de cuatro mapas (-222405) tuvo 77 tirones de más de 250 ms: 1.920 pipelines con la forma nueva de los shaders, que el juego esperó 91 s.
Con ellos hechos, 2-3. Una captura suya de 2-1 tenía líneas concéntricas en una luz; no han vuelto a salir en las dos sesiones siguientes.

**Lo que no funcionó.** Con los envíos de las copias en el hilo que envía el dibujo, la GPU trabajaba 0,5 ms menos, pero el fotograma no cambiaba (20,07 ms):
lo retrasaban. Rellenar en la GPU las páginas que son todo ceros (`local-data/patches/relleno-ceros.patch`): en partida son el 3-23 % y no se nota en
los fps (20,92 frente a 21,01 con FG, 20,15 frente a 20,11 sin ella).

`-RouteAbShots` acepta ahora interruptores de `native set` (`copyahead=0/1`), además de las formas de shaders.

## Versión 0.9.0: comprobación del paquete (2026-12-25)

Paseo de 2 min por 1-1 con `regaliant.exe` del zip (build 4E2B4FF4), DLSS Equilibrado a 1440p, límite de 60:

| Sesión | fps medios | Peor ventana | Menos de 25 ms | A 60 fps |
| --- | --- | --- | --- | --- |
| 0.9.0 sin FG (-233227, -234018, -235127, -000158) | 54,0 / 54,2 / 55,1 / 54,1 | 38,7 / 40,6 / 39,8 / 40,5 | 90 / 90 / 91 / 90 % | 71,7 / 72,2 / 78,4 / 70,3 % |
| 0.4.2 sin FG (-234752, -235825) | 54,6 / 55,3 | 40,1 / 41,8 | 92 / 93 % | 77,5 / 81,3 % |
| Port original, texturas reducidas (-233616) | 47,5 | 35,2 | 77 % | sin dato |
| 0.9.0 con FG (-234356) | 53,4 | 42,3 | 91 % | 66,8 % |

**No es una regresión.** Las sesiones bajas pierden todo en un bache de 20-25 s a ~47 fps, cada vez en otro tramo y con 5.000-10.000 dibujos por fotograma;
el resto va igual en las dos versiones (~58,8 fps). El paseo no es determinista y ±5 puntos entre sesiones es ruido. En las vistas fijas, con el
mismo límite y sin FG (-000952 / -001328): 20,58 y 20,57 ms, 52,9 y 53,5 % a 60 fps.

**Sin FG y con el límite de 60, la 0.9.0 no mejora a la 0.4.2:** el ahorro de GPU se nota sin límite o con FG.

## Memoria de vídeo con otros programas abiertos (2026-12-25)

En dos partidas del usuario con la 0.9.1 (-141658 y -152547, con otros programas abiertos) la GPU pasó de ~16 a ~50 ms por fotograma durante
minutos, con 120-385 MiB nuestros fuera de la tarjeta y el límite de Windows en 6,3-6,5 GB. Con los programas cerrados y «Dar prioridad al juego» (-153545), 14-17 ms.

**Qué respeta Windows** (`local-data/vram-prior.py`: uno pide 6.016 MiB y a los 4 s otro pide 2.496, una pasada de cada variante):

| Variante | Conserva el primero |
| --- | --- |
| Sin nada | 4.845 MiB |
| `SetVideoMemoryReservation` con todo lo reservable (3.689 MiB; más da error) | 4.845 |
| `D3DKMTSetProcessSchedulingPriorityClass` alta | 4.845 |
| `VK_EXT_memory_priority` a 1,0 | 4.845 |
| Ventana delante a pantalla completa / todo junto | 4.813 / 4.813 |

- Gana el último que pide. Ninguna opción da prioridad al juego.
- Al irse el otro, Windows tarda 4-9 s o más en devolver la memoria con 2,5 GB libres; rehacer los bloques la devuelve al momento. Mientras el otro la usa, rehacer no sirve.

**El launcher retenía 382 MiB** (`local-data/vram-launcher.py`), también minimizado y con el juego pidiendo 7.040 MiB: su biblioteca de dibujo reserva bloques de
256 MiB. Con `MemoryHints::MemoryUsage`, 78 MiB, y el que hace de juego pasa de 6.731 a 7.050 MiB en la tarjeta. Las 16 pantallas, idénticas.

Paseo por 1-1 con FG, el launcher minimizado detrás y 1.500 MiB ocupados, **una sola pareja**:

| Launcher | fps medios | Peor ventana | Tirones | A 60 fps |
| --- | --- | --- | --- | --- |
| De antes (-184059) | 45,0 | 27,0 | 173 | 26,3 % |
| Nuevo (-184528) | 46,6 | 38,8 | 153 | 19,1 % |

**Descartado: limitarse a lo que cabe en la tarjeta** (`local-data/patches/vram-held.patch` y `held.rs`). Tres versiones, comparando lo que pide el proceso con lo que
Windows cuenta en la tarjeta, y con el total de NVML:

| Una pareja de cada, sin / con | fps medios | Tirones | A 60 fps |
| --- | --- | --- | --- |
| 1.ª, 1.800 MiB 70 s: tras irse el otro seguía soltando memoria | 51,0 / 45,6 | 92 / 121 | 57,5 / 8,7 % |
| 2.ª, 1.800 MiB 70 s | 49,6 / 51,1 | 84 / 91 | 54,7 / 53,0 % |
| 2.ª, 2.300 MiB todo el paseo | 50,2 / 49,8 | 107 / 82 | 52,0 / 45,5 % |
| 3.ª, 2.300 MiB todo el paseo | 49,0 / 47,5 | 111 / 172 | 28,8 / 35,7 % |
| 3.ª, sin nada ocupado | 52,9 / 52,4 | 57 / 71 | 58,0 / 58,8 % |

En estas sesiones el límite del driver se falseó a 6.440 MiB (menos en la última) para imitar las partidas. Aun así la GPU se recuperaba en 30-40 s: **la caída larga
del usuario no se ha reproducido.** El launcher no estaba abierto en ellas.

- Todas las imágenes que escribe la GPU (las de 4 MiB o más) en la RAM: 2,8 fps (-180831). Es la memoria que no puede salir.
- Sin valor: las pruebas con bloques del mirror en la RAM (-175841, -180451). La memoria pedida no bajó: el ajuste no los sacó.
- El registro anota cada 10 s, en `the card:`, el total ocupado de la tarjeta y los programas que más retienen (`Local Usage`). `local-data/vram-tabla.py` lo resume.
