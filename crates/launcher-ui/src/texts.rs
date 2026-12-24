//! Every text the launcher shows, in one place to be translated.

use dsconfig::game::{Problem, VERSION};
use launcher_core::prepare::{Cause, Stale, code_text};
use launcher_core::settings::{AntiAliasing, FrameGeneration};

pub const APP: &str = "Lone Shade";
pub const GAME: &str = "Demon's Souls";
pub const BASED_ON: &str = "basado en Regaliant";

pub const NAV_PLAY: &str = "Jugar";
pub const NAV_SETTINGS: &str = "Ajustes";
pub const NAV_GRAPHICS: &str = "Gráficos";

pub const READY: &str = "Listo para jugar";
pub const CHOOSE_FOLDER: &str = "Elige la carpeta del juego";
pub const BAD_FOLDER: &str = "Revisa la carpeta del juego";
pub const CHECKING: &str = "Comprobando...";
pub const PREPARING: &str = "Preparando shaders";
pub const RUNNING: &str = "El juego está abierto";

pub const FOLDER: &str = "Carpeta del juego";
pub const NO_FOLDER: &str = "Ninguna carpeta elegida";
pub const FOLDER_HINT: &str = "La carpeta donde guardas tu copia del juego (PPSA01341 o PPSA01342).";
pub const PICK_FOLDER: &str = "Elige la carpeta de Demon's Souls (PPSA01341 o PPSA01342)";
pub const CHANGE: &str = "Cambiar...";
pub const CHOOSE: &str = "Elegir...";

pub const CHECKS: &str = "Comprobación";
pub const CHECK_GAME: &str = "Juego";
pub const CHECK_GPU: &str = "Tarjeta gráfica";
pub const CHECK_SHADERS: &str = "Shaders";
pub const GAME_MISSING: &str = "Falta elegir la carpeta";
pub const GPU_BAD: &str = "No se encontró ninguna compatible. Actualiza el controlador.";
pub const SHADERS_OK: &str = "Preparados";
pub const SHADERS_UNKNOWN: &str = "Se comprobarán al elegir el juego";
pub const SHADERS_GIVEN_UP: &str = "No se pudieron preparar: el juego los hará mientras juegas";
pub const PREPARE_AGAIN: &str = "Reintentar";

pub const PLAY: &str = "Jugar";
pub const STOP: &str = "Detener";
pub const STATUS_READY: &str = "Todo listo.";
pub const STATUS_NO_GAME: &str = "Primero elige la carpeta del juego.";
pub const STATUS_PREPARE: &str = "Antes de empezar se prepararán los shaders.";
pub const STATUS_PREPARING: &str = "El juego se abrirá al terminar.";
pub const STATUS_STOPPING: &str = "Deteniendo. Se terminan los shaders empezados...";
pub const STATUS_WAIT_CHECK: &str = "Comprobando el juego. Se abrirá al terminar.";
pub const STATUS_DOWNLOAD: &str = "Descargando los archivos de NVIDIA";
pub const NOTE_STOPPED: &str = "Preparación detenida. La próxima vez seguirá por donde iba.";
pub const NOTE_BATTERY: &str = "Con batería no se preparan los shaders. Enchufa el PC y vuelve a pulsar Jugar.";
pub const NOTE_LAST_CRASHED: &str = "La última partida no terminó bien.";
pub const OPEN_LOGS: &str = "Ver registros";

pub const START: &str = "Inicio";
pub const SKIP_INTRO: &str = "Saltar las cinemáticas de inicio";
pub const SKIP_INTRO_HINT: &str = "Quita los logos y corta el vídeo de introducción a los dos segundos, más o menos.";

pub const PROGRAMS: &str = "Memoria gráfica";
pub const CLOSE_PROGRAMS: &str = "Cerrar otros programas mientras se juega";
pub const CLOSE_PROGRAMS_HINT: &str = "Los que marques se cierran al pulsar Jugar y se vuelven a abrir al salir del juego. Guarda antes lo que tengas a medias.";
pub const PROGRAMS_READING: &str = "Mirando qué programas ocupan memoria gráfica...";
pub const PROGRAMS_NONE: &str = "Ningún programa abierto ocupa bastante memoria gráfica como para cerrarlo.";
pub const PROGRAM_NOT_OPEN: &str = "No está abierto";
pub const CLOSING_PROGRAMS: &str = "Cerrando los programas elegidos. El juego se abrirá después.";
pub const NOTE_ADMINISTRATOR: &str = "No se ha cerrado ningún programa: el launcher está abierto como administrador.";

