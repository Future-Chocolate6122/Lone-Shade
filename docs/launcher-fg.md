# Frame Generation en el launcher: punto de partida

Para el chat que haga la interfaz. El diseño lo decide el usuario: preguntarle antes de programar.
Nada de esto está hecho en el launcher todavía.

> Hecho en la 0.4.0 (`crates/launcher-ui`, `crates/launcher-core`). El punto 3 está confirmado: la clave cambia con FG y el
> launcher nuevo la vuelve a pedir. Se conserva como antecedente.

## Qué hay

- Launcher: `crates/launcher` (Win32 nativo, textos en inglés). Página **Display** en `src/display.rs`:
  modo de ventana, monitor, resolución, refresco, Render Scale y límite de fps; `setting` y
  `set_settings` leen y escriben `Setting_PC_<id>` en `pcsettings.txt`.
- **Download DLSS...** (`src/dlss.rs`) baja los tres archivos de NVIDIA: `nvngx_dlss.dll`,
  `nvngx_dlssg.dll` (FG) y `NvLowLatencyVk.dll` (Reflex, obligatorio para DLSS-G).
- Ajuste: `Setting_PC_FrameGeneration` = 0 apagada, 1 = 2x, 2 = 3x, 3 = 4x. DLSS-G en RTX 40/50 (3x y 4x
  solo en RTX 50; otras dan 2x); FSR FG en las demás. El menú del juego oculta la opción si no se puede
  ofrecer (`framegen::may_offer`); el launcher no tiene hoy esa comprobación.

## Qué condiciona el diseño

1. **Se elige antes de jugar.** Con los registros como búfer uniforme, DLSS-G pierde la GPU; el modo se fija
   al arrancar (`main.rs`, `pcsettings::frame_generation_in`). Activada en partida espera al siguiente
   arranque, con aviso.
2. **Encenderla o apagarla cambia la clave de los shaders preparados:** se preparan otra vez (~23 min en
   este PC, en frío). Pasar de 2x a 3x o 4x no la cambia.
3. **El launcher comprueba esa clave una sola vez, al arrancar** (`shaders.rs`, `start_check`, que llama a
   `dsport --translation-fingerprint`, y este lee el ajuste). Si se cambia FG en el launcher hay que repetir
   la comprobación, o la página Shaders dirá que están listos cuando no lo están. Deducido del código, sin
   probar.
4. La FG no mejora la respuesta del mando: depende de los fps propios del juego.

## Ajustes y pruebas

- El launcher compilado en `target\release` usa `local-data\pcsettings.txt` (el mismo que
  `perf-run.ps1`); una copia instalada, `%APPDATA%\Regaliant`. En este PC FG está en 1 (2x).
- `regaliant-launcher.exe` de `target\release` es del 2026-12-16: recompilarlo antes de mirar nada.
- Sin probar: 3x y 4x, FSR FG y otras tarjetas.
