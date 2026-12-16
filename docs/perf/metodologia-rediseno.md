# Metodología: rediseñar la entrega de resultados de la GPU dentro del fotograma

Objetivo: 60 fps estables en 1-1, es decir, que cada fotograma quepa en un vblank (16,7 ms), en un
Ryzen 7 5800X con RTX 5060 Ti 8 GB. Hoy, con la v0.2.3: ~40 fps caminando y el 58-65 % de los
fotogramas en un vblank; en las vistas fijas, 36-38 fps y el 46-51 %.

## De dónde se parte (medido, `resultados.md`)

- La GPU no se satura: los SM emiten instrucciones menos de un 25 % del tiempo y se usa un 5-7 % del
  ancho de banda de la VRAM (métricas de Nsight, run 20261216-171455).
- Ningún hilo está saturado: el recorrido del port va al 61 % en la vista más lenta, los del juego
  al 16-25 % (run -165457).
- Retrasar el recorrido ~2 ms por fotograma no cambia los fps (run -170940).
- Retrasar 2 ms la entrega de resultados de la GPU al juego cuesta 2,2-2,8 ms por fotograma en las
  vistas medias y rápidas, y casi nada en las pesadas (run -172114).
- El juego lee sin esperas resultados que su GPU calcula dentro del fotograma (máscaras del frustum
  culling, conteos del culling de índices): en la PS5 ya están; aquí el port lo hace esperar
  (`cullread.rs`, `alone_wait_writes`). Sus trabajos también esperan etiquetas que escribe la GPU
  (`jobidle.rs`).

Inferido: el fotograma es una cadena de esperas entre el juego, el port y la GPU, sin un eslabón
saturado. Lo que lo alarga es la latencia de cada vuelta GPU → juego y cuántas vueltas hay en el
camino crítico, no el trabajo de nadie.

## Principios

1. **Medir cada eslabón con su propia métrica.** Los fps solo se mueven cuando cambia el eslabón
   crítico de ese momento; un cambio bueno puede no moverlos todavía. Cada prototipo dice qué
   eslabón acorta y se comprueba que lo acorta.
2. **Prueba causal antes que hipótesis.** Un eslabón está en el camino crítico si retrasarlo
   alarga el fotograma (inyección de retraso, como `DS_NATIVE_GUEST_DELAY_US` y
   `DS_NATIVE_WALK_DELAY_US`). La pendiente (ms de fotograma por ms de retraso) es su peso.
3. **Cota antes de construir.** Con el mapa y las pendientes se calcula cuánto daría quitar del
   todo cada latencia. Si la suma de todo no lleva a 60 fps, se sabe antes de invertir semanas.
4. **Un prototipo por eslabón, desactivable** con una variable `DS_*`, de menor a mayor riesgo.
5. **Estadísticas, no ejemplos**: cada eslabón se mide sobre cientos de fotogramas de la partida
   (no del arranque). Una línea suelta del log o un fotograma sirven para formular una hipótesis,
   no para actuar.
6. **Validación fija**: las dos rutas (vistas fijas y caminando), dos sesiones cada una, capturas
   comparadas con el control (`perf-report.py` con dos runs), detector del fallo de la niebla y
   pruebas (`cargo test -p dsport -p native`). Una mejora debe verse en las dos rutas.
7. **Camino propio**: el proyecto sigue aparte del original (decisión del usuario, 2026-12-16). No se
   coordina con upstream ni se fusionan sus versiones nuevas salvo que el usuario lo pida; la base
   es la v0.2.3 ya fusionada.

## Paso 1: el mapa de la cadena

Para cada fotograma, cada vez que el juego necesita un resultado de la GPU: qué es, cuánto espera
y de qué tramos está hecha la espera.

### Eslabones

