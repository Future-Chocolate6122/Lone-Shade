//! The native renderer's shaders prepared ahead: their records in the shaders folder, what a
//! step's exit status means, and the preparation itself (`regaliant.exe --native-prepare`),
//! followed without a window (`Preparation`).

use crate::check::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};
use crate::sys;
use dsconfig::paths::read_kv;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// The exit status of a step its stop file ended (`prepplay::EXIT_STOPPED`).
pub const STOPPED: i32 = 12;
/// The native preparation's own (`libprep::STOPPED`).
const NATIVE_STOPPED: i32 = 4;
/// Another session holds the player's data folder (`main::EXIT_RUNNING`): the step did not run.
pub const GAME_RUNNING: i32 = 9;
/// A step ended itself for nothing having moved in it (`prepplay::EXIT_HUNG`).
pub const HUNG: i32 = 14;
/// The shaders folder's drive is full, or the folder refuses writes: the preparation ends there.
pub const DISK_FULL: i32 = 15;
pub const UNWRITABLE: i32 = 16;

/// A step's attempts when it fails for the PC's sake (`worth_retry`).
const MAX_ATTEMPTS: u8 = 3;
/// Attempts begun again for crashes that added a pipeline to the compiler-crash list (the game
/// makes no such pipeline again, so each crash is another pipeline).
const MAX_CRASH_RETRIES: u8 = 25;
/// A step whose progress has not changed for this long is ended.
const STALL_SECS: u64 = 15 * 60;
/// At this charge or under, on battery, nothing is prepared.
const BATTERY_LOW: u8 = 20;

/// Whether a step's exit status is worth one more try: the graphics device lost
/// (`main::EXIT_DEVICE_LOST`, 5), memory exhausted (`EXIT_MEMORY`, 7), hung (14) or a crash (a
/// status the game does not give itself). Not: played (0), stopped (12), could not go on (13: it
/// would stop there again), the drive full (15), the game files, the CPU, a start too early, no
/// graphics card (3, 8, 10, 11), the game's modules not loaded (`EXIT_START`, 0xD502).
pub fn worth_retry(code: i32) -> bool {
    !matches!(code, 0 | 3 | 8 | 9 | 10 | 11 | STOPPED | 13 | DISK_FULL | UNWRITABLE | 20 | 21 | 22 | 0xD502)
}

/// An exit status as the player is told it: small ones in decimal, Windows' exception codes in
/// hexadecimal (as the launcher shows a game's).
pub fn code_text(c: i32) -> String {
    if (0..=255).contains(&c) { c.to_string() } else { format!("{:#x}", c as u32) }
}

/// What a step's exit status means, in the player's words, with the status after it.
pub fn reason(code: i32) -> String {
    let what = match code {
        1 | 2 => "it ended with an error",
        3 => "the game's files could not be read",
        5 => "the graphics card stopped responding",
        7 => "Windows ran out of memory",
        8 => "this PC's processor lacks instructions the game needs",
        10 => "the game could not set itself up at its start, most often because another program holds memory it needs (Open logs shows why)",
        11 => "no graphics card the game can use was found",
        13 => "it could not go on",
        HUNG => "it stopped responding",
        DISK_FULL => "the drive is full",
        UNWRITABLE => "the shaders folder cannot be written to",
        0xD502 => "the game could not start",
        _ => "it crashed",
    };
    format!("{what} (status {})", code_text(code))
}

/// A record written whole or not at all: beside it first, flushed to the drive, then put in its
/// place (a power loss while it was written would leave an empty file, read as nothing prepared:
/// the whole preparation again).
pub fn write_record(p: &Path, text: &str) {
    use std::io::Write;
    let tmp = p.with_extension("txt.new");
    let whole = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    if whole.and_then(|_| std::fs::rename(&tmp, p)).is_err() {
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::write(p, text);
    }
}

/// Now as `YYYYMMDD-HHMMSS` (UTC).
pub fn utc_stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // Civil from days (Howard Hinnant).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, (rem / 60) % 60, rem % 60)
}