/// The programs that did not close when asked.
pub fn stayed_open(names: &[String]) -> String {
    format!("Siguen abiertos porque no se dejaron cerrar: {}.", names.join(", "))
}

pub const AA: &str = "Antialiasing y reescalado";
pub const NVIDIA_MISSING: &str = "Faltan archivos de NVIDIA. Se ofrecerá descargarlos al pulsar Jugar.";
pub const DOWNLOAD_TITLE: &str = "Descargar de NVIDIA";
pub const NO_DOWNLOAD: &str = "No descargar";
pub const DOWNLOAD_THEN_SHADERS: &str = "Después hay que preparar otra vez los shaders, al pulsar Jugar. Puede tardar 25 minutos o más.";

pub const FG: &str = "Frame Generation";
pub const FG_HINT: &str = "Muestra un fotograma generado entre cada dos del juego. Se ve más fluido, pero el mando no responde antes.";
pub const SCREEN: &str = "Pantalla";
pub const MONITOR: &str = "Monitor";
pub const PRIMARY: &str = "El principal";
pub const RESOLUTION: &str = "Resolución de la pantalla";
pub const RESOLUTION_HINT: &str = "Solo en pantalla completa.";
pub const DESKTOP: &str = "La del escritorio";
pub const REFRESH: &str = "Frecuencia";
pub const REFRESH_HINT: &str = "Solo en pantalla completa. La automática mantiene el movimiento uniforme.";
pub const AUTOMATIC: &str = "Automática";
pub const INTERFACE: &str = "Interfaz";
pub const SOUND: &str = "Sonido";
pub const SOUND_DEVICE: &str = "Dispositivo";
pub const SYSTEM_DEFAULT: &str = "El de Windows";
pub const GAME_AND_SAVES: &str = "Partidas e idioma";

pub const ADVANCED: &str = "Ajustes avanzados";
pub const TEXTURES: &str = "Texturas";
pub const REDUCED: &str = "Reducidas";
pub const REDUCED_HINT: &str = "Para tarjetas de 6 a 10 GB.";
pub const FULL: &str = "Completas";
pub const FULL_HINT: &str = "Para tarjetas de 12 GB o más.";
pub const RECOMMENDED: &str = "Recomendada";
pub const FULL_WARNING: &str = "Tu tarjeta tiene menos de 12 GB. El juego puede ir a tirones y DLSS puede apagarse por falta de memoria.";
pub const LOCKED: &str = "Estas opciones se pueden cambiar con el juego cerrado y sin shaders preparándose.";

pub const FG_TITLE_ON: &str = "Activar Frame Generation";
pub const FG_TITLE_OFF: &str = "Desactivar Frame Generation";
pub const FG_CONFIRM: &str = "Con este cambio hay que preparar otra vez los shaders. Se hará al pulsar Jugar y puede tardar 25 minutos o más.";
pub const CANCEL: &str = "Cancelar";
pub const ACCEPT: &str = "Aceptar";
pub const TURN_ON: &str = "Activar";
pub const TURN_OFF: &str = "Desactivar";
pub const DOWNLOAD: &str = "Descargar";
pub const PLAY_ANYWAY: &str = "Jugar así";
pub const PREPARE: &str = "Preparar";

pub const LICENSE_DLSS: &str = "Licencia de DLSS";
pub const LICENSE_REFLEX: &str = "Licencia de Reflex";
pub const DOWNLOAD_FAILED: &str = "No se pudo descargar";

pub const CLOSE_TITLE: &str = "Los shaders se están preparando";
pub const CLOSE_TEXT: &str = "Si cierras ahora, la próxima vez seguirá por donde iba.";
pub const CLOSE: &str = "Cerrar";