| # | Tramo | Hoy se mide |
| --- | --- | --- |
| E1 | El juego entrega una parte del fotograma (envío) | sí (`DS_NATIVE_SUBMIT_TIMELINE`) |
| E2 | El port la recorre, lista, ejecuta y graba hasta el envío a Vulkan | sí (cadena por tramo) |
| E3 | La GPU la ejecuta | sí (Nsight, perfil propio) |
| E4 | El hilo `native-guest` ve que la GPU terminó | junto con E3 ("GPU hasta que lo ve el juego") |
| E5 | `native-guest` aplica los efectos: etiquetas y write-backs en la memoria del juego | parcial |
| E6 | El juego lo ve y sigue | no |

E6 tiene tres formas:

- **E6a: lecturas esperadas por el port** (`alone_wait_writes`): máscaras del frustum culling,
  conteos, otras lecturas de resultados. Hoy solo hay un total de la sesión.
- **E6b: trabajos del juego que esperan una etiqueta** (`jobidle`): el trabajo se coge y se
  devuelve hasta que la etiqueta cambia. Falta el tiempo de la etiqueta escrita al trabajo en
  marcha.
- **E6c: esperas de una cola de la GPU por otra** (`WAIT_REG_MEM` del juego entre colas): las
  resuelve el ejecutor; falta su tiempo por fotograma.

### Instrumentación (`DS_NATIVE_CHAIN_MAP=1`)

Por tramo de la ruta (las líneas `window "<nombre>"` que ya existen), una línea más con:

- E6a por tipo (máscaras, conteos, otras por asignador): esperas por fotograma, ms por fotograma
  y máximo.
- E6b: etiquetas que despiertan trabajos por fotograma y la latencia etiqueta → trabajo en marcha
  (mediana y p90).
- E4 + E5 separados de E3: del fin del envío en la GPU (marca de tiempo de GPU al final del
  command buffer) a que `native-guest` lo ve, y a que escribe sus efectos.
- E6c: esperas entre colas por fotograma y su tiempo.

`perf-report.py` las lee y las compara entre runs, como las de la cadena. Se valida que el mapa
explica lo medido: la suma por fotograma de las esperas en el camino crítico debe acercarse a la
diferencia entre el fotograma y el trabajo de la GPU, y las pendientes de los retrasos inyectados
deben corresponder a los eslabones que el mapa marca como críticos.

Primer caso: las máscaras del frustum culling (`cullread::wait_masks`), que el juego consulta en
cada fotograma antes de recorrer los objetos para dibujarlos.

## Paso 2: la cota

- Una inyección de retraso por eslabón (E4-E5, E6a, E6b) en las vistas medias y pesadas: su
  pendiente.
- Cota por eslabón: fotograma − pendiente × latencia medida del eslabón. Cota conjunta: los
  eslabones independientes a la vez.
- Decisión: si la cota conjunta en las vistas y caminando no deja el 90 % de los fotogramas en un
  vblank, el rediseño solo no llega a 60 fps; se documenta y se replantea (juntar con la fase 2,
  o el objetivo).

## Paso 3: prototipos, por pendiente × latencia

Candidatos (se ordenan con el mapa):

- **Etiquetas escritas por la GPU directamente** en memoria del juego visible por la CPU (memoria
  del host importada), sin esperar al hilo `native-guest` (E4-E5).
- **Esperas activas breves en los traspasos** entre hilos del port y al despertar trabajos del
  juego (E4, E6b), con un tope de tiempo para no robar CPU.
- **Adelantar las máscaras y conteos**: enviar a la GPU antes y por separado los dispatches que
  los producen, para que estén listos cuando el juego los lea (E6a).
- **Prioridad de la GPU** para el trabajo del que depende el juego (cola o envío aparte para lo
  que el juego espera).

Cada uno: variable para apagarlo, prueba de su eslabón con el mapa y validación completa.

## Paso 4: integración

Lo que pasa la validación se deja por defecto con su variable de vuelta atrás y se documenta en
`resultados.md`.
