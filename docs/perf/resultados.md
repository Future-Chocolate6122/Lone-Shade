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

Pendiente: saber con `DS_MEM_TOP=1` qué reservas son y si esa memoria está residente o solo
comprometida.
