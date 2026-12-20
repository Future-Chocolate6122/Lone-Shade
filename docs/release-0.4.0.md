# Lone Shade 0.4.0

Primera versión de Lone Shade, un port no oficial de Demon's Souls (PS5) para Windows. Es una versión modificada de [Regaliant](https://github.com/SulphurS16/Regaliant) 0.2.3, de SulphurS16.

**Necesitas tu propia copia del juego.** Aquí no hay archivos del juego ni claves.

## Novedades

- **Launcher nuevo, en español.** Eliges la carpeta del juego y pulsas Jugar.
- **Más fps.** De unos 40 a unos 52 caminando por el nivel 1-1, en un Ryzen 7 5800X con una RTX 5060 Ti de 8 GB y DLSS en Calidad.
- **Menos tirones en tarjetas de 8 GB.** Las texturas ocupan hasta 1 GB menos de memoria de vídeo con la misma imagen, y DLSS ya no se apaga cuando la memoria se llena.
- **DLSS, FSR, XeSS o TAA**, a elegir en el launcher. En las NVIDIA RTX viene elegido DLSS.
- **Frame Generation en tarjetas de 8 GB.** El juego ya no se cierra al cargar un nivel con la de DLSS. Se activa desde el launcher.
- **Texturas según tu tarjeta:** reducidas hasta 10 GB y completas desde 12 GB. Se puede cambiar en Ajustes avanzados.
- **El juego se abre en pantalla completa.** Con Alt+Intro pasa a una ventana.

Para ganar fps, los objetos lejanos pasan un poco antes a modelos más sencillos y la luz indirecta se actualiza cada dos fotogramas.

## Instalación

1. Descarga `LoneShade-0.4.0.zip` y descomprímelo en una carpeta.
2. Abre `LoneShade.exe` y elige la carpeta del juego: versión 01.007.000, con sus archivos ya descifrados ([guía de instalación](https://github.com/Future-Chocolate6122/Lone-Shade/blob/main/docs/install.md)).
3. Pulsa **Jugar**. La primera vez se preparan los shaders, unos 25 minutos o más según el PC.

Windows puede mostrar un aviso porque el programa no está firmado: pulsa **Más información** y **Ejecutar de todas formas**.

Los archivos de DLSS no van en el zip. El launcher ofrece descargarlos de NVIDIA, si aceptas su licencia.

**Si vienes de Regaliant,** conservas tus partidas y ajustes, pero los shaders se preparan otra vez.

## Requisitos

- Windows 10 u 11 de 64 bits.
- Tarjeta gráfica con Vulkan 1.3 y 6 GB o más.
- Procesador con AVX2.
- 32 GB de RAM recomendados y unos 5 GB libres para los shaders.

## Problemas conocidos

- Los 60 fps no son estables en las zonas más cargadas.
- Frame Generation hace que se vea más fluido, pero el mando no responde antes y puede haber algunos tirones más. Activarla o desactivarla obliga a preparar los shaders otra vez.
- A veces la niebla tiñe la pantalla de negro, blanco, verde o azul. Se quita al reiniciar el juego.
- No se ha probado en tarjetas AMD ni Intel, ni una partida completa.

Si encuentras un fallo, abre un aviso en este repositorio, no en el de Regaliant.

## Créditos y licencia

El mérito del port es de SulphurS16 y de quienes han contribuido a Regaliant; todos están en [CONTRIBUTORS.md](https://github.com/Future-Chocolate6122/Lone-Shade/blob/main/CONTRIBUTORS.md). Lone Shade es software libre bajo la GPL-3.0 o posterior, y su código fuente es el de la etiqueta `v0.4.0`. No está afiliado a Sony Interactive Entertainment, Bluepoint Games ni FromSoftware.

SHA-256 de `LoneShade-0.4.0.zip`: `9EF5940CC60CCB0E3591208CC6959BF7ED1505AC4240235303EDC150E462E4B3`
