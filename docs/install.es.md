# Instalar, actualizar y desinstalar

[Volver a la página principal](../README.es.md) · [English](install.md)

## La carpeta del juego

Necesitas tu propia copia de Demon's Souls de PS5 (PPSA01341, o la versión de Estados Unidos, PPSA01342), actualizada a la 01.007.000. La carpeta debe contener:

- `eboot.bin`, descifrado.
- `sce_module`, con `libc.prx` y `libSceNpCppWebApi.prx` descifrados.
- `sce_sys` y las carpetas de datos del juego.

Los archivos descifrados también pueden estar en una subcarpeta llamada `decrypted`. El launcher comprueba todo esto al elegir la carpeta y dice qué falta.

## Instalar

1. Descarga `LoneShade-<versión>.zip` de la [última versión](../../../releases/latest).
2. Haz clic derecho en el zip, pulsa **Extraer todo...** y elige una carpeta, por ejemplo `C:\Juegos\LoneShade`. No uses "Archivos de programa": Windows no deja escribir ahí al launcher.
3. Abre `LoneShade.exe`. Si Windows muestra un aviso, pulsa **Más información** y **Ejecutar de todas formas**: el programa no está firmado.
4. Pulsa **Elegir...** y selecciona la carpeta del juego.
5. Pulsa **Jugar**.

La primera vez se preparan los shaders antes de abrir el juego. En el PC de pruebas (Ryzen 7 5800X y RTX 5060 Ti) tarda unos 25 minutos. Puedes detenerlo: la próxima vez sigue por donde iba. En un portátil con batería el juego se abre sin prepararlos, así que enchúfalo la primera vez.

Los shaders se preparan otra vez si cambias de tarjeta, actualizas su controlador o instalas otra versión de Lone Shade.

## Si ya usas Regaliant

Lone Shade usa las mismas carpetas, así que conserva tus partidas y ajustes. Los shaders son distintos: cada vez que cambies de uno a otro se prepararán de nuevo.

Para tenerlos separados, crea un archivo vacío llamado `portable.txt` junto a `LoneShade.exe` antes de abrirlo. Todo se guardará entonces en una carpeta `user` a su lado.

## Actualizar

Cierra el juego y el launcher, y descomprime la versión nueva encima de la anterior. Las partidas y los ajustes se conservan. El launcher no busca actualizaciones por su cuenta.

## Dónde se guarda todo

- Partidas y ajustes: `%APPDATA%\Regaliant`.
- Shaders y registros: `%LOCALAPPDATA%\Regaliant`.
- Archivos de NVIDIA: junto al programa, en `upscalers`, con una copia en `%APPDATA%\Regaliant\nvidia` para no descargarlos otra vez con cada versión.

El juego copia cada partida en `%APPDATA%\Regaliant\save-backups` antes de cambiarla por primera vez en cada sesión.

## Si el juego no arranca

Abre un terminal en la carpeta de Lone Shade y escribe `.\regaliant.exe --safe-mode`. Esa vez usa los ajustes básicos, en una ventana y sin DLSS, FSR ni XeSS.

## Desinstalar

Borra la carpeta de Lone Shade. Si tampoco quieres conservar las partidas, los ajustes y los shaders, borra las dos carpetas `Regaliant` de arriba.
