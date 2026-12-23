# Plan: la niebla de la pantalla de carga

Preparado el 2026-12-23. **Sin empezar:** espera el visto bueno del usuario. Sustituye al paso B de `plan-memoria-mapas.md`.

Fallo descrito por el usuario: la niebla parpadea en algunas zonas, se oscurece de más y da saltos raros.

## Qué se sabe

- La niebla son partículas que el juego dibuja en una textura propia (`loading_fog`), que la interfaz muestra después a
  pantalla completa. No pasa por la escena 3D.
- Con FG de NVIDIA, las capturas de 1-1 y 4-3 (-174901) salen limpias. Con el de AMD, la mitad de los fotogramas de la
  niebla son copias del anterior (-180536). Eso puede explicar los saltos, no el oscurecimiento ni el parpadeo por zonas.
- Las capturas de -174901 guardaron de media 45 y 23 imágenes por segundo. No se ha comprobado si faltan fotogramas, así
  que "sale limpia" no es definitivo.
- El port ya tuvo un fallo parecido: las nubes de la carga desaparecían a los pocos fotogramas porque una página de
  memoria la escribían a la vez la GPU y la CPU (comentario en `native_rt/exec.rs`, runs -222421 y -222914).

## Causas posibles y qué las distingue

| Causa | Qué se vería | Prueba que la separa |
|---|---|---|
| A. Frame Generation | Fotogramas malos solo entre los del juego | FG apagado, NVIDIA y AMD |
| B. Datos de las partículas mezclados entre CPU y GPU | Grupos de partículas que saltan o faltan, también sin FG | Volcar `loading_fog` y los datos de sus partículas |
| C. La textura se muestra a medio dibujar, o la de otro fotograma | Zonas oscuras durante un fotograma | Comparar la textura con la imagen final |
| D. Memoria de vídeo llena: imágenes soltadas y rehechas en negro | Solo con poca VRAM o al volver a un mapa | Con y sin 512 MiB ocupados |
| E. Reescalado, HDR o ritmo de presentación | La textura está bien y la imagen final no | TAA y DLSS; límite de fps |
| F. Es así en el juego original | Igual en todas las variantes y en la PS5 | Vídeo de la PS5 |

## Método

Cada paso tiene una salida clara. No se corrige nada hasta tener el fallo grabado y su causa separada.

### Paso 1. Tener el fallo delante

1. Fijar con el usuario cuándo lo ve: archipiedra, menú o ambas; qué mapa; qué FG. Sirve un vídeo del móvil.
2. Comprobar el instrumento: que las ráfagas no pierden fotogramas en la carga y que Mayús+F10 guarda imágenes con el
   renderer actual (esa tecla usa otra vía de captura que la orden `burst`). Si no, corregirlo.
3. Reproducirlo con los ajustes del usuario: su versión, su FG, pantalla completa y con sonido, viajando como lo hace él.

**Salida:** una ráfaga donde se vea el fallo y `burst-flicker.py` lo señale. **Si no sale en 3 intentos,** se da al
usuario una versión que grabe sola las pantallas de carga en su PC (solo en local), y se sigue con esa grabación.

### Paso 2. Separar la causa

Primero la prueba que más descarta, cambiando una sola cosa cada vez y con dos cargas por variante:

1. FG apagado. Si el fallo desaparece, es A; si sigue, A queda fuera.
2. Textura `loading_fog` frente a imagen final del mismo fotograma. Si la textura ya está mal, es B, C o D; si está
   bien, es E.
3. Según lo anterior: VRAM holgada o llena (D), interruptores del reparto de páginas entre CPU y GPU (B), orden de
   escritura y lectura de la textura (C), TAA y límite de fps (E).
4. Comparar con un vídeo de la PS5 antes de llamar fallo a algo que es del juego (F).

**Salida:** un cambio que quita el fallo y otro que lo devuelve, repetido dos veces.

### Paso 3. Corregir

- Un arreglo por causa, lo más pequeño posible, con su interruptor `DS_...` para comparar.
- Si hay más de una causa (por ejemplo, saltos por el FG de AMD y oscurecimiento por otra cosa), una por una.
- Si es A y no tiene arreglo limpio, la salida conservadora es apagar FG solo durante la pantalla de carga.

### Paso 4. Validar

- La carga que fallaba, 3 veces con el arreglo y 3 sin él: el fallo sale sin él y nunca con él.
- Cargas de 1-1, 4-3 y el Nexo, con FG de NVIDIA, de AMD y sin FG: sin zonas que cambien y vuelvan de un fotograma a otro.
- La carga no se alarga más de 1 s, y los fps y los tirones de la ruta habitual no empeoran.
- Pasan las pruebas y no hay cortes de sonido.
- El usuario lo confirma en su pantalla. Hasta entonces, no se da por cerrado.
