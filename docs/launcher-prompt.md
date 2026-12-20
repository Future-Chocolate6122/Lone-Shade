# Prompt: launcher nuevo de Regaliant

Borrador del 2026-12-20, pendiente de que el usuario lo apruebe. Paleta medida en la captura de Demon's Souls
que pasó el usuario; técnica revisada con Lone Hunter (`E:\lonehunter-windows`, solo lectura).

---

## Encargo

Crea el launcher nuevo de Regaliant, el port a PC de Demon's Souls: una ventana sencilla y cuidada desde la
que se elige la carpeta del juego, se ajustan dos opciones gráficas y se pulsa Jugar. El modelo de
distribución y acabado es el launcher de Lone Hunter (captura del usuario); los colores son los de Demon's
Souls. Lee antes `docs/launcher-fg.md` y `crates/launcher/src`.

## Alcance

Solo esto:

1. Elegir la carpeta del juego.
2. Activar o desactivar Frame Generation.
3. En ajustes avanzados, texturas completas o reducidas.
4. Jugar, con la preparación de shaders que haga falta antes.

Fuera por ahora: buscador, mods, logros, controles, gestión de partidas, perfiles de rendimiento,
personalización, 3x y 4x, archivos `.zar`. No dejes botones ni secciones vacías que los anuncien.

## Pantallas

Ventana de unos 1180 x 790, redimensionable, con barra lateral, zona central y barra inferior fija.

```
+------------------+--------------------------------------------+
| REGALIANT        |  DEMON'S SOULS                             |
| v0.2.3           |  [Listo para jugar]                        |
|                  |            (cabecera con niebla)           |
| > Jugar          +--------------------------------------------+
|   Gráficos       |  Carpeta del juego                         |
|                  |  C:\...\PPSA01341-app0        [Cambiar...] |
|                  |  Comprobación                              |
|                  |  v Juego: versión 01.007.000               |
|                  |  v Tarjeta: RTX 5060 Ti, 8 GB              |
|                  |  ! Shaders: se prepararán al jugar         |
|                  +--------------------------------------------+
|                  |  Estado en una línea             [ JUGAR ] |
+------------------+--------------------------------------------+
```

**Jugar**
- `Cambiar...` abre el selector de carpetas de Windows. La carpeta se comprueba al elegirla y solo se guarda
  si es válida; si no lo es, se dice qué falla y se conserva la anterior.
- Si ya había un `.zar` elegido, sigue funcionando y se muestra su ruta.
- Sin juego válido, Jugar está desactivado y la barra inferior dice qué falta.

**Gráficos**
- Interruptor **Frame Generation**. Texto: "Muestra un fotograma generado entre cada dos del juego. Se ve más
  fluido, pero el mando no responde antes."
- Desplegable **Ajustes avanzados**, cerrado al abrir. Dentro, **Texturas**, con dos opciones:
  - **Reducidas**: "Para tarjetas de 6 a 10 GB."
  - **Completas**: "Para tarjetas de 12 GB o más."
  - La que corresponde a la tarjeta detectada lleva la etiqueta "Recomendada" y es la de fábrica.
  - Completas en una tarjeta de menos de 12 GB se permite, con un aviso: el juego puede ir a tirones y DLSS
    puede apagarse por falta de memoria.

## Comportamiento

**Ajustes.** Son los archivos que ya lee el juego, en las rutas de `dsconfig::paths`. Se escriben al cambiar
cada opción y se conservan las demás líneas de `pcsettings.txt`.

| Opción | Clave | Valores |
| --- | --- | --- |
| Frame Generation | `Setting_PC_FrameGeneration` | 0 apagada, 1 = 2x. Si ya hay 2 o 3 (3x, 4x), se muestra activada y no se toca |
| Texturas | `Setting_PC_TextureDetail` | 0 automática, 1 completas, 2 reducidas |

- En texturas, elegir la opción recomendada escribe 0: el modo automático da lo mismo y además puede reducirlas
  si falta memoria. Elegir la otra escribe 1 o 2.
- El límite entre ambas es el del juego (`TEX_AUTO_BELOW_MIB`, 11264 MiB): no inventes otro.
- Mientras el juego corre, las opciones se bloquean, porque él escribe esos archivos. Al cerrarse, se releen.

**Frame Generation**
- En NVIDIA necesita tres archivos (`crates/launcher/src/dlss.rs`). Si faltan, al activarla se ofrece
  descargarlos; no se descarga nada sin que el jugador lo pida. Si no los descarga, vuelve a apagada.
- Encenderla o apagarla obliga a preparar otra vez los shaders (unos 23 minutos en el PC de pruebas). Se
  avisa antes de aplicar el cambio, con opción de cancelar.
