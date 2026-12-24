# Plan 3: hacia los 60 fps estables, después de la 0.4.2

Escrito el 2026-12-24. Sustituye el orden de "Hacia los 60 fps" de `CLAUDE.md`. Las cifras son de `resultados.md`.

## Dónde estamos

| Paseo de 2 min por 1-1, sin FG, 2026-12-24 (2 sesiones de cada) | fps medios | Peor ventana | Fotogramas de menos de 25 ms | Fotogramas a 60 fps |
| --- | --- | --- | --- | --- |
| Port original (v0.2.3), texturas completas, como venía | 18,8 / 14,2 | 4,0 / 3,4 | 18 / 22 % | sin dato |
| Port original con texturas reducidas | 48,4 / 47,7 | 38,3 / 37,4 | 78 / 78 % | sin dato |
| **Versión actual** | **54,7 / 54,8** | **40,3 / 41,0** | **91 / 91 %** | **78,0 / 78,6 %** |

Lo más lento del paseo son los 25-30 s posteriores a la llegada (~40-44 fps); después va a 56-59.

Fotograma por vista fija de 1-1, sin FG (objetivo: 16,7 ms): v08 15, v13 16, v10 19, v02 20, v15 20, v01 25, v06 32.

## Qué se mide

- **Regularidad:** fotogramas a 60 fps (<= 18,75 ms) caminando sin FG, y tirones de más de 50 ms en juego
  (`local-data/tirones-tipo.py`), separando los 20 s posteriores a llegar a un mapa.
- **Fotograma medio** en las 7 vistas, alternando dentro de una sesión.
- Cortes de sonido y VRAM en todas las pruebas. Tres parejas para aceptar un cambio por defecto.
- Una tarea se cierra si su prototipo da menos de 0,3 ms o no baja los tirones.

## Lo que sale del plan

**Pipelines hechos en partida.** En cinco partidas del usuario (del 21 al 23 de diciembre), solo 9 de 913 tirones llevan 8 ms o
más de pipelines, y 7 de ellos caen al llegar a un mapa (tarea 1). Los pipelines lentos (360-810 ms) se hacen sin parar el
juego. La cuenta de "~26 en 21 min" medía pipelines, no tirones.

## Tareas, por orden

### 1. Tirones al llegar a un mapa

En los paseos de prueba casi todos los tirones en juego caen en los 15-20 s posteriores a la llegada (-094919: 21 de 22).
En la partida -234401 del usuario, 21 de 73, el peor de 446 ms. En ellos la GPU suele estar a medias y el ejecutor espera al
juego o al recorrido, o prepara imágenes.

- [ ] Clasificar esos segundos fotograma a fotograma: `native timeline` y `DS_PACE_TRACE=2` tras la carga de 1-1 y 3-1.
- [ ] Separar lo que se hace por primera vez (texturas, imágenes, páginas de memoria) de lo que espera el juego.
- [ ] Prototipo sobre la causa mayor: adelantarlo a la pantalla de carga o repartirlo entre fotogramas.
- **Hecho cuando** los tirones de más de 50 ms de esos 20 s bajen a la mitad en tres parejas.

### 2. Subidas del port fuera del camino crítico (cota ~1 ms, todas las vistas)

Las copias de memoria del juego van delante del culling (0,5 ms) y en la cola del fotograma (~0,5).

- [ ] Hacerlas en cuanto el recorrido conoce los rangos, por la cola de transferencia (base:
  `local-data/patches/plan4-anillo-alineado-y-asincrono.patch`), sin pisar páginas que lea trabajo en vuelo.

### 3. Shaders: lo que queda (sin cota medida)

Es la línea que más ha dado a bajo nivel (~1,4 ms).

- [ ] Lo que diga `scripts/sass.py` de `b65ee39a31c6fa92` tras las lecturas en grupos.
- [x] Los draws (2026-12-24): la imagen final se dibuja al tamaño de la ventana (−0,20 ms con FG, −0,24 sin ella). Los materiales suman como mucho
  ~0,3 ms de shaders de píxel: no hay más que sacar ahí.

### 4. Copiar del anillo solo lo escrito (~0,7 ms de GPU)

- [ ] ~30 % de lo copiado nunca se escribe. Sin comparar con el fotograma anterior, que fue lo que salió caro.

### 5. Solape de fotogramas (cota 1,5-2,5 ms, riesgo alto)

`plan-solape.md`. Parado tras tres intentos: cierra el juego y va más lento.

- [ ] Primero, explicar qué espera el ejecutor. Si no se explica, no se retoma.

## Hasta dónde puede llegar

Sumando las cotas (~3-4 ms, más lo que den los shaders), v02, v10 y v15 podrían bajar de 16,7 ms. **v01 y v06 no**: les faltan
8 y 15 ms. En las vistas muy abiertas no hay una idea conocida que llegue a 60 fps propios con la misma imagen; ahí quedan
Frame Generation o bajar calidad, que decide el usuario.