/// The launcher's own log (`<logs>\launcher.log`): the preparation's steps, their ends and the
/// launcher's decisions, for a player's report (the review of 2026-11-20: none was kept). Kept
/// under ~1 MB (the older half dropped). No folder names.
pub fn log(logs: &Path, line: &str) {
    use std::io::Write;
    let p = logs.join("launcher.log");
    let _ = std::fs::create_dir_all(logs);
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 1 << 20) {
        if let Ok(b) = std::fs::read(&p) {
            let _ = std::fs::write(&p, &b[b.len() / 2..]);
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {line}", utc_stamp());
    }
}

/// What prepared shaders hold for. An empty translation: the game's check gave none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub translation: String,
    pub device: String,
    pub driver: String,
}

/// Why the shaders are to be prepared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stale {
    Never,
    Card,
    Driver,
    /// The game translates them differently now: another version, or a setting they depend on.
    Updated,
}

/// The native renderer's prepared shaders (its `prepared.txt` in `dir`): the day they were
/// prepared when they hold for `now`, else why they do not.
pub fn state(dir: &Path, now: &Identity) -> Result<String, Stale> {
    let kv = read_kv(&dir.join("prepared.txt"));
    let get = |k: &str| kv.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str()).unwrap_or_default();
    if !get("translation").starts_with("native-") {
        return Err(Stale::Never);
    }
    if now.device != get("device") {
        return Err(Stale::Card);
    }
    if now.driver != get("driver") {
        return Err(Stale::Driver);
    }
    if !now.translation.is_empty() && now.translation != get("translation") {
        return Err(Stale::Updated);
    }
    let date = get("date");
    Ok(if date.len() >= 8 && date.is_ascii() { format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..8]) } else { date.to_string() })
}

fn outcome_file(dir: &Path) -> PathBuf {
    dir.join("prepare-outcome.txt")
}

/// Records a preparation that could not finish: Play starts the game and does not prepare again
/// until something changes (the card, driver or version) or the player asks for it (the review of
/// 2026-11-20: a step that failed restarted at every Play).
pub fn record_outcome(dir: &Path, now: &Identity, why: &str) {
    write_record(
        &outcome_file(dir),
        &format!(
            "# A shader preparation that could not finish on this card, driver and version; written by the launcher\noutcome = gave up\nwhy = {why}\ntranslation = {}\ndevice = {}\ndriver = {}\ndate = {}\n",
            now.translation,
            now.device,
            now.driver,
            utc_stamp()
        ),
    );
}

/// Why the preparation could not finish here, for `now` (None: no such record, or another's).
pub fn outcome(dir: &Path, now: &Identity) -> Option<String> {
    let kv = read_kv(&outcome_file(dir));
    let get = |k: &str| kv.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default();
    (!kv.is_empty() && get("translation") == now.translation && get("device") == now.device && get("driver") == now.driver).then(|| get("why"))
}

pub fn clear_outcome(dir: &Path) {
    let _ = std::fs::remove_file(outcome_file(dir));
}

/// The lines of a store's compiler-crash lists (`crashed.txt`, the pipelines whose compile crashed
/// this card's driver, and the suspects a session left, which the next one confirms).
pub fn crashed_lines(store: &Path) -> usize {
    ["crashed.txt", "crash-suspect.txt"].iter().map(|f| std::fs::read_to_string(store.join(f)).map_or(0, |t| t.lines().filter(|l| !l.trim().is_empty()).count())).sum()
}

/// Why a preparation could not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The step's exit status (`reason`).
    Status(i32),
    Stalled,
    /// Its process did not end when it was ended: the graphics driver holds it.
    Stuck,
    /// The driver's shader compiler kept crashing.
    Compiler,
    DiskFull,
    Unwritable,
    /// The game's program could not be started.
    Start(String),
    /// It ended well, but its record does not hold for this PC.
    Record,
}