- Tras cambiarla hay que repetir la comprobación de shaders. Hoy `shaders::start_check` solo se ejecuta una vez
  por sesión del launcher, así que sin este arreglo diría que están listos cuando no lo están.

**Jugar.** Si faltan shaders, primero se preparan, con progreso y botón para detener. Después se abre el juego y
el launcher se minimiza. Al salir, vuelve; si el juego terminó con error, muestra el motivo y un botón para
abrir los registros.

## Aspecto

- Del modelo: barra lateral oscura, cabecera con título grande en versalitas, tarjetas de borde fino y esquinas
  suaves, un solo botón principal abajo a la derecha y mucho aire.
- Títulos en Cinzel y texto en Inter, las mismas que usa Lone Hunter (licencia OFL; descárgalas de su fuente
  oficial con permiso del usuario), incluidas en el ejecutable y anotadas en
  `THIRD_PARTY.md`.
- El tono sale de las dos mitades de la captura: la piedra fría y la niebla de Boletaria para fondos y textos, el
  azul de las almas para lo activo y la brasa de los ojos del demonio para una sola cosa, el botón Jugar. Nada
  del rojo de Bloodborne.

| Uso | Color | Origen |
| --- | --- | --- |
| Fondo | `#0D1418` | piedra en sombra, oscurecida |
| Barra lateral | `#090E12` | la misma, más oscura |
| Tarjetas | `#151D23` | piedra en sombra |
| Bordes de tarjeta | `#343F47` | piedra |
| Bordes de controles | `#5B6F7C` | piedra clara |
| Texto | `#E8FCFD` | cielo |
| Texto secundario | `#9CB9CA` | niebla |
| Títulos | `#9CDCE9` | alma clara |
| Foco, iconos y correcto | `#6CC4E2` | alma |
| Opción activa (fondo, con texto claro) | `#266578` | alma en sombra |
| Botón Jugar (con texto `#0D1418`) | `#DA7342` | brasa |
| Error (siempre con icono) | `#E0605A` | añadido, no está en la captura |

- Contraste mínimo de 4,5:1 en el texto. Todo se maneja con teclado y el foco se ve. Nítido al 100, 150 y 200 %
  de escala de Windows.
- La cabecera lleva la imagen que eligió el usuario (claustro en ruinas con antorchas), oscurecida bajo el título.
  Falta confirmar su origen antes de guardarla en Git o publicarla. Nada de imágenes del juego ni de Lone Hunter.
- Textos en español, reunidos en un solo archivo para poder traducirlos.

## Técnica

- Rust, dentro del workspace. Interfaz con egui (`eframe`). Lone Hunter está hecho en Python con Tkinter y
  dibuja a mano su aspecto; seguirlo obligaría a repartir Python con Regaliant y a rehacer en él la lógica que ya
  existe en Rust. Los controles de Windows del launcher actual no dan este acabado sin dibujarlos a mano.
- Hazlo en un crate nuevo, `crates/launcher-ui`, con su propio ejecutable. El launcher actual sigue compilando
  y funcionando hasta que el usuario apruebe el cambio: conserva partidas, actualizaciones y desinstalación.
- Reutiliza la lógica que ya existe: `dsconfig` (rutas, comprobación del juego) y, de `crates/launcher`, la
  detección de la tarjeta, la descarga de DLSS, la preparación de shaders y el arranque del juego. Esa lógica
  está unida a la ventana actual: sepárala en módulos comunes, sin copiarla.
- La ventana nunca se bloquea: la comprobación, las descargas y la preparación van en otros hilos.
- De Lone Hunter se toma la distribución, no archivos: su descarga no trae el código del launcher, y sus
  imágenes y emblemas son de Bloodborne. No modifiques nada en `E:\lonehunter-windows`.

## Orden de trabajo

1. Maqueta de las dos pantallas con datos falsos. Enseña capturas y espera el visto bueno del usuario.
2. Separar la lógica común, con sus pruebas, sin cambiar el launcher actual.
3. Conectar carpeta, ajustes y Jugar.
4. Preparación de shaders, descarga de DLSS y errores.

Trabaja en una rama aparte con un commit por paso. No subas nada a GitHub ni borres archivos sin permiso.

## Hecho cuando

- Una carpeta válida se guarda y sigue ahí al reabrir; una inválida se rechaza con su motivo.
- Cada opción escribe el valor de la tabla y deja igual el resto de `pcsettings.txt` (prueba automática).
- La textura recomendada es correcta con 6, 8, 10, 12 y 16 GB (prueba automática).
- Cambiar Frame Generation vuelve a comprobar los shaders sin reiniciar el launcher.
- Jugar abre el juego con los ajustes elegidos, confirmado en el registro del juego.
- El launcher actual sigue funcionando y las pruebas del workspace siguen pasando.
- El usuario ha aprobado capturas de las dos pantallas al 100 y al 150 %.
