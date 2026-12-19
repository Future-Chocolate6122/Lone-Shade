# Proyecto: shaders traducidos más rápidos (2026-12-18, reformulado)

> Estado: **en marcha** desde el 2026-12-18 (orden del usuario). Fases 0 y 1 hechas. Se ejecuta por fases y
> en orden. Cada fase acaba en una comprobación que decide si se sigue, se reordena o se para. Los
> pasos usan casillas (`- [ ]`).

**Objetivo:** que los programas del juego traducidos a SPIR-V tarden menos en la GPU. Lo que
importa es la cola del fotograma: tras la última entrega del juego, la GPU hace la iluminación y
el posproceso, DLSS y la interfaz, y el juego espera a que termine para seguir con el fotograma
siguiente. Cada milisegundo que se quite ahí acorta el fotograma casi entero.

**Qué cambia en esta versión** (criterio del usuario del 2026-12-18): se aceptan cambios visuales
siempre que ganen rendimiento o lleven a ganarlo, sin glitches. Las diferencias pequeñas se
apuntan y se arreglan después. Consecuencias:
1. La exactitud que hoy se paga (sin FMA, NaN conservados, lockstep, guardas por carril) pasa a
   ser lo primero que se prueba. Son interruptores que ya existen o casi: dan una cota rápida y
   barata.
2. La herramienta central es la comprobación de glitches, no la comparación bit a bit. El bit a
   bit queda solo para detectar fallos en los cambios que no tocan la aritmética.
3. El banco fuera del juego (capturar dispatches con sus imágenes) deja de ser obligatorio al
   principio: se hace solo si la fase 4 lo necesita.
4. Se añade una fase de opciones internas del juego que abaratan los pases caros. Se miden, pero
   las deja por defecto el usuario: son ajustes de calidad gráfica.

## Punto de partida

Medido con el perfil de GPU del port (Calidad sin límite, 7 vistas). Sus ms van inflados ~25 % por
la marca de tiempo tras cada orden. Valen para comparar.

| Pieza (ms por fotograma) | Calidad | Ultra Rendimiento |
| --- | --- | --- |
| Dispatches del juego, todo el fotograma | 8,18 | 5,34 |
| Draws del juego | 2,67 | 2,04 |
| Dispatches en la cola (tras la última entrega) | 5,53 | 2,73 |
| Cola entera en GPU (sin perfil, `rec_to_done_ms`) | 7,75 | 4,73 |
| Fotograma (mediana) | 22,7 | 20,2 |

Los programas más caros en la cola (Calidad, ms con perfil; entre paréntesis, Ultra Rendimiento):

| Programa | ms | Forma de traducción hoy | Registros | Notas |
| --- | --- | --- | --- | --- |
| `b65ee39a31c6fa92` | 1,00 (0,29) | ola como subgrupo, 2 carriles por invocación | 248 | 1 dispatch indirecto, 1.318 instrucciones (995 VALU) |
| `61c638df4c69edb5` | 0,65 (0,17) | ídem | 165 | 1 indirecto |
| `cb83739fea041817` | 0,62 (0,20) | lockstep con votos (más de 3.000 instrucciones) | 168 | cola 0x50, ~10.000 grupos |
| `7761ec896045ec47` | 0,46 (0,42) | 2 carriles | 168 | no depende de la resolución |
| `923c122b30d4a7d1` | 0,27 (0,08) | 2 carriles | 153 | |
| `52d0f685f98e5777` | 0,21 (0,07) | 2 carriles | 168 | cola 0x48 |
| `bf0460d47979f8d3` | 0,16 (0,05) | 2 carriles | 255 | |
| `3dfa62e0bca80b80` | 0,16 (0,04) | 2 carriles | 114 | |
| `a91aab21188b3a2a` | 0,14 (0,05) | 2 carriles | 197 | |
| draw `3b31ceed6871c6c3` | 0,23 (0,23) | | | interfaz, tras DLSS |

Lo que ya se sabe de ellos (plan 1 paso 3 y plan 2 tarea 5, `resultados.md`):
- **Tipo de trabajo:** programas de ALU (75 % VALU, casi todo multiplicaciones y sumas de coma
  flotante), con pocos accesos a memoria. Ya en el original usan 130-240 VGPR.
- **Expansión:** el binario tiene ~3-4,5 instrucciones de máquina por instrucción original y
  carril. No hay línea base de qué cifra sería buena: es la primera incógnita a cerrar.
