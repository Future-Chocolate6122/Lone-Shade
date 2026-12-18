# Proyecto: shaders traducidos más rápidos (2026-12-18)

> Estado: **preparado, sin empezar.** Se empieza con la orden del usuario. Se ejecuta por bloques
> y en orden. Cada bloque acaba en una comprobación que decide si se sigue, se reordena o se para.
> Los pasos usan casillas (`- [ ]`).

**Objetivo:** que los programas del juego traducidos a SPIR-V tarden menos en la GPU, sin cambiar
la imagen. Lo que importa es la cola del fotograma: tras la última entrega del juego, la GPU hace
la iluminación y el posproceso, DLSS y la interfaz, y el juego espera a que termine para seguir
con el fotograma siguiente. Cada milisegundo que se quite ahí acorta el fotograma casi entero.

**Por qué ahora:** las mediciones del 2026-12-18 (`resultados.md`, "La cola del fotograma") dicen:
- lo que crece con la resolución son los cómputos del juego, todos en esa cola;
- el resto de palancas del port son de 0,5-1 ms cada una;
- reordenar la cola con el arranque del fotograma siguiente no es posible: comparten búferes
  (`resultados.md`, "¿Puede ir el arranque…").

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
  `noguards`) ninguna gana. `noguards` da ~0,1 ms en dos programas. Sin lockstep sería ~0,6 ms en
  cinco programas, pero no es correcto tal como está.
- **FMA:** las multiplicaciones y sumas llevan `NoContraction` (sin FMA) porque fusionarlas
  todas cambiaba los téxeles elegidos en los bordes. Cuesta ~4 % del binario en `b65ee39a`. Con
  el criterio de la regla 1, una FMA selectiva (solo en cálculos que no acaben en coordenadas,
  índices ni comparaciones) es candidata del bloque 4.
- **Draws:** sus shaders (vértices y píxeles) no se han analizado nunca.

## Meta y techo realista

- **Indicador principal:** ms de GPU de la cola del fotograma (`scripts/gprof-tail.py`) y de cada
  programa (`scripts/gprof-programs.py`), siempre por parejas A/B. Los fps y el fotograma
  (`timeline-stats.py`, `perf-report.py`) confirman al final de cada bloque, en las dos rutas
  (vistas fijas y caminando).
- **Meta del proyecto:** quitar ~2 ms reales de la cola en Calidad, un 45 % de los ~4,3 ms de
  shaders del juego que hay en ella. Más lo que caiga fuera de la cola, que alivia la GPU entera.
- **Honestidad sobre el techo:** aun logrando la meta, el fotograma en Calidad quedaría en
  ~20-21 ms (~48-50 fps). Para 60 estables en Calidad hacen falta además otras piezas (subidas
  del port, DLSS) o una resolución interna menor, que decide el usuario. El bloque 3 dirá cuánto
  margen real hay. Si sale poco, se para y se informa antes de seguir.

## Reglas del proyecto

1. **Cambios visuales razonables, sí; glitches, no** (criterio del usuario, 2026-12-18). Se
   aceptan cambios visuales siempre que ganen rendimiento o encaminen a ganarlo y no rompan la
   imagen: nada de parpadeos, manchas, geometría o sombras rotas, ni artefactos en movimiento. Las
   diferencias pequeñas se anotan en "Diferencias visuales pendientes" (al final) y se arreglan
   cuando el rendimiento ya esté ganado. Cómo se comprueba:
   - **Cambios que reorganizan sin tocar la aritmética** (saltos, guardas, selects, lecturas
     adelantadas, registros, constantes plegadas): deberían dar un resultado idéntico bit a bit.
     Si no lo dan, casi seguro es un fallo de traducción y se investiga antes de seguir: el bit a
     bit se usa como detector de errores, no como límite de calidad.
   - **Cambios aritméticos** (FMA, orden de sumas, 16 bits, aproximaciones de `rcp`, `sqrt` o
     `exp`): cambian los últimos bits por fuerza. Capturas de las 7 vistas con mapa de diferencias
     y una secuencia en movimiento (TAA y DLSS acumulan el error). Pasan si no hay glitches. Lo
     que se note pero no rompa la imagen se apunta como pendiente.
   - Cambiar la calidad elegida por el usuario (modo de DLSS, texturas) sigue siendo decisión
     suya.
2. **Sin cuelgues de GPU.** Ninguna barrera en código divergente. Una forma nueva entra apagada,
   con su variable de entorno, y solo pasa a ser la de por defecto tras las comprobaciones del
   bloque 11.
3. **Sin tirones nuevos.** El tiempo de creación de pipelines de los programas tocados no puede
   crecer más de un 50 %, ni ninguno pasar de 2 s (`native-gpu pipe-stats` da el tiempo).