impl std::fmt::Display for Cause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cause::Status(c) => write!(f, "{}", reason(*c)),
            Cause::Stalled => write!(f, "it made no progress for {} minutes", STALL_SECS / 60),
            Cause::Stuck => write!(f, "it is stuck in the graphics driver, so restart the PC before you play"),
            Cause::Compiler => write!(f, "the graphics driver's shader compiler kept crashing"),
            Cause::DiskFull => write!(f, "the drive of the shaders folder is full"),
            Cause::Unwritable => write!(f, "the shaders folder cannot be written to (a security program or the folder's permissions may block it)"),
            Cause::Start(e) => write!(f, "the game's program could not be started for it ({e})"),
            Cause::Record => write!(f, "its record could not be written"),
        }
    }
}

/// How a preparation ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// Stopped by the player, or for a game started meanwhile: the next one goes on from there.
    Stopped,
    BatteryLow,
    GameRunning,
    Failed(Cause),
}

/// The program a preparation runs and the folders it uses.
#[derive(Clone, Debug)]
pub struct Plan {
    pub exe: PathBuf,
    pub args: Vec<String>,
    pub dir: PathBuf,
    pub shaders: PathBuf,
    pub logs: PathBuf,
    /// What the shaders are prepared for (the game's check).
    pub identity: Identity,
}

impl Plan {
    /// The native renderer's preparation by the game `exe`.
    pub fn native(exe: &Path, shaders: &Path, logs: &Path, identity: Identity) -> Plan {
        let args = vec!["--native-prepare".into(), "--progress".into(), progress_file(shaders).display().to_string()];
        Plan { exe: exe.into(), args, dir: exe.parent().map(Path::to_path_buf).unwrap_or_default(), shaders: shaders.into(), logs: logs.into(), identity }
    }
}

fn progress_file(shaders: &Path) -> PathBuf {
    shaders.join("prepare-progress.txt")
}

/// The part done (0 to 1) of a progress file's text: `<done> <of>` twice, the second by weight.
fn part_of(text: &str) -> Option<f32> {
    let n: Vec<u64> = text.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    (n.len() >= 4 && n[3] > 0).then(|| (n[2] as f64 / n[3] as f64).clamp(0.0, 1.0) as f32)
}

/// A preparation under way: `tick` a few times a second until it gives its end.
pub struct Preparation {
    plan: Plan,
    child: Option<Child>,
    /// When the step's process is started again (the game's lock was still held).
    again_at: Option<Instant>,
    started: Instant,
    part: f32,
    /// The progress file's text and when it last changed.
    seen: (String, Instant),
    last_tick: Instant,
    stopping: Option<Instant>,
    battery_stop: bool,
    battery_low: u8,
    killed: Option<Instant>,
    stalled: bool,
    attempts: u8,
    crash_retries: u8,
    lock_retries: u8,
    crashed_before: usize,
}

impl Preparation {
    pub fn begin(plan: Plan) -> Result<Preparation, End> {
        let now = Instant::now();
        let mut p = Preparation {
            plan,
            child: None,
            again_at: None,
            started: now,
            part: 0.0,
            seen: (String::new(), now),
            last_tick: now,
            stopping: None,
            battery_stop: false,
            battery_low: 0,
            killed: None,
            stalled: false,
            attempts: 0,
            crash_retries: 0,
            lock_retries: 0,
            crashed_before: 0,
        };
        if sys::battery().is_some_and(|b| b <= BATTERY_LOW) {
            p.log("preparation not begun: the battery is low");
            return Err(End::BatteryLow);
        }
        let _ = std::fs::create_dir_all(&p.plan.shaders);
        clear_outcome(&p.plan.shaders);
        p.log(&format!("preparation begun; {} free on the shaders' drive; {}", sys::free_space(&p.plan.shaders).map_or("unknown".to_string(), sys::gb), sys::power_text()));
        match p.spawn() {
            Ok(()) => {
                sys::keep_awake(true);
                Ok(p)
            }
            Err(cause) => Err(p.fail(cause)),
        }
    }

    fn log(&self, line: &str) {
        log(&self.plan.logs, line);
    }

    fn store(&self) -> PathBuf {
        self.plan.shaders.join("native-store")
    }