- **Por qué paran los warps:** pocos warps (15-23 %, por los registros). Motivos: latencia de
  textura (LGSB, sobre todo el primer uso de un `OpImageFetch`, detrás de la cadena índice →
  descriptor → lectura), WAIT 27 %, SELECT ~20 %, BRANCH 7-16 % (los `if` por carril).
- **Formas probadas:** de las de hoy (`now2`, `nonest`, `nogroups`, `nolean`, `smemwide`,
  `noguards`) ninguna gana. `noguards` da ~0,1 ms en dos programas. Sin lockstep serían ~0,65 ms
  en cinco programas: se descartó porque no es exacto (lecturas entre las dos mitades de la ola
  de 64, LDS en código divergente). Con el criterio nuevo, lo que decide es si se ve un glitch.
- **Exactitud que hoy cuesta y que el criterio nuevo permite revisar:**
  - **`NoContraction`** en cada multiplicación y suma (sin FMA): fusionarlas cambiaba los
    téxeles elegidos en los bordes. Cuesta ~4 % del binario en `b65ee39a`.
  - **`SignedZeroInfNanPreserve`** en todos los módulos de esta tarjeta
    (`DS_NATIVE_NAN_PRESERVE=0` lo quita).
  - **NaN probados por bits** en lugar de con `OpIsNan`.
- **Draws:** sus shaders (vértices y píxeles) no se han analizado nunca.


## Meta y techo realista

- **Indicador principal:** ms de GPU de la cola del fotograma (`scripts/gprof-tail.py`) y de cada
  programa, siempre por parejas A/B. El fotograma y los fps (`timeline-stats.py`,
  `perf-report.py`) confirman cada pocos cambios, en las dos rutas: vistas fijas y caminando.
- **Meta:** quitar ~2 ms reales de la cola en Calidad, el 45 % de los ~4,3 ms de shaders del juego
  que hay en ella. Más lo que caiga fuera de la cola, que alivia la GPU entera.
- **Techo honesto:** con la meta cumplida, el fotograma en Calidad quedaría en ~20-21 ms (~48-50
  fps). Para 60 estables harán falta además otras piezas (subidas del port) u otra resolución
  interna, que decide el usuario. La fase 1 da una primera cota en días; la fase 3, la
  definitiva.

## Reglas

1. **Cambios visuales razonables, sí; glitches, no.** Glitch: parpadeos, manchas, píxeles de
   colores imposibles (NaN, negros o blancos sueltos), geometría o sombras rotas, exposición que
   salta, artefactos que aparecen al moverse. Lo que cambie sin romper la imagen se anota en
   "Diferencias visuales pendientes" (al final), con el commit y las vistas.
2. **Sin cuelgues de GPU.** Ninguna barrera en código divergente. Cada cambio entra con su
   variable de entorno y apagado; solo pasa a ser el de por defecto tras el protocolo completo.
3. **Sin tirones nuevos.** El tiempo de creación de pipelines de los programas tocados no crece
   más de un 50 %, ni ninguno pasa de 2 s (`native-gpu pipe-stats`).
4. **Un cambio, una medida, un commit.** Cada cambio con su A/B, su comprobación de glitches, las
   pruebas del workspace (`scripts\cargo.ps1 test --workspace`) y su sección en `resultados.md`.
   Lo descartado se guarda como parche en `local-data/patches`.
5. **Datos del juego fuera de Git.** Volcados, capturas, código máquina: todo en `local-data`.
6. Lo de siempre: rama `perf/herramientas`, sin `git push`, decisiones menores en `DECISIONES.md`,
   sin subagentes salvo que el usuario lo pida. La calidad que elige el usuario (modo de DLSS,
   texturas) es decisión suya.

## Protocolo de pruebas de cada cambio

| Paso | Qué | Sesiones | Pasa si |
| --- | --- | --- | --- |
| 1. A/B en una sesión | Herramienta 0a: el cambio y el control alternados flip a flip en los programas tocados, en las 7 vistas | 1 de vistas (~6 min) | La cola baja ≥0,1 ms, o un programa ≥0,03 ms, por encima del ruido del A/A |
| 2. Glitches | Herramienta 0b: capturas de las 7 vistas, mapa de diferencias, secuencia en movimiento, detector automático | 1 de vistas con capturas + 1 caminando | Ningún glitch. Diferencias pequeñas: a la lista de pendientes |
| 3. Acumulado | Cada 2-3 cambios aceptados: todos juntos frente al control | 3 parejas alternadas en cada ruta | El fotograma baja en las dos rutas (o neutro en una) |
| 4. Estabilidad | Sesiones completas con todo lo acumulado; la primera con la caché de pipelines vacía | 3 | Ningún `VK_ERROR_DEVICE_LOST`, cierre ni tirón nuevo |
| 5. Cierre | Pruebas del workspace, `resultados.md`, commit; si queda por defecto, `CHANGELOG.md` | | |