pub const FAILED_TITLE: &str = "No se pudieron preparar los shaders";
pub const GAME_ERROR: &str = "El juego se cerró con un error";
pub const NOT_STARTED: &str = "No se pudo abrir el juego";
pub const NOT_SAVED: &str = "No se pudo guardar";
pub const FOLDER_REFUSED: &str = "Esa carpeta no sirve";
pub const DISK_TITLE: &str = "Queda poco espacio";
pub const CACHE_TITLE: &str = "Falta la carpeta de los shaders";
pub const CACHE_TEXT: &str = "No se encuentra la carpeta elegida para los shaders y los registros. Puede que su unidad esté desconectada. Conéctala y abre otra vez el launcher.";
pub const NO_WINDOW: &str = "No se pudo abrir la ventana. Actualiza el controlador de la tarjeta gráfica.";

pub fn version(v: &str, tested: bool) -> String {
    if tested { format!("Versión {v}") } else { format!("Versión {v}, con un ejecutable distinto del probado. Puede fallar.") }
}

pub fn preparing(part: f32, minutes: Option<u64>) -> String {
    let left = match minutes {
        Some(1) => " Queda 1 minuto.".to_string(),
        Some(m) => format!(" Quedan unos {m} minutos."),
        None => String::new(),
    };
    format!("{PREPARING}: {:.0} %.{left} {STATUS_PREPARING}", part * 100.0)
}

pub fn anti_aliasing(a: AntiAliasing) -> (&'static str, &'static str) {
    match a {
        AntiAliasing::Dlss => ("DLSS", "Reescalado de NVIDIA para tarjetas RTX. El juego se dibuja a menos resolución y se completa hasta la de tu pantalla."),
        AntiAliasing::Fsr => ("FSR", "Reescalado de AMD para cualquier tarjeta. El juego se dibuja a menos resolución y se completa hasta la de tu pantalla."),
        AntiAliasing::Xess => ("XeSS", "Reescalado de Intel para cualquier tarjeta. El juego se dibuja a menos resolución y se completa hasta la de tu pantalla."),
        AntiAliasing::Taa => ("TAA", "El suavizado original del juego, sin reescalado."),
        AntiAliasing::Off => ("Ninguno", "Sin suavizado. Los bordes se ven con dientes de sierra."),
    }
}

pub fn frame_generation(f: FrameGeneration) -> &'static str {
    match f {
        FrameGeneration::Off => "Desactivado",
        FrameGeneration::Nvidia => "NVIDIA (DLSS)",
        FrameGeneration::Amd => "AMD (FSR)",
    }
}

/// What is used when NVIDIA's files are not downloaded.
pub fn without_nvidia(dlss: bool, frame_generation: bool) -> &'static str {
    match (dlss, frame_generation) {
        (true, true) => "Sin los archivos de NVIDIA se usan el TAA del juego y el Frame Generation de AMD.",
        (true, false) => "Sin el archivo de NVIDIA se usa el TAA del juego.",
        _ => "Sin los archivos de NVIDIA se usa el Frame Generation de AMD.",
    }
}

/// The offer of NVIDIA's files; `after`: what comes with the answer.
pub fn download_text(frame_generation: bool, mb: u64, licences: usize, after: &str) -> String {
    let what = if frame_generation { "DLSS y Frame Generation" } else { "DLSS" };
    let licences = if licences > 1 { "sus licencias" } else { "su licencia" };
    let after = if after.is_empty() { String::new() } else { format!("\n\n{after}") };
    format!("Para usar {what} hacen falta archivos de NVIDIA ({mb} MB). Se descargan de sus repositorios en GitHub. Al descargarlos aceptas {licences}.{after}")
}

pub fn low_disk(free: &str) -> String {
    format!("Los shaders preparados ocupan hasta 5 GB y solo quedan {free} libres. ¿Los preparo de todas formas?")
}

pub fn versions_differ(game: &str) -> String {
    format!("El programa del juego es de la versión {game} y el launcher de la {}. Cierra el juego y descomprime otra vez la versión completa.", env!("CARGO_PKG_VERSION"))
}

