# Solapar fotogramas: el arranque de N+1 antes del DLSS y la interfaz de N

Estado: diseño (2026-12-19). Retoma lo descartado en `resultados.md` ("¿Puede ir el arranque del
fotograma N+1 antes que el DLSS y la interfaz del N?").

## Qué se gana

La CPU del juego espera, en cada fotograma, la etiqueta del culling de N+1. Su trabajo de GPU (**B**,
~1,7 ms con perfil) está grabado detrás de la cola de N (**A**: del TAA al flip; DLSS 1,6 e interfaz
1,3 ms con perfil, -230510). Con B antes que A, la CPU sigue ~2,4 ms antes. La GPU hace lo mismo, y la
imagen de N sale ~1,4 ms más tarde. Cota: 1,5-2,5 ms por fotograma en todas las vistas.

## Qué comparten A y B

Censo de las 7 vistas (-230103, `native hazard`; un flip por vista):

| Bloque | Tamaño | B | A |
| --- | --- | --- | --- |
| 0x1008880010 | 0xc70 | lo escribe y después lo lee | lo lee y lo escribe |
| 0x100ed7fcb0 | 0x2d0 | ídem | ídem |
| 0x1007b25950 (dentro de un relleno de 4 MiB de B) | 0x20 | lo escribe | lo lee |
| 0x10090bf0d0 | 4 | lo escribe | lo lee |

- Ninguna imagen ni render target en común.
- B no lee nada de A: lo que lee lo ha reescrito antes B (6 de 7 vistas sin excepción; en la otra, 32
  bytes en 0x1008880b10 del programa `d0e2c01d5d45f0a9`, por comprobar).
- A sí lee valores anteriores a A en los cuatro bloques: B no puede machacarlos antes.

## Cómo

En la misma cola de Vulkan, con barreras completas entre tramos:

1. copiar los bloques compartidos a un búfer aparte (`viejo`);
2. B;
3. copiar los bloques a otro (`nuevo`) y reponer `viejo`;
4. A;
5. reponer `nuevo`.

En el port:

- El ejecutor graba A en búferes de órdenes propios y los retiene hasta tener B, o hasta que la GPU
  vaya a quedarse sin trabajo.
- La línea de tiempo principal no puede ver B terminado antes que A: libera memoria por valores. B
  avisa en otro semáforo, que solo mira la entrega de etiquetas al juego.
- Los rangos compartidos se buscan en cada fotograma, no se fijan por dirección: si aparece un solape
  que no sea "B escribe, A lee" en bloques pequeños, ese fotograma va en el orden de siempre.

## Pasos

1. Prototipo sin reponer los bloques (imagen incorrecta): mide la ganancia real en las 7 vistas. Si no
   llega a 1 ms de media, se cierra.
2. Guardar y reponer los bloques; `glitch-check.py` y capturas en las 7 vistas.
3. Detección por fotograma y vuelta al orden normal ante cualquier duda.
4. Caminando, tres parejas; después, otras zonas del juego.

## Primer prototipo (2026-12-19, parado tras tres intentos)

Parche en `local-data/patches/solape-prototipo.patch` (`native set overlap 0|1`, apagado; sobre
`46b06678`). El hilo de envío retiene la cola de N hasta enviar el arranque de N+1; el arranque avisa
en otra línea de tiempo; los cuatro bloques se guardan y reponen con copias.

| Intento | Solapa | Resultado en v01 |
| --- | --- | --- |
| 1. Sin reponer los bloques (-231621) | sí | el juego se cierra a los 1,4 s (eboot+0xa2e810) |
| 2. Con reposición (-232141) | 41 de 65 fotogramas | mismo cierre (eboot+0xa2e820) |
| 3. Además, marcas de escritura guardadas (-232648) | 43 de 74 | mismo cierre, a los 6,8 s |

- El paso 1 del plan no sirve como estaba: sin reponer los bloques, el resto de N+1 usa constantes de
  N y el juego se cierra antes de poder medir.
- **Va más lento, no más rápido:** 10,4 y 28,5 fps en los tramos con el solape, frente a 40,7 sin él. El
  ejecutor pasa a esperar (en -232141, 67,8 ms por flip en subidas). Esas esperas están por explicar; la
  ganancia de 1,5-2,5 ms sigue siendo una cota, no una medida.
- 24-31 finales salieron en el orden normal: la GPU se quedó sin trabajo antes de llegar el arranque.
- El cierre es del juego leyendo una lista que escribe la GPU (0x100907b020, geometría virtual; la
  escriben las colas 0x28 y 0x38 fuera de los dos tramos). Uno de los datos leídos en el primer
  intento no era válido; en el segundo apuntaba a un objeto nulo.

Por mirar si se retoma, por orden: (1) qué espera el ejecutor; (2) si la CPU del juego da por
terminado N al ver el culling de N+1 y reutiliza memoria que la cola de N aún lee; (3) el orden en que
se entregan los resultados de las colas 0x28 y 0x38.