Un cambio que falla el paso 1 se descarta sin pasar del paso 1. Uno con glitch en el paso 2 se
corrige o se descarta. Si solo funciona con el glitch, se enseñan las capturas al usuario.

## Fases

Orden: 0 (herramientas) → 1 (cotas rápidas) → 2 (opciones del juego) → 3 (diagnóstico) → 4
(traducción) → 5 (draws) → 6 (lockstep exacto, solo si hace falta) → 7 (cierre). La fase 3 puede
reordenar la 4 y la 5.

### Fase 0: el banco de pruebas mínimo

- [x] **0a. A/B dentro de una sesión.**
  - Un temporizador solo para los programas listados (`DS_NATIVE_PROG_TIMER=<hash>+…`): dos
    marcas de tiempo alrededor de cada dispatch suyo, sin el coste del perfil completo.
  - La forma se alterna cada flip (mecanismo de formas existente: `DS_NATIVE_FORMS`,
    `DS_NATIVE_FORM_PROGS`, `native set form <n>`).
  - Además, una forma de alternar cualquier interruptor global (FMA, NaN) flip a flip con dos
    juegos de pipelines.
  - Script `scripts/prog-ab.py`: mediana por variante, por programa y por vista, y la diferencia
    emparejada.
  - Comprobación: un A/A (control contra control) da menos de 0,01 ms por programa, y repetir
    `noguards` en `b65ee39a` da ~−0,06 ms como en el plan 1.
- [x] **0b. Detector de glitches.**
  - Capturas de las 7 vistas (`-RouteShots`) y, nuevo, una secuencia en movimiento: un giro de
    cámara grabado en cada vista, una captura cada pocos fotogramas, y un tramo de la ruta
    caminando.
  - `perf-report.py` (comparador ampliado):
    - por píxel, el porcentaje que cambia y la diferencia máxima;
    - un mapa de diferencias en `local-data`;
    - alarmas de glitch: píxeles NaN o de colores saturados que no hay en el control, manchas
      concentradas (diferencias grandes en una zona pequeña), parpadeo entre capturas seguidas
      que el control no tiene, cambios de brillo global (exposición).
  - Comprobación: dos sesiones de control no dan alarmas; una forma con un fallo conocido sí.
    Para ese fallo conocido se usa el TAA sin conservar NaN, o `nolock` en el programa de
    luminancia, que se sabe que hacía saltar la exposición.
- [x] **0c. Qué pase del juego es cada programa caro.** Por el archivo de la biblioteca de shaders
  de donde sale cada programa y, si no basta, apagando opciones del juego (fase 2) y viendo qué
  programa desaparece del perfil. Sirve para saber qué glitch buscar y qué opción del juego toca a
  cada programa.

### Fase 1: cotas rápidas, la exactitud que se paga hoy

Cada punto es un interruptor (existente o de pocas líneas) y pasa por el protocolo. Juntos dan en
pocos días la primera cota de cuánto rinde relajar la exactitud.

- [x] (Aceptado en cómputo y píxeles.) **1a. FMA en todo** (sin `NoContraction`, interruptor nuevo `DS_NATIVE_FMA=1`). Glitch a
  vigilar: los téxeles elegidos en los bordes (el motivo original). Si sale glitch, **1a'**: FMA
  solo donde el valor no acaba en una coordenada, un índice o una comparación (análisis de usos en
  el traductor).
- [x] (Descartado: 0 ms.) **1b. Sin conservar NaN e infinito** (`DS_NATIVE_NAN_PRESERVE=0`, ya existe). Glitch a
  vigilar: píxeles NaN que se propagan (el juego crea y prueba NaN).
- [x] (Aceptado con la reducción exacta, 157 programas por regla.) **1c. Sin lockstep por programa** (forma `nolock` en los programas que hoy solo avisan de
  aproximaciones: `cb83739f`, `923c122b`, `61c638df`, `52d0f685`, `b65ee39a`). Cota medida:
  ~0,65 ms. Glitch a vigilar: la exposición (la reducción de luminancia) y los programas que
  intercambian datos por LDS.
