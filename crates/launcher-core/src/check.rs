//! The game's check of itself (`regaliant.exe --translation-fingerprint`): its version, the
//! graphics card and driver it uses, and the key its prepared shaders must carry (`prepare`).
//! The key depends on the settings the game starts with (Frame Generation), so it is asked again
//! when one of those changes.

use crate::sys;
use std::path::Path;
use std::time::{Duration, Instant};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

/// The game as its check reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub version: String,
    /// The card and driver the game itself uses (empty when it reported none).
    pub device: String,
    pub driver: String,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub game: Option<Game>,
    /// The prepared shaders' key, or why there is none.
    pub translation: Result<String, String>,
}

/// Runs the check and waits for it (a few seconds; on a slow PC's first one about a minute).
/// In the launcher's job: it ends with the launcher.
pub fn ask(exe: &Path, dir: &Path) -> Answer {
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--translation-fingerprint").current_dir(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    // (Waited for 165 s at most: a check whose driver call does not return ends itself after
    // 150 s, and is ended here otherwise.)
    let out = sys::spawn_in_job(&mut cmd, CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS).map_err(|e| e.to_string()).and_then(|mut child| {
        // (Its output read on a thread of its own and waited for at most 10 s after the exit: a
        // process the check left behind holding the pipe had kept the read, and so the answer
        // and everything waiting for it, for ever; the review of 2026-11-21 night.)
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        if let Some(mut so) = child.stdout.take() {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut out = String::new();
                let _ = so.read_to_string(&mut out);
                let _ = tx.send(out);
            });
        }
        let t = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Ok(s),
                Ok(None) if t.elapsed().as_secs() < 165 => std::thread::sleep(Duration::from_millis(50)),
                Ok(None) => {
                    let _ = child.kill();
                    break Err("no answer in 165 s".to_string());
                }
                Err(e) => break Err(e.to_string()),
            }
        }?;
        Ok((rx.recv_timeout(Duration::from_secs(10)).unwrap_or_default(), status.code()))
    });
    match out {
        Ok((text, code)) => read(&text, code),
        Err(e) => Answer { game: None, translation: Err(e) },
    }
}

/// The check's output: `version = `, `device = `, `driver = ` and `translation = ` lines.
fn read(text: &str, code: Option<i32>) -> Answer {
    let get = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(k).map(|v| v.trim().to_string())).filter(|v| !v.is_empty());
    let game = get("version = ").map(|version| Game { version, device: get("device = ").unwrap_or_default(), driver: get("driver = ").unwrap_or_default() });
    Answer { game, translation: get("translation = ").ok_or_else(|| format!("no answer (exit code {code:?})")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checks_lines_are_read() {
        let a = read("version = 0.4.0\r\ndevice = RTX\r\ndriver = 12\r\ntranslation = native-ab\r\n", Some(0));
        assert_eq!(a.game, Some(Game { version: "0.4.0".into(), device: "RTX".into(), driver: "12".into() }));
        assert_eq!(a.translation, Ok("native-ab".into()));
        // A card that could not be started: the version alone, and why there is no key.
        let a = read("version = 0.4.0\n", Some(11));
        assert_eq!(a.game.unwrap().device, "");
        assert_eq!(a.translation, Err("no answer (exit code Some(11))".into()));
    }
}