4. **Un cambio, una medida, un commit.** Cada cambio lleva su A/B, su comprobación de
   resultado, las pruebas del workspace (`scripts\cargo.ps1 test --workspace`) y su sección en
   `resultados.md`. Lo descartado se guarda como parche en `local-data/patches`.
5. **Datos del juego fuera de Git.** Volcados de SPIR-V, código máquina, capturas de dispatches,
   imágenes: todo en `local-data`. Al repositorio solo van herramientas, código del traductor y
   cifras.
6. Lo demás, como siempre: rama `perf/herramientas`, sin `git push`, decisiones menores en
   `DECISIONES.md`, sin subagentes salvo que el usuario lo pida.

## Bloques

Orden: 1 → 2 → 3 son obligatorios y van primero: son las herramientas y el diagnóstico. Del 4 al
8 se ordenan con la tabla del bloque 3 (ms esperados por esfuerzo). El 9 va el último de los de
cómputo, por su riesgo. El 10 va después. El 11 se aplica a cada cambio que quede por defecto y
cierra el proyecto.

### Bloque 1: medir un programa en segundos (herramienta)

Hoy, cada A/B de un programa pide dos sesiones de ~6 minutos con ruido entre ellas. El bloque
deja dos formas de medir mucho más rápidas.

- [ ] **1a. A/B dentro de una misma sesión.**
  - Un temporizador solo para los programas listados (`DS_NATIVE_PROG_TIMER=<hash>+…`): dos
    marcas de tiempo alrededor de cada dispatch suyo, sin el coste del perfil completo.
  - Junto con el mecanismo de formas que ya existe (`DS_NATIVE_FORMS`,
    `DS_NATIVE_FORM_PROGS`, `native set form <n>`), la forma se alterna cada flip.
  - Así una sola sesión da la forma A y la B del mismo programa en fotogramas vecinos, sobre los
    mismos datos.
  - Script `scripts/prog-ab.py`: mediana por forma, por vista y la diferencia emparejada.
- [ ] **1b. Banco fuera del juego.** Extender `native replay` / `native-gpu replay-check`, que hoy
  dejan fuera los programas con imágenes (todos los caros las usan):
  - capturar también el contenido de las imágenes que lee y escribe el dispatch;
  - recrearlas en `replay-check`;
  - ejecutar el dispatch N veces con marcas de tiempo (`native-gpu replay-bench <job> --forms …
    --reps N`).
  - Una forma se prueba así en segundos, sin arrancar el juego.
- **Comprobación:**
  - el tiempo del banco y el del juego coinciden en ±15 % para los 5 programas más caros;
  - la forma por defecto contra sí misma da una diferencia menor que 0,01 ms;
  - el A/B de 1a repite `noguards` en `b65ee39a` (~−0,06 ms).
- **Si 1b resulta demasiado costoso** (imágenes con compresión, formatos raros): se sigue solo con
  1a, y la corrección se resuelve en el bloque 2 por capturas.

### Bloque 2: comprobar que el resultado no cambia (herramienta)

- [ ] **2a. Comparación exacta en el banco.** Con 1b, cada forma nueva se compara bit a bit con la
  forma por defecto sobre el mismo dispatch capturado, en todas sus salidas (búferes e imágenes).
  También con el intérprete (`rdna::emu`) donde lo admita.
- [ ] **2b. Comparación en partida.** Capturas de las 7 vistas con la forma nueva frente a la de
  por defecto (`-RouteShots`, el comparador de `perf-report.py`), para lo que el banco no cubra
  (draws, programas encadenados) y para los cambios aritméticos: diferencia por píxel (máxima y
  porcentaje de píxeles que cambian), un mapa de diferencias para revisar bordes y sombras, y una
  secuencia en movimiento para TAA y DLSS.
- **Comprobación:**
  - una forma que se sabe correcta (`noguards`) da salidas idénticas;
  - una que se sabe aproximada (`nolock` en `923c122b`, que avisa de lecturas entre mitades de
    la ola) da diferencias y las señala.

### Bloque 3: dónde se va el tiempo, instrucción a instrucción (diagnóstico)