- [x] (Innecesario: por carril no hay guardas que quitar.) **1d. Sin guardas por carril**, por programa: la forma `noguards` ya existe; el interruptor
  global quedó como parche, `local-data/patches/plan3-lane-guards.patch`. ~0,1 ms medido. Global
  empeoró `70a0b2657f6ae89e`, así que va programa a programa.
- [ ] (Sin probar: en NVIDIA `RelaxedPrecision` no cambia nada, harían falta tipos de 16 bits.) **1e. Media precisión** (16 bits, `RelaxedPrecision`) en los pases de posproceso que la fase
  0c identifique como de color (no en profundidad, coordenadas ni índices). Interruptor nuevo.
- [x] (Descartado: el driver ya usa la forma corta.) **1f. Funciones aproximadas más rápidas:** comprobar si `v_rcp`, `v_rsq`, `v_sqrt` y
  `v_exp` se traducen con la versión exacta de GLSL y si la nativa aproximada de NVIDIA ahorra
  instrucciones (`pipe-stats`).
- **Comprobación de fase:** suma de lo aceptado (acumulado, paso 3). Si las cotas rápidas dan
  ≥1 ms en la cola, se consolidan antes de seguir. Si dan <0,3 ms, la exactitud no es el problema
  y la fase 3 pasa delante de la 2.

### Fase 2: opciones internas del juego que abaratan los pases caros

El juego tiene opciones internas (`ConVar`; `local-data\tools\convar_find.py` las encuentra en el
ejecutable, `DS_CONVARS=nombre=valor` las fija, la orden de control `convars` las lista).
- [ ] **2a. Censo** de las opciones de render: sombras, oclusión ambiental, niebla volumétrica,
  reflejos, iluminación indirecta, resolución de efectos. Su valor actual y qué programa caro mueve
  cada una (fase 0c).
- [ ] **2b. Medida** de las que tocan los programas de la tabla: A/B de la cola y capturas.
- [ ] **2c. Presentación al usuario:** ms ganados y capturas de cada una. Las que quedan por
  defecto (o como un ajuste nuevo del menú) las decide él, porque son calidad gráfica.
- **Comprobación de fase:** tabla de opciones con ms y capturas; decisión del usuario.

### Fase 3: dónde se va el tiempo, instrucción a instrucción

Con la app elevada y Nsight Graphics (perfilador de shaders por `ngfx-mcp.exe`, ya usado en el
plan 2), sobre los programas ya con lo aceptado en las fases 1-2:
- [ ] **3a. Coste por instrucción del juego.**
  - Adelantado: `scripts/sass.py <hash> <forma>` da el código máquina de un programa sin Nsight, de
    la caché del driver. Lo que sigue solo hace falta para los motivos de parada.
  - Muestras y motivos de parada por línea de SPIR-V. Con `--lines`, cada `OpLine` nombra la
    instrucción del juego de la que sale.
  - Si el servidor da el código máquina por línea, también. Si no, `nvdisasm` sobre el
    `ucode.elf` que deja Nsight. CUDA Toolkit 13.5 instalado por el usuario (2026-12-18):
    `%CUDA_PATH%\bin\nvdisasm.exe`, admite SM120 (la RTX 5060 Ti). Sin probar aún con un
    `ucode.elf` del juego. El `local-data/native-tools/sass.sh` que cita `native-gpu` no existe;
    el script se escribe aquí.
  - Script `scripts/sass-cost.py`: coste por código de operación y por sobrecoste de la
    traducción (guardas, selects de EXEC, conversiones, direcciones, cadena de descriptores,
    movimientos).
- [ ] **3b. Techo por programa:** una instrucción de máquina por instrucción del juego y carril,
  al ritmo de emisión de la tarjeta, frente a lo medido. Separa expansión de latencia de memoria.
- [ ] **3c. Tabla de candidatos** con ms esperados y esfuerzo. Ordena la fase 4.
- **Comprobación de fase:** se informa al usuario del margen real. Si la expansión evitable que
  queda vale <0,8 ms en la cola, la fase 4 se reduce a lo que diga la tabla.

### Fase 4: traducción más barata (según la tabla de la fase 3)

Candidatos, en el orden que dé la tabla:
- [ ] **4a. Instrucción a instrucción** (`translate/alu.rs`, `mem.rs`): clases caras como
  `v_cndmask`, `v_bfe` y `v_bfi`, `v_med3`, empaquetados y conversiones, copias que el driver no
  quita, direcciones repetidas.