    fn file(&self, ext: &str) -> PathBuf {
        progress_file(&self.plan.shaders).with_extension(ext)
    }

    fn spawn(&mut self) -> Result<(), Cause> {
        if sys::free_space(&self.plan.shaders).is_some_and(|f| f < 1 << 30) {
            return Err(Cause::DiskFull);
        }
        for ext in ["txt", "stop", "health"] {
            let _ = std::fs::remove_file(self.file(ext));
        }
        let mut cmd = Command::new(&self.plan.exe);
        cmd.args(&self.plan.args).current_dir(&self.plan.dir);
        self.crashed_before = crashed_lines(&self.store());
        let child = sys::spawn_in_job(&mut cmd, CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS).map_err(|e| Cause::Start(e.to_string()))?;
        self.child = Some(child);
        self.started = Instant::now();
        self.seen = (String::new(), Instant::now());
        self.part = 0.0;
        Ok(())
    }

    /// Starts the step again, or ends the preparation when it cannot.
    fn again(&mut self) -> Option<End> {
        self.spawn().err().map(|c| self.fail(c))
    }

    fn fail(&self, cause: Cause) -> End {
        self.log(&format!("preparation given up: {cause}"));
        record_outcome(&self.plan.shaders, &self.plan.identity, &cause.to_string());
        End::Failed(cause)
    }

    /// The part done, 0 to 1.
    pub fn part(&self) -> f32 {
        self.part
    }

    /// About how long is left, once the progress so far tells.
    pub fn left(&self) -> Option<Duration> {
        let el = self.started.elapsed().as_secs_f32();
        (self.part > 0.02 && el > 5.0).then(|| Duration::from_secs_f32(el * (1.0 - self.part) / self.part))
    }

    pub fn stopping(&self) -> bool {
        self.stopping.is_some()
    }

    /// Asks it to stop: the shaders being compiled have 10 s to end.
    pub fn stop(&mut self) {
        if self.stopping.is_none() {
            self.stopping = Some(Instant::now());
            let _ = std::fs::write(self.file("stop"), "stop\n");
        }
    }

    /// The launcher closes: its processes are ended now.
    pub fn end_for_close(&mut self) {
        self.stop();
        let pids = sys::end_job(5000);
        self.log(&format!("closing: the preparation's processes {pids:?} ended"));
        let _ = std::fs::remove_file(self.file("stop"));
    }

    /// Follows the step; its end once it has one.
    pub fn tick(&mut self) -> Option<End> {
        let end = self.follow();
        if let Some(e) = &end {
            sys::keep_awake(false);
            let _ = std::fs::remove_file(self.file("stop"));
            self.log(&format!("preparation ended: {e:?}"));
        }
        end
    }

    fn follow(&mut self) -> Option<End> {
        let Some(child) = self.child.as_mut() else {
            if self.stopping.is_some() {
                return Some(End::Stopped);
            }
            if self.again_at.is_some_and(|t| Instant::now() >= t) {
                self.again_at = None;
                return self.again();
            }
            return None;
        };
        let exited = match child.try_wait() {
            Ok(Some(s)) => Some(s.code().unwrap_or(-1)),
            Ok(None) => None,
            Err(_) => Some(-1),
        };
        // (The PC slept since the last tick: the time without progress counts anew.)
        let slept = self.last_tick.elapsed().as_secs() > 10;
        self.last_tick = Instant::now();
        let Some(code) = exited else {
            self.watch(slept);
            if self.killed.is_some_and(|t| t.elapsed().as_secs() > 30) {
                self.child = None;
                return Some(self.fail(Cause::Stuck));
            }
            return None;
        };
        self.child = None;
        self.ended(code)
    }

