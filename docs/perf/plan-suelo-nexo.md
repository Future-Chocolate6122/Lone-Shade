# Plan: marcas oscuras en el suelo del Nexo

Aviso del usuario, 2026-12-25, con dos fotos de la pantalla. Versión 0.9.1, DLSS Equilibrado (interno 1492x840), Frame
Generation x2, límite de 60. Estudio hecho solo con las fotos, el código y los shaders: **no se ha lanzado el juego**, así que la
causa está sin demostrar.

## Lo que se sabe

- Las marcas siguen una cuadrícula fija de la pantalla, no del suelo. En la segunda foto se repiten cada 84 píxeles de foto y el
  píxel del monitor mide 3,14: unos 27 píxeles de monitor, ~16 de la resolución interna (16 × 2560/1492 = 27,5).
- Son triángulos y barras finas agrupados junto a los nudos de la cuadrícula.
- Solo salen en el disco pulido. La piedra de alrededor está limpia.

## Qué parte del dibujado es (deducido, por confirmar)

Los reflejos en pantalla del juego (SSR). Es lo que distingue el suelo pulido de la piedra, y crea los rayos en grupos de 8x8:
si trabaja a media resolución, 16 píxeles internos. El recorrido de los rayos avanza por una pirámide de profundidad con celdas de
2, 4, 8, 16... píxeles y, en cada borde de celda, empuja el rayo una milésima de celda. Un rayo que falla junto a un borde deja
una marca pegada a la cuadrícula.

| Programa | Paso |
| --- | --- |
| `78daa61a2ca1a072`, `5970cbb462060d6b` | elegir los bloques con reflejo |
| `d21a5fbf82362431` | crear los rayos |
| `316f99af574ae9c2`, `be86214d24610e01` | recorrer los rayos |
| `depthmips` (10 programas) | pirámide de profundidad |
| `923c122b30d4a7d1` y variantes | mezclar el reflejo con las sondas |

## Sospechosos, por orden

1. **Sumas y multiplicaciones fundidas (FMA), nuestro desde la 0.4.0** (600da3d7). Cambia el último bit de las cuentas de estos
   programas. El empuje de una milésima de celda da margen en el avance; la comparación de profundidad al salir del suelo, menos.
2. **Lecturas de datos, nuestro** (c866df8f, 5c376635): lecturas en grupos y registros por ventanas.
3. **Ya estaba en el port original:** la traducción de estos programas como una sola ola, el orden entre la pirámide y los
   rayos, o el tamaño interno de DLSS.

Descartado al leer el código:
- La traducción por carril no toca los programas de reflejos: ninguno está entre los 157.
- La tabla de tamaños de la pirámide, que se escribe y se lee sin barrera en el juego, sí queda ordenada en nuestra traducción.
- Los tamaños impares de la pirámide los trata el propio juego.

## Pasos

Con el PC libre. Cada sesión, unos 6 minutos.

1. **Reproducir.** `perf-run.ps1 -Route 0-1 -RouteViews -RouteAllViews` (8 vistas del Nexo) con los ajustes del usuario y capturas.
   Si ninguna mira al suelo, una cámara propia. Con esas capturas, un detector: puntos oscuros que se repiten cada 16 píxeles internos.
   *Hecho cuando* el detector separa el suelo malo de una zona limpia.
2. **Confirmar que son los reflejos.** La misma vista con `r_ssrMethod` apagado, y con `r_ssrMaxIterations` y
   `r_ssrRoughnessConeEnable` cambiados. Apagarlos es solo una prueba: el suelo perdería el reflejo. Si las marcas siguen, repetir con la
   luz indirecta y las sombras ambientales antes de continuar.
3. **¿Nuestro o del original?** La misma vista con `target\ab-v023` (original). Si está limpia, `ab-042` y `ab-090` acotan la versión.
4. **Encontrar el cambio**, en una sola sesión y con la misma cámara (`-RouteAbShots`, `DS_NATIVE_FORM_PROGS` con los programas de la
   tabla):
   - si es nuestro: `nofma`, `nogroups`, `ring`, de uno en uno, y después programa a programa;
   - si es del original: `now2`, dibujado interno a 2560x1440 frente a 1492x840, y una barrera completa entre la pirámide y los rayos.
5. **Arreglar solo los programas culpables.** Si es la FMA, excluir los de recorrido de rayos con una regla y su prueba, sin
   quitarla en el resto. Medir su coste con `prog-ab.py`.
6. **Comprobar.** Detector a cero en las 8 vistas del Nexo, con y sin FG; `glitch-check.py` en las 7 vistas de 1-1; mismos ms;
   pruebas de siempre. Al final, el usuario lo mira en su partida.

Si tres arreglos fallan, parar y replantear.

## Avisos

- Cambiar la forma de un shader obliga a prepararlo otra vez: decir en las notas cuánto tarda.
- `DS_NATIVE_LANES=1` significa dos cosas (traducción por carril y colas del ejecutor): no usarla en estas pruebas.
- Los volcados y las capturas se quedan en `local-data`.
