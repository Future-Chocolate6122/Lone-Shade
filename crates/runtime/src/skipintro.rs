//! The opening movie skipped at the game's start (the PC setting Skip Intro, which also takes the
//! logos away: `hle::kernel::fs`'s title arguments). The title has no setting for it, but lets the
//! player hold Cross: held for them from the movie's start until the title screen's logo opens. In
//! 72 starts of the measured runs that press took the movie away within 1.6 s, and the title
//! screen, which wants a new press, stayed.

use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::time::{Duration, Instant};

const MOVIE: &str = "/movies/attract_movie.bk2";
const TITLE: &str = "/movies/logo_intro.bk2";

/// From the movie's opening to the press (the runs' earliest was 0.36 s), and the longest hold.
const AFTER: Duration = Duration::from_millis(400);
const HOLD: Duration = Duration::from_secs(3);
/// Each piece of the hold, given again before it ends so that it can be let go at once.
const PIECE: Duration = Duration::from_millis(250);
const AGAIN: Duration = Duration::from_millis(50);

const WAITING: u8 = 0;
const HOLDING: u8 = 1;
const DONE: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(WAITING);

/// The state after the title opened `path`; `on`: the setting. Only the start's movie: the title
/// plays it again when it is left alone, and then the player may want it.
fn next(state: u8, path: &str, on: bool) -> u8 {
    match state {
        WAITING if path.ends_with(MOVIE) => if on { HOLDING } else { DONE },
        WAITING | HOLDING if path.ends_with(TITLE) => DONE,
        s => s,
    }
}

/// A file the title opened (`hle::kernel::fs`).
pub fn note_open(path: &str) {
    let was = STATE.load(SeqCst);
    if was == DONE {
        return;
    }
    let on = path.ends_with(MOVIE) && crate::pcsettings::store::value("Setting_PC_SkipIntro") == Some(1);
    let now = next(was, path, on);
    if now == was || STATE.compare_exchange(was, now, SeqCst, SeqCst).is_err() || now != HOLDING {
        return;
    }
    if let Err(e) = crate::thread::spawn_host("skip-intro", 256 << 10, Box::new(hold)) {
        crate::warn!("skip intro: no thread to hold the button: {e}");
    }
}

fn hold() {
    std::thread::sleep(AFTER);
    let t0 = Instant::now();
    while STATE.load(SeqCst) == HOLDING && t0.elapsed() < HOLD {
        let _ = crate::input::press_quiet("cross", PIECE);
        std::thread::sleep(AGAIN);
    }
    let skipped = STATE.swap(DONE, SeqCst) == DONE;
    crate::info!("skip intro: the opening movie {} after Cross was held {:.1} s", if skipped { "ended" } else { "still played" }, t0.elapsed().as_secs_f64());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_starts_movie_is_skipped() {
        let (movie, title) = ("/app0/movies/attract_movie.bk2", "/app0/movies/logo_intro.bk2");
        assert_eq!(next(WAITING, "/app0/movies/ps_studios_logo.bk2", false), WAITING);
        assert_eq!(next(WAITING, movie, true), HOLDING);
        assert_eq!(next(HOLDING, "/app0/movies/_cmn/x.caws", false), HOLDING);
        assert_eq!(next(HOLDING, title, false), DONE);
        // Later, from the title screen left alone; and with the setting off.
        assert_eq!(next(DONE, movie, true), DONE);
        assert_eq!(next(WAITING, movie, false), DONE);
    }
}