    /// The running step: its progress, the battery, and one that stands still or does not stop.
    fn watch(&mut self, slept: bool) {
        let text = std::fs::read_to_string(self.file("txt")).unwrap_or_default();
        if let Some(p) = part_of(&text) {
            self.part = p;
        }
        if text != self.seen.0 || slept {
            self.seen = (text, Instant::now());
        }
        // (Three low readings in a row: one that flickers, a dock renegotiating, ends nothing.)
        self.battery_low = if sys::battery().is_some_and(|b| b <= BATTERY_LOW) { self.battery_low.saturating_add(1) } else { 0 };
        if self.battery_low >= 3 && self.stopping.is_none() {
            self.battery_stop = true;
            self.stop();
        }
        self.stalled |= self.seen.1.elapsed().as_secs() > STALL_SECS;
        let overdue = self.stopping.is_some_and(|t| t.elapsed().as_secs() > 90);
        if (self.stalled || overdue) && self.killed.is_none() {
            self.log(if overdue { "the step did not stop in 90 s: ended" } else { "the step made no progress: ended" });
            if let Some(c) = self.child.as_mut() {
                let _ = c.kill();
            }
            self.killed = Some(Instant::now());
        }
    }

    /// The step's process ended with `code`: the preparation's end, or None when it runs again.
    fn ended(&mut self, code: i32) -> Option<End> {
        self.killed = None;
        let stalled = std::mem::take(&mut self.stalled);
        self.log(&format!("the step ended: status {} after {} s{}", code_text(code), self.started.elapsed().as_secs(), if stalled { " (ended: no progress)" } else { "" }));
        // (Its work done, and hung only in its teardown: its health line says so.)
        let health = std::fs::read_to_string(self.file("health")).unwrap_or_default();
        let code = if code != GAME_RUNNING && health.contains("; status=0;") { 0 } else { code };
        if code == 0 {
            return Some(if state(&self.plan.shaders, &self.plan.identity).is_ok() { End::Done } else { self.fail(Cause::Record) });
        }
        if self.stopping.is_some() || matches!(code, STOPPED | NATIVE_STOPPED) {
            return Some(if self.battery_stop { End::BatteryLow } else { End::Stopped });
        }
        match code {
            // (An earlier process of ours may still be letting go of the data folder.)
            GAME_RUNNING if self.lock_retries < 5 => {
                self.lock_retries += 1;
                self.again_at = Some(Instant::now() + Duration::from_secs(2));
                return None;
            }
            GAME_RUNNING => return Some(End::GameRunning),
            DISK_FULL => return Some(self.fail(Cause::DiskFull)),
            UNWRITABLE => return Some(self.fail(Cause::Unwritable)),
            _ => {}
        }
        if worth_retry(code) && crashed_lines(&self.store()) > self.crashed_before {
            if self.crash_retries >= MAX_CRASH_RETRIES {
                return Some(self.fail(Cause::Compiler));
            }
            self.crash_retries += 1;
            self.log(&format!("begun again without the shader the driver's compiler crashed on ({} of {MAX_CRASH_RETRIES})", self.crash_retries));
            return self.again();
        }
        if worth_retry(code) && self.attempts + 1 < MAX_ATTEMPTS {
            self.attempts += 1;
            self.log(&format!("begun again (attempt {} of {MAX_ATTEMPTS})", self.attempts + 1));
            return self.again();
        }
        Some(self.fail(if stalled { Cause::Stalled } else { Cause::Status(code) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("launcher-core-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn me() -> Identity {
        Identity { translation: "native-1".into(), device: "Card".into(), driver: "7".into() }
    }

    fn mark(dir: &Path, id: &Identity) {
        std::fs::write(dir.join("prepared.txt"), format!("# x\ndate = 20261220-101112\ndevice = {}\ndriver = {}\ntranslation = {}\n", id.device, id.driver, id.translation)).unwrap();
    }

    /// Runs `script` (a batch file's lines) in the preparation's place until it ends; stopped
    /// after half a second with `stop`.
    fn run(dir: &Path, script: &str, stop: bool) -> End {
        std::fs::write(dir.join("step.cmd"), format!("@echo off\r\n{}\r\n", script.replace('\n', "\r\n"))).unwrap();
        let plan = Plan { exe: "cmd.exe".into(), args: vec!["/d".into(), "/c".into(), ".\\step.cmd".into()], dir: dir.into(), shaders: dir.into(), logs: dir.into(), identity: me() };
        let mut p = match Preparation::begin(plan) {
            Ok(p) => p,
            Err(e) => return e,
        };
        let t = Instant::now();
        loop {
            if let Some(e) = p.tick() {
                return e;
            }
            if stop && t.elapsed().as_millis() > 500 {
                p.stop();
            }
            assert!(t.elapsed().as_secs() < 60, "the preparation does not end");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn prepared_shaders_hold_for_one_card_driver_and_translation() {
        let d = folder("state");
        assert_eq!(state(&d, &me()), Err(Stale::Never));
        mark(&d, &me());
        assert_eq!(state(&d, &me()), Ok("2026-12-20".into()));
        assert_eq!(state(&d, &Identity { device: "Other".into(), ..me() }), Err(Stale::Card));
        assert_eq!(state(&d, &Identity { driver: "8".into(), ..me() }), Err(Stale::Driver));
        assert_eq!(state(&d, &Identity { translation: "native-2".into(), ..me() }), Err(Stale::Updated));
        // The game's check gave no key: the record is taken at its word.
        assert!(state(&d, &Identity { translation: String::new(), ..me() }).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_record_given_up_holds_until_something_changes() {
        let d = folder("outcome");
        record_outcome(&d, &me(), "it crashed");
        assert_eq!(outcome(&d, &me()), Some("it crashed".into()));
        assert_eq!(outcome(&d, &Identity { driver: "8".into(), ..me() }), None);
        clear_outcome(&d);
        assert_eq!(outcome(&d, &me()), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn progress_is_the_second_pair() {
        assert_eq!(part_of("3 10 250 1000"), Some(0.25));
        assert_eq!(part_of("3 10"), None);
        assert_eq!(part_of("0 0 0 0"), None);
        assert_eq!(part_of(""), None);
    }

    #[test]
    fn a_preparation_ends_done_only_with_its_record() {
        let d = folder("done");
        assert_eq!(run(&d, "exit 0", false), End::Failed(Cause::Record));
        assert!(outcome(&d, &me()).is_some());
        mark(&d, &me());
        assert_eq!(run(&d, "exit 0", false), End::Done);
        assert_eq!(outcome(&d, &me()), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_crash_is_tried_again_and_a_lasting_fault_is_not() {
        let d = folder("retry");
        let runs = || std::fs::read_to_string(d.join("runs.txt")).unwrap().lines().count();
        assert_eq!(run(&d, "echo x>>runs.txt\nexit 5", false), End::Failed(Cause::Status(5)));
        assert_eq!(runs(), MAX_ATTEMPTS as usize);
        let _ = std::fs::remove_file(d.join("runs.txt"));
        assert_eq!(run(&d, "echo x>>runs.txt\nexit 11", false), End::Failed(Cause::Status(11)));
        assert_eq!(runs(), 1);
        assert_eq!(run(&d, "exit 15", false), End::Failed(Cause::DiskFull));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_crash_of_the_drivers_compiler_goes_on_without_that_shader() {
        let d = folder("compiler");
        std::fs::create_dir_all(d.join("native-store")).unwrap();
        mark(&d, &me());
        // Five crashes, each on another shader: more than the plain attempts.
        let s = "if exist e5 exit 0\necho x>>native-store\\crashed.txt\nif exist e4 echo.>e5\nif exist e3 echo.>e4\nif exist e2 echo.>e3\nif exist e1 echo.>e2\necho.>e1\nexit -1073741819";
        assert_eq!(run(&d, s, false), End::Done);
        assert_eq!(crashed_lines(&d.join("native-store")), 5);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_stop_asked_for_is_no_failure() {
        let d = folder("stop");
        assert_eq!(run(&d, ":wait\nif exist prepare-progress.stop exit 4\nping -n 2 127.0.0.1 >nul\ngoto wait", true), End::Stopped);
        assert_eq!(outcome(&d, &me()), None);
        assert!(!d.join("prepare-progress.stop").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