pub fn stale(s: Stale) -> &'static str {
    match s {
        Stale::Never => "Se prepararán al pulsar Jugar",
        Stale::Card => "La tarjeta ha cambiado: se prepararán al pulsar Jugar",
        Stale::Driver => "El controlador ha cambiado: se prepararán al pulsar Jugar",
        Stale::Updated => "Ha habido cambios: se prepararán al pulsar Jugar",
    }
}

/// What a game folder lacks (`Problem`'s own text is English).
pub fn problem(p: &Problem) -> String {
    match p {
        Problem::NotFound => "Aquí no está Demon's Souls. Elige la carpeta que contiene eboot.bin y sce_sys.".into(),
        Problem::NotFoundInArchive => "En este archivo .zar no está Demon's Souls.".into(),
        Problem::Archive(e) => format!("No se pudo leer el archivo .zar ({e})."),
        Problem::OtherGame(id) => format!("Es otro juego ({id}). Hace falta Demon's Souls de PS5 (PPSA01341 o PPSA01342)."),
        Problem::Version(v) => format!("Es la versión {v}. Hace falta la {VERSION}."),
        Problem::Param(e) => format!("No se pudo leer sce_sys\\param.json ({e})."),
        Problem::NoExecutable => "Falta eboot.bin.".into(),
        Problem::Encrypted => "eboot.bin está cifrado. Hace falta el descifrado.".into(),
        Problem::NoModule(m) => format!("Falta {m} en sce_module."),
        Problem::EncryptedModule(m) => format!("{m} está cifrado. Hace falta el descifrado."),
        Problem::Unusable(file, e) => format!("No se pudo leer {file} ({e}). Cópialo otra vez."),
        Problem::MissingData(d) => format!("Falta la carpeta {d}. La copia del juego está incompleta."),
    }
}

/// What an exit status of the game means, when it tells.
fn status(code: i32) -> Option<&'static str> {
    Some(match code {
        3 => "No pudo leer los archivos del juego. Comprueba la carpeta.",
        5 => "La tarjeta gráfica dejó de responder.",
        7 => "Windows se quedó sin memoria. Cierra otros programas y deja el archivo de paginación en automático.",
        8 => "El procesador no tiene instrucciones que el juego necesita (AVX2).",
        9 => "El juego ya estaba abierto.",
        10 => "No pudo reservar la memoria que necesita. Suele pasar cuando otro programa la ocupa.",
        11 => "No encontró una tarjeta gráfica compatible. Reinicia Windows o actualiza el controlador.",
        _ => return None,
    })
}

/// The message after the game ended with an error: what it means or its last error lines.
pub fn game_error(code: i32, errors: &[String]) -> String {
    match status(code) {
        Some(s) => format!("{s}\n\nCódigo {}.", code_text(code)),
        None if errors.is_empty() => format!("Código {}. El registro no dice más.", code_text(code)),
        None => format!("Código {}. Últimos errores del registro:\n\n{}", code_text(code), errors.join("\n")),
    }
}

/// Why the shaders could not be prepared, and what can be done now.
pub fn failed(c: &Cause) -> String {
    let why = match c {
        Cause::Status(code) => status(*code).map_or_else(|| format!("El proceso se cerró con el código {}.", code_text(*code)), str::to_string),
        Cause::Stalled => "El proceso dejó de avanzar.".into(),
        Cause::Stuck => return "El proceso se ha quedado bloqueado en el controlador gráfico. Reinicia el PC antes de jugar.".into(),
        Cause::Compiler => "El compilador de shaders del controlador gráfico falla una y otra vez. Actualizar el controlador puede arreglarlo.".into(),
        Cause::DiskFull => "No queda espacio en la unidad de los shaders.".into(),
        Cause::Unwritable => "Windows no deja escribir en la carpeta de los shaders.".into(),
        Cause::Start(e) => format!("No se pudo abrir el programa del juego ({e})."),
        Cause::Record => "No se pudo guardar el resultado.".into(),
    };
    format!("{why}\n\nPuedes jugar así, pero el juego preparará cada shader la primera vez que lo necesite, con tirones.")
}