- [ ] **3a. Coste por instrucción del juego.**
  - **Fuente de partida:** el perfilador de shaders de Nsight Graphics, ya usado en la tarea 5 del
    plan 2 por `ngfx-mcp.exe`. Da muestras y paradas por línea de SPIR-V. Con `--lines` en la
    traducción, cada `OpLine` nombra la instrucción del juego de la que sale.
  - **Si el servidor de consultas da también el código máquina** (SASS) por línea, se usa. Si no,
    el binario que deja Nsight (`ucode.elf`) se desensambla con `nvdisasm`, del CUDA Toolkit. Eso
    pide instalarlo: **pide al usuario**. El script que lo extraiga se escribe en este bloque: el
    `local-data/native-tools/sass.sh` que cita `native-gpu` no existe.
  - **Script nuevo `scripts/sass-cost.py`:** muestras (y, con SASS, instrucciones de máquina) por
    instrucción del juego, agrupadas por código de operación y por "sobrecoste" de la traducción:
    - guardas por carril;
    - selects de EXEC;
    - conversiones;
    - direcciones de memoria;
    - cadena de descriptores;
    - movimientos de registros.

    Para los 10 programas de la tabla.
- [ ] **3b. Techo por programa.**
  - **Cota inferior:** una instrucción de máquina por instrucción del juego y carril, al ritmo de
    emisión de la tarjeta. Dice cuánto margen tiene cada programa.
  - **Paradas:** junto a las paradas por línea del perfilador de Nsight (ya leídas en el plan 2,
    tarea 5), separa lo que es expansión de lo que es latencia de memoria.
- [ ] **3c. Tabla de candidatos.** Cada fuente de sobrecoste con los ms que vale en la cola, el
  esfuerzo estimado y el bloque (4-9) que la ataca. Ordena el resto del proyecto.
- **Comprobación y decisión:**
  - si la expansión evitable vale menos de ~0,8 ms en la cola, el proyecto se reduce a lo que
    salga en la tabla y se informa al usuario antes de seguir;
  - si la mayor parte es latencia de memoria, pasan delante los bloques 5 y 7.

### Bloque 4: traducción más barata instrucción a instrucción (riesgo bajo)

Cambios locales en `crates/rdna/src/translate/alu.rs` y `mem.rs`, uno por cada clase cara de la
tabla del bloque 3. Ejemplos a confirmar con los datos:
- `v_cndmask`, `v_bfe` y `v_bfi`, `v_med3`, empaquetados de 16 bits y conversiones;
- copias de valores que el driver no elimina;
- cálculos de dirección repetidos.

- [ ] **FMA selectiva:** fusionar multiplicación y suma solo donde el valor no llegue a una
  coordenada, un índice o una comparación (análisis de usos en el traductor). Nivel aritmético de
  la regla 1.
- [ ] Por cada clase:
  1. la nueva traducción;
  2. una prueba unitaria en `rdna` con el resultado exacto;
  3. banco o A/B;
  4. comparación del bloque 2.
- **Comprobación:** al menos −0,3 ms en la cola entre todos los cambios del bloque, o se cierra
  con lo medido.

### Bloque 5: memoria e imágenes (la cadena índice → descriptor → lectura)

Cada lectura de imagen lee primero su índice del búfer de registros, luego el descriptor del
montón y luego el téxel. Esa cadena es la parada más frecuente.

- [ ] **5a. Índices de imagen subidos.** Leídos una vez al empezar el programa en lugar de en cada
  lectura (son uniformes: salen de los registros escalares).
- [ ] **5b. Cargas escalares agrupadas y adelantadas** donde la forma actual (`lean`, `groups`) no
  llega.
- [ ] **5c. Lecturas de imagen adelantadas** dentro de su bloque, para que la latencia se solape con
  cálculo.
- **Comprobación:** baja la parada por memoria (LGSB) del perfilador en los programas tocados, y
  los ms en el A/B.

### Bloque 6: control de flujo y máscaras

BRANCH (7-16 %) y SELECT (~20 %) vienen de cómo se emula EXEC: un `if` por tramo de instrucciones
con el bit del carril.
- [ ] **6a. Select en lugar de salto** en tramos cortos.
- [ ] **6b. Ampliar `known_active`**, para que donde EXEC se sabe lleno no haya ni guarda ni select.
- [ ] **6c. Tramos uniformes:** en la ola como subgrupo, decidir una vez por subgrupo cuando la
  condición lo es.
- **Comprobación:** baja BRANCH y SELECT en el perfilador, y los ms en el A/B; salidas idénticas.

### Bloque 7: registros y ocupación

Con 2 carriles por invocación, `b65ee39a` y `bf0460d4` usan 248-255 registros (8 warps por SM).
Sin lockstep, con la mitad de registros, `b65ee39a` apenas ganaba (−0,03 ms). Así que este bloque
depende de lo que diga el bloque 3.
- [ ] **7a. Intercalar los dos carriles** de cada invocación, para que el driver tenga instrucciones
  independientes (paralelismo dentro del hilo) en lugar de más warps.
- [ ] **7b. Acortar la vida de los valores** (registros del juego que la traducción mantiene vivos
  sin necesidad) y medir registros con `pipe-stats`.
- **Comprobación:** menos registros o menos parada por WAIT, y ms en el A/B.