- [ ] **4b. La cadena índice → descriptor → lectura de imagen:** índices leídos una vez al
  empezar (son uniformes); cargas escalares agrupadas y adelantadas; lecturas de imagen adelantadas
  dentro de su bloque para solapar la latencia.
- [ ] **4c. Saltos y máscaras:** select en lugar de salto en tramos cortos; `known_active` más
  amplio; decidir una vez por subgrupo cuando la condición es uniforme.
- [ ] **4d. Registros y paralelismo:** intercalar los dos carriles de cada invocación (ola como
  subgrupo) para dar instrucciones independientes al driver; acortar la vida de los valores.
  Registros con `pipe-stats`.
- [ ] **4e. Especialización por entradas estables:**
  - censo de qué entradas de cada programa caro no cambian en una sesión;
  - variante con ellas como constantes, con una guarda que vuelve a la genérica si una cambia;
  - compilación en segundo plano (pipelines precompiladas, `pbin`), sin tirones.
- [x] **4f. El registro de cada orden como búfer uniforme** (salió de la primera lectura del código
  máquina): hecho en dispatches, draws sueltos y la etapa de píxeles de los draws unidos. En las
  series agrupadas no gana (0,94 a 0,92 ms) y se retiró.
- [x] **4g. Lecturas escalares enteras y en grupos** en los programas por carril (c866df8f):
  `b65ee39a31c6fa92` −16,5 %, `bf0460d47979f8d3` −14 %, los demás igual; en los draws, nada.
- **Herramienta opcional:** si los cambios estructurales necesitan comprobar el bit a bit con
  rapidez, se hace aquí el banco fuera del juego: `native replay` y `native-gpu replay-check`
  ampliados para capturar imágenes, y `replay-bench` con repeticiones.

### Fase 5: shaders de los draws

2,67 ms por fotograma, nunca analizados. En la cola: la interfaz (`3b31ceed`, 0,23 ms) y los
draws del principio de la cola (`8c3e2137`, 0,48 ms, el mayor).
- [ ] Las fases 1, 3 y 4 aplicadas a los programas de vértices y píxeles más caros (A/B en partida
  y capturas).

### Fase 6: lockstep exacto (solo si la 1c dejó glitches en programas que valen)

- [ ] Diseño y prototipo del modelo de carriles sin lockstep:
  - lecturas exactas entre las mitades de la ola de 64;
  - LDS ordenada con barreras solo en puntos uniformes;
  - prototipo primero en `923c122b`;
  - sesiones largas sin `VK_ERROR_DEVICE_LOST`.

### Fase 7: cierre

- [ ] Todo lo aceptado por defecto, con el protocolo completo.
- [ ] Arreglar las diferencias visuales pendientes que se puedan sin perder lo ganado.
- [ ] Cifras finales frente al punto de partida (cola, fotograma, fps en las dos rutas) en
  `resultados.md` y `reanudar.md`; `CHANGELOG.md`.

## Calendario orientativo

| Fase | Esfuerzo | Riesgo |
| --- | --- | --- |
| 0 Banco mínimo | 1-2 jornadas | bajo |
| 1 Cotas rápidas | 2-3 jornadas (6 interruptores × protocolo) | bajo-medio (glitches) |
| 2 Opciones del juego | 1-2 jornadas + decisión del usuario | bajo |
| 3 Diagnóstico | 1-2 jornadas (app elevada) | bajo |
| 4 Traducción | 5-10 jornadas según la tabla | medio |
| 5 Draws | 2-3 jornadas | medio |
| 6 Lockstep exacto | 4-6 jornadas, solo si hace falta | alto (cuelgues) |
| 7 Cierre | 1-2 jornadas | bajo |

Jornadas de trabajo autónomo con el PC libre: cada medida en partida ocupa el juego.

## Puntos en los que se informa al usuario

- Al cerrar la fase 1: la primera cota y lo aceptado.
- En la fase 2: las opciones del juego con sus ms y capturas, para que decida.
- Al cerrar la fase 3: el margen real y el orden de la fase 4.
- Si una mejora solo funciona con un glitch: capturas, y decide él.
- Para la sesión con la app elevada (fase 3).
- Si una fase no llega a su comprobación tras 3 intentos.

## Diferencias visuales pendientes

Cambios aceptados con una diferencia visible pequeña (sin glitch), para arreglar cuando el
rendimiento esté ganado: cambio, commit, vistas afectadas y cómo se ve.

- (ninguna todavía)
