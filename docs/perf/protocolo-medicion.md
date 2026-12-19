# Protocolo de medición

Sirve para que dos sesiones se puedan comparar: la misma partida, el mismo recorrido, los mismos
ajustes y el PC en el mismo estado. Tú juegas y yo analizo el log.

## Objetivo que se mide

Propuesto y pendiente de confirmar:

- 2560x1440 sin bordes, DLSS Calidad, sin generación de fotogramas y el resto por defecto.
- En el recorrido fijo: media de 60 fps y 1 % de mínimos de al menos 50 fps.
- Sesiones de 1 hora sin cierres, sin que DLSS se apague y sin fallos visuales.

## Herramientas

- `scripts\perf-run.ps1` arranca el juego con `DS_GPU=1`, recibe las variables de diagnóstico y
  guarda `perf-run.json` en la carpeta del run (`local-data\runs\<fecha-hora>`). Ese archivo
  recoge las variables, los argumentos, el commit, los ajustes de PC y de pantalla, y el estado
  del PC al empezar y al acabar: RAM libre, archivo de paginación, VRAM ocupada y los procesos
  más grandes. Cada 10 s pide al juego una línea `frametimes` con la media, los percentiles
  p50/p90/p99 y el máximo de los tiempos de fotograma de esa ventana.
- `scripts\perf-report.py` resume un run o compara dos.

## Partida y recorrido fijos

La primera partida fue nueva: personaje creado hacia t≈136 s y unos 2-3 minutos de juego. La RAM
se agotó a t≈277 s. Un recorrido corto al principio del juego basta para reproducir el
problema, así que no hace falta avanzar más.

1. Juega hasta un punto fácil de repetir, cerca del principio (al empezar el tutorial, con
   control del personaje) y sal del juego desde el menú, para que se guarde.
2. Copia esa partida con un nombre:

   ```powershell
   scripts\perf-run.ps1 -SaveSnapshot recorrido1
   ```

3. Cada medición restaura esa copia con `-Save recorrido1`. El juego guarda mientras juegas, así
   que sin restaurarla cada sesión empezaría en un punto distinto. La partida que hubiera antes
   se copia a `local-data\perf-saves\_before-<fecha-hora>`.
4. El recorrido: desde que carga la partida, avanza por el camino del tutorial siempre igual, sin
   pararte en menús, durante 10 minutos o hasta que el juego se hunda. Si mueres, sigue desde
   donde reaparezcas. Apunta la hora a la que tomas el control: me sirve para recortar el
   análisis con `--from`.

## Recorrido automático

`-Route` hace que el juego juegue solo y no necesita a nadie delante:

```powershell
scripts\perf-run.ps1 -Label ruta -Save recorrido1 -Route 1-1 -RouteMinutes 8
```

1. Se salta los logos (`+cp11_debug_skipSplashScreens=1` en la línea de comandos de desarrollo
   del juego, solo durante esa sesión).
2. `scripts\perf-route.py` pulsa Cross en la pantalla de título y en el menú principal,
   continúa la partida sin conexión y manda `automation inplay`.
3. Con el HUD visible, el runtime corta la espera inicial del guion de automatización del juego
   (el de sus desarrolladores). El guion hace al jugador inmortal, carga los niveles pedidos y los
   recorre con un patrón fijo de sticks: 4 s adelante, giro, 3 s adelante y giro de vuelta. Cada
   10 s marca una ventana de fotogramas con nombre (`1-1 01`, `1-1 02`…).
4. Al acabar el guion se cierra el juego. Los pasos quedan en `perf-route.txt`, en la carpeta del
   run.

Las esperas del guion cuentan tiempo de juego: a 4 fps, un tramo de 10 s tarda más de dos
minutos. Por eso el recorrido se corta a 1,5 veces los minutos pedidos más 2 minutos de tiempo
real, y el informe dice cuántos tramos llegó a hacer. Cuántos tramos se completan ya es una
medida.

El comando de control `automation inplay` es un cambio del runtime en esta rama (`main.rs` y
`prepplay.rs`). Hace falta compilar dsport con él (`scripts\cargo.ps1 build --release`).

Los textos que espera el conductor ("PULSA CUALQUIER BOTÓN", "Continuar offline") están en inglés
y en español. Con el juego en otro idioma hay que añadirlos en `perf-route.py`.

El patrón no es un recorrido "jugado": el personaje puede chocar con paredes. Lo que importa es
que sea igual en cada sesión. `-RouteShots` añade una captura por minuto para revisar a ojo que
se ve bien. Las capturas son imágenes del juego y se quedan en la carpeta del run.

## Ajustes

En el juego (SETTINGS > PC), antes de la primera medición, y sin tocarlos entre sesiones:

- Window Mode: Borderless, 2560x1440, 240 Hz (el juego limita a 60).
- Anti-Aliasing / Upscaler: DLSS. Upscaling: Quality.
- Frame Generation: Off.
- Performance Overlay: Off (va aparte del log y el análisis no lo necesita).
- Todo lo demás por defecto.

`perf-run.json` guarda `pcsettings.txt` y `display.txt` en cada sesión, así que un cambio
involuntario se ve al comparar.

## Antes de medir

- Reinicia el PC si lleva muchas horas encendido, o al menos cierra lo que no hace falta:
  navegadores, Discord, Steam/Epic, OBS, Wallpaper Engine, otros juegos, las grabaciones de
  NVIDIA (Instant Replay) y el software RGB.
- Deja abierto solo Claude (minimizado) y una terminal de PowerShell.
- Usa siempre el mismo plan de energía (Equilibrado o Alto rendimiento).
- Mínimos al empezar (`perf-run.json` > `pc_at_start`): 24 GB de RAM libre y menos de 1 GB de
  VRAM ocupada por otros programas. En la primera partida había unos 8-9 GB ocupados por otros
  programas.
- No cambies el archivo de paginación sin hablarlo antes. Ahora es automático, con 2,5 GB
  asignados.

## Cuánto dura cada prueba

| Prueba | Duración | Para qué |
| --- | --- | --- |
| Humo | `-Seconds 120 -Silent`, sin jugar | Comprobar que una compilación arranca y presenta |
| Recorrido | 10 min de juego (unos 13 min de sesión) | Medir fps, mínimos, tirones y memoria; comparar cambios |
| Resistencia | 60 min de juego, mismo arranque | Cierres, DLSS que se apaga, VRAM y RAM que crecen sin parar |

Cada cambio se mide con dos recorridos para ver cuánto varía de una sesión a otra. Una diferencia
menor que esa variación no cuenta.

## Comandos

Recorrido de referencia:

```powershell
scripts\perf-run.ps1 -Label base -Save recorrido1
```

Recorrido con variables de diagnóstico:

```powershell
scripts\perf-run.ps1 -Label vram85 -Save recorrido1 -Env @{ DS_NATIVE_PRESSURE_VRAM_PCT = '85' }
```

Análisis de la última sesión, de dos sesiones, o de una parte:

```powershell
python scripts\perf-report.py --last
```

```powershell
python scripts\perf-report.py 20261215-222029 20261216-190000
```

```powershell
python scripts\perf-report.py --last --from 140 --to 740
```

## Qué mide el análisis y con qué límites

- Media de fps: de las líneas `N pictures of the executor's shown` (una cada 600 imágenes). Es
  exacta por ventana.
- 1 % y 0,1 % de mínimos: de las líneas `frametimes` (solo en sesiones con `perf-run.ps1`). El
  p99 de cada ventana de 10 s es exacto. El 1 % de toda la sesión sale de un histograma
  redondeado a vblanks de 60 Hz, así que se da como intervalo. El 0,1 % es exacto mientras
  ninguna ventana tenga más de 5 de los peores fotogramas. Para cifras exactas por fotograma hace
  falta PresentMon (ver `herramientas.md`). Sin líneas `frametimes` (runs viejos) solo hay una
  cota desde los tirones.
- Tirones: las líneas `hitch:` del runtime. Un tirón es un fotograma al menos 1,5 veces la
  mediana de los 60 anteriores y al menos un vblank más largo que ella. Cada tirón se cuenta por
  la causa que su línea pone primero en `longest:`, y también por la causa que más ms suma.
- Memoria: las líneas `native exec: memory:` (cada ~10 s).
- Reescaladores: los cambios de reescalador y de resolución, los fallos de `slEvaluateFeature`,
  los avisos de `sl.log` y la calidad automática de texturas.

## Nada del juego en Git

Los runs, las partidas copiadas (`local-data\perf-saves`) y los informes viven en `local-data`,
que Git ignora. En la rama solo van los scripts y estos documentos.

## Fotogramas a 60 fps (2026-12-19)

- El objetivo se mide con **"fotogramas a 60 fps (<= 18,75 ms)"**. Hasta hoy el informe daba
  "fotogramas en un vblank", que cuenta como uno todo lo que dure menos de 25 ms: a 240 Hz, un
  fotograma un refresco tarde (20,8 ms, 48 fps) entraba. Ejemplo, partida del usuario -155131:
  92,7 % con la medida antigua, 65,8 % a 60 fps, 24,3 % un refresco tarde, 9,9 % más.
- Las sesiones desatendidas corren con el monitor apagado: el port no puede seguir sus refrescos
  (`display clock: ... cannot be waited for`) y usa su temporizador. Sin límite no cambia nada (240
  Hz igualmente). **Con el límite de 60, un fotograma tarde dura 33 ms en vez de 21**, cosa que no
  ocurre con el monitor encendido: para probar con límite, `DS_DISPLAY_SIM=240`.