### Bloque 8: especialización por valores estables

Muchos datos de entrada de un programa (registros escalares de usuario, constantes, descriptores)
valen lo mismo fotograma tras fotograma.
- [ ] **8a. Censo:** por programa caro, qué entradas no cambian en una sesión.
- [ ] **8b. Variante especializada** con esas entradas como constantes (el driver pliega cargas,
  ramas y direcciones):
  - la variante tiene una guarda: si un valor cambia, se usa la genérica;
  - se compila en segundo plano, sin tirones (el mecanismo de pipelines ya precompilados,
    `pbin`).
- **Comprobación:**
  - 8a dice si hay entradas estables que pesen; si no, el bloque se cierra sin 8b;
  - con 8b, ms en el A/B y salidas idénticas.

### Bloque 9: modelo de carriles sin lockstep (riesgo alto)

Cota medida: ~0,6 ms en cinco programas (`cb83739f` −0,32, `923c122b` −0,14, `61c638df` −0,11).
Pide dos cosas:
- lecturas exactas entre las dos mitades de la ola de 64 (`v_readlane` de los carriles 31 y 63);
- orden de la LDS sin lockstep, con barreras solo en puntos uniformes.
- [ ] **9a. Diseño escrito** con los casos que hoy avisan (`native-compile --inspect <hash>
  --nolock`) y cómo se resuelve cada uno sin barreras en código divergente.
- [ ] **9b. Prototipo** en `923c122b` (el más pequeño de los que avisan). Banco y comparación bit a
  bit, y sesiones largas sin `VK_ERROR_DEVICE_LOST`.
- [ ] **9c. Extender** a `cb83739f` y `61c638df`.
- **Comprobación:** salidas idénticas, ningún cuelgue en 5 sesiones completas, ms en el A/B.

### Bloque 10: shaders de los draws

2,67 ms por fotograma, nunca analizados. En la cola están la interfaz (`3b31ceed`, 0,23 ms) y
los draws del principio de la cola (`8c3e2137`, 0,48 ms, el mayor). El resto de los draws va
antes en el fotograma.
- [ ] **10a.** Los bloques 3 y 4 aplicados a los programas de vértices y píxeles más caros (sin
  banco fuera del juego: A/B en partida y capturas).
- **Comprobación:** ms en el A/B de 1a; capturas iguales.

### Bloque 11: integración y cierre

Por cada cambio que vaya a quedar por defecto:
- [ ] Las dos rutas (vistas fijas y caminando), 3 parejas alternadas; gana o es neutro en las dos.
- [ ] Capturas de las 7 vistas iguales a las del control; ningún cuelgue ni cierre en las
  sesiones.
- [ ] Tiempo de creación de pipelines dentro de la regla 3; primera sesión con la caché vacía sin
  tirones nuevos.
- [ ] Pruebas del workspace; `CHANGELOG.md`, `docs/settings.md` si hay una opción nueva.

Al cerrar el proyecto: cifras finales (cola, fotograma, fps en las dos rutas) frente al punto de
partida, en `resultados.md` y `reanudar.md`.

## Esfuerzo estimado

| Bloque | Esfuerzo | Riesgo |
| --- | --- | --- |
| 1 Medida rápida | 1-2 jornadas (1b es lo largo) | bajo |
| 2 Corrección | 1 jornada | bajo |
| 3 Diagnóstico | 1-2 jornadas (necesita la app elevada para Nsight) | bajo |
| 4 Instrucción a instrucción | 1-3 jornadas | bajo |
| 5 Memoria e imágenes | 2-3 jornadas | medio |
| 6 Control de flujo | 2-3 jornadas | medio |
| 7 Registros | 2-3 jornadas | medio |
| 8 Especialización | 3-4 jornadas | medio |
| 9 Sin lockstep | 4-6 jornadas | alto (cuelgues) |
| 10 Draws | 2-3 jornadas | medio |
| 11 Integración | por cambio | bajo |

Las jornadas son de trabajo autónomo con el PC libre: cada medida en partida ocupa el juego.

## Puntos en los que se informa al usuario

- Al cerrar el bloque 3: el margen real que hay y el orden resultante.
- Si un bloque no llega a su comprobación tras 3 intentos.
- Si un cambio que gana rendimiento solo funciona con un glitch: se le enseñan las capturas y
  decide él.
- Para la sesión con la app elevada que pide Nsight Graphics (bloque 3).
- Si hace falta instalar el CUDA Toolkit para `nvdisasm` (bloque 3a).

## Diferencias visuales pendientes

Cambios que quedaron con una diferencia visible pequeña (sin glitch), para arreglar cuando el
rendimiento esté ganado: cambio, commit, vistas afectadas y cómo se ve.

- (ninguna todavía)
