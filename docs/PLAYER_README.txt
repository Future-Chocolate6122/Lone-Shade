Lone Shade {VERSION} - port no oficial de Demon's Souls para Windows
=============================================================================

Basado en Regaliant, de SulphurS16. Necesitas tu propia copia del juego: aquí no
hay archivos del juego ni claves.


Qué necesitas
-------------
- Windows 10 u 11 de 64 bits.
- Una tarjeta gráfica con Vulkan 1.3 y 6 GB de memoria o más.
- Un procesador con AVX2: AMD Ryzen, o Intel desde 2013.
- 32 GB de RAM recomendados y unos 5 GB libres para los shaders.
- Demon's Souls de PS5 (PPSA01341 o PPSA01342), versión 01.007.000, en una
  carpeta, con eboot.bin, libc.prx y libSceNpCppWebApi.prx descifrados.


Cómo se usa
-----------
1. Descomprime el zip en una carpeta, por ejemplo C:\Juegos\LoneShade.
2. Abre LoneShade.exe. Si Windows muestra un aviso, pulsa "Más información" y
   "Ejecutar de todas formas": el programa no está firmado.
3. Pulsa "Elegir..." y selecciona la carpeta del juego.
4. Pulsa "Jugar". La primera vez se preparan los shaders, unos 25 minutos o más.


Opciones
--------
- Antialiasing y reescalado: DLSS (por defecto en las NVIDIA RTX), FSR, XeSS, el
  TAA del juego o ninguno.
- Frame Generation: se ve más fluido, pero el mando no responde antes. Viene
  activado: el de NVIDIA en las RTX 40 y 50, y el de AMD en las demás.
- Texturas (Ajustes avanzados): Reducidas para tarjetas de 6 a 10 GB, Completas
  para las de 12 GB o más.
- El juego se abre en pantalla completa. Con Alt+Intro pasa a una ventana.
- Dar prioridad al juego (Ajustes): minimiza las demás ventanas mientras juegas,
  para que no le quiten memoria de vídeo. Viene apagado.
- F10 muestra y oculta el rendimiento. Mayús+F10 guarda 60 fotogramas, para
  informar de un fallo de imagen.
- Todos los ajustes de PC están en el launcher. Dentro del juego, en
  SETTINGS > PC, quedan el ratón y las teclas.


Dónde se guarda todo
--------------------
- Partidas y ajustes: %APPDATA%\Regaliant
- Shaders y registros: %LOCALAPPDATA%\Regaliant
- Con un archivo vacío llamado portable.txt junto a LoneShade.exe, todo va a una
  carpeta "user" a su lado.


Si algo falla
-------------
- Si el juego no arranca, abre un terminal en esta carpeta y escribe:
  .\regaliant.exe --safe-mode
- Para informar de un fallo, pulsa "Ver registros" en el launcher y adjunta la
  carpeta de la última sesión en el repositorio de Lone Shade. No informes en el
  proyecto original: sus autores no mantienen esta versión.


Licencia
--------
Copyright (C) 2026 SulphurS16 y los contribuyentes de Regaliant.
Copyright (C) 2026 Future-Chocolate6122 (los cambios de Lone Shade).

Es una versión modificada de Regaliant 0.2.3. Es software libre bajo la GNU GPL
versión 3 o posterior, SIN NINGUNA GARANTÍA. El texto está en LICENSE.txt, con el
permiso adicional para DLSS y XeSS al final de este archivo. Los avisos de las
partes de terceros están en THIRD_PARTY_NOTICES.txt. El código fuente está en el
repositorio de GitHub de donde has descargado este programa.

No está afiliado a Sony Interactive Entertainment, Bluepoint Games ni
FromSoftware, ni cuenta con su aprobación. Tampoco tiene relación con Lone Hunter.

Additional permission under GNU GPL version 3 section 7: If you modify this
program, or any covered work, by linking or combining it with NVIDIA DLSS (the NGX
runtime nvngx_dlss.dll and the NVIDIA Streamline libraries) or Intel XeSS
(libxess.dll), or modified versions of those libraries, containing parts covered by
the terms of their own licenses, the licensors of this program grant you additional
permission to convey the resulting work. The Corresponding Source for a non-source
form of such a combination need not include the source code of those libraries.
