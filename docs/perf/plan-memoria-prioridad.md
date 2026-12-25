# Plan: que el juego conserve su memoria de vídeo con otros programas abiertos

Escrito el 2026-12-25. Resultados en `resultados.md`, «Memoria de vídeo con otros programas abiertos».

**Estado:** hechos los pasos 0 (registro), 1 (Windows no respeta ninguna prioridad) y 2 (launcher de 382 a 78 MiB). El 3, probado tres veces y descartado. Quedan una
partida del usuario con sus programas abiertos y la 0.9.2, el 4 (hoja de la interfaz en BC7) y el 5.

## El problema, medido en las partidas del usuario

RTX 5060 Ti de 8 GB, 0.9.1, FG x2, DLSS Equilibrado (la de las 14:17, a 1708x960).

| Partida (2026-12-25) | Otros programas | Fuera de la tarjeta | GPU por fotograma | fps sin FG |
| --- | --- | --- | --- | --- |
| -111803 | pocos | ~0 (un pico de 155 MiB al cambiar de mapa: 51 ms) | 14-18 ms | 45-55 |
| -141658, desde 180 s | varios | 120-380 MiB | 39-59 ms | 15-22 |
| -152547, desde 165 s | los mismos y un navegador | 120-385 MiB | 37-59 ms | 13-22 |
| -153545 | cerrados, y «Dar prioridad al juego» puesto | ~30 MiB (normal) | 14-17 ms | 41-53 |

- «Fuera de la tarjeta» = memoria que cuenta Vulkan para el proceso menos la que Windows cuenta en la tarjeta (`the card:`).
- El límite que da Windows casi no cambia entre las partidas buenas y las malas (6,3-6,7 GB). El port se guía solo por él: en -152547 anotó
  «video memory has room» y no liberó nada mientras le sacaban memoria.
- En las malas, lo expulsado no vuelve en minutos. En -111803 volvió solo en menos de 10 s.
- Sin saber: qué programa la ocupaba, qué bloques nuestros salen, y si en -153545 habría bastado con el interruptor.

- **Sospecha (del usuario): sitio libre que no se aprovecha.** En -141658 hubo 5.992 MiB nuestros en la tarjeta a los 148 s; desde los 208 s
  había 5.440-5.760 con 90-380 fuera, sin que los demás programas crecieran. En -152547, 5.350 con 129 fuera y, dos minutos después, 5.770.
  Encaja con que Windows o el driver no devuelvan lo expulsado. Sin demostrar: el registro no guarda el total ocupado de la tarjeta.

## Qué ofrece Windows

- **Reserva** (`IDXGIAdapter3::SetVideoMemoryReservation`): es una indicación, no una garantía, y según Microsoft nunca sube el límite. El
  2026-12-24 dio E_INVALIDARG con 3.600 y 5.000 MiB; no consta que se probara por debajo de `AvailableForReservation`.
- **Prioridad de cada bloque** (`VK_EXT_memory_priority`): ya la usamos. Microsoft no dice que se compare entre programas distintos.
- **Prioridad del proceso en la GPU** (`D3DKMTSetProcessSchedulingPriorityClass`): documentada para el turno de GPU, no para la memoria.
- **Quitar memoria a otro programa:** ninguna función en las páginas leídas. Lo que funciona es que deje de dibujar (minimizarlo: 757 a 40 MiB).

Conclusión: no hay un «reserva 7 GB para este juego». Se consigue sumando: que los demás suelten, que el port pida menos y que reaccione.

## Pasos, por orden

### 0. Saber si sobra sitio cuando cae

- [ ] Anotar en `the card:` el total ocupado de la tarjeta (NVML, ya lo lee el overlay) y los programas que más retienen (`Local Usage`, no
      `Dedicated Usage`, que exagera).
- [ ] Con la caída: si la tarjeta está llena, mandan los pasos 2, 4 y 5. Si queda sitio y hay memoria nuestra fuera, manda el 3: hacerla volver.

### 1. Banco sin el juego: qué respeta Windows

`local-data/vram-pulso.py` hace de juego y `scripts/vram-ballast.py` de otro programa que dibuja. Una cosa cada vez, midiendo cuánto conserva
el primero (`Local Usage`) y cuánto tarda en usarla:

- [ ] Reserva al valor de `AvailableForReservation` y a la mitad.
- [ ] Prioridad del proceso en la GPU: por encima de lo normal y alta. No la de tiempo real.
- [ ] Bloques con prioridad 1,0 frente a 0,5, con el otro programa a 0,5: si la prioridad cuenta entre programas.
- [ ] Al irse el otro programa: si lo expulsado vuelve solo, volviendo a poner la prioridad, o solo rehaciendo el bloque.

**Sigue adelante** lo que conserve al menos 200 MiB más en tres repeticiones. Lo demás se descarta.

### 2. El launcher suelta su memoria mientras se juega

El launcher retiene 382 MiB con la ventana abierta (medido hoy con `Local Usage`), más que ningún otro programa. Al jugar se minimiza.

- [ ] Medir cuánto retiene minimizado y con el juego pidiendo memoria.
- [ ] Si son más de 50 MiB: cerrar su dispositivo gráfico al arrancar el juego y rehacerlo al volver.

El launcher se lleva en el otro chat: coordinar antes de tocarlo.

### 3. El port se entera de que le han sacado memoria

- [ ] En el hilo de memoria (`exec.rs`, junto a `VRAM_CRITICAL`), calcular lo expulsado con `hostload::ours_vram`.
- [ ] Más de 100 MiB durante 3 s: usar como límite lo que de verdad cabe, y no el de Windows. Entra en marcha la liberación que ya existe
      (huecos, páginas sin usar, texturas sin usar). Las texturas no bajan de calidad.
- [ ] Subir ese límite poco a poco cuando no haya nada fuera, sin oscilar.
- [ ] Si el paso 1 dice que lo expulsado no vuelve solo, rehacer los bloques afectados, empezando por las imágenes que escribe la GPU.
- [ ] Línea en el registro y aviso en el overlay: «x MB fuera de la tarjeta». Hoy el overlay no lo muestra.

Tests de la decisión (entrar, mantenerse, salir, datos que faltan) antes del código. Variable para apagarlo y comparar.

### 4. Pedir menos, sin bajar las texturas

Más margen antes de que Windows saque nada. Ya estaba en la lista de tareas:

- [ ] Hoja de la interfaz en BC7: -240 MiB. Es la que crece al abrir menús, así que puede ayudar en el cambio de equipo.
- [ ] Sombras en D16: -160 MiB, con riesgo de defectos. Solo si lo anterior no basta.

### 5. Los demás programas

- [ ] Medir «Dar prioridad al juego» con los programas del usuario abiertos: ¿basta sin cerrarlos?
- [ ] Si basta: aviso en el launcher al pulsar Jugar cuando otros programas ocupen mucho y el interruptor esté apagado, sin lista de programas.
- [ ] Dejarlo puesto de serie (pide al usuario: minimiza sus ventanas).

No se congelan ni se cierran programas ajenos: cortaría una llamada y puede chocar con el antitrampas de otro juego.

## Cómo se comprueba

- Reproducir la caída con `vram-ballast.py 1300` y paseo por 1-1 con FG; tres parejas con y sin el cambio, alternadas.
- **Hecho cuando**, con 1.300 MiB ocupados, la GPU no pase de 25 ms por fotograma de forma sostenida, haya menos de 100 MiB fuera, y sin nada
  ocupado los fps sean los mismos.
- Además: abrir y cerrar el menú de equipo varias veces, cortes de sonido, tirones y `glitch-check.py`.
- Al final, una partida del usuario con sus programas abiertos.
- Tres intentos fallidos en un paso: se documenta y se pasa al siguiente.
