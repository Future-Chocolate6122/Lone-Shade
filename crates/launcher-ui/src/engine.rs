//! The launcher behind its window: the game folder, the settings, the shaders prepared ahead and
//! the game itself. What takes time runs on threads of its own; `tick` takes their answers.

use crate::options;
use crate::texts;
use crate::view::{self, Action, Dialog, Game, Gpu, List, Shaders, View};
use dsconfig::paths::{CACHE_ENV, Launch, Layout, Paths, game_exe_in};
use launcher_core::prepare::{Cause, End, Identity, Plan, Preparation, log, outcome, state};
use launcher_core::nvidia::Want;
use launcher_core::settings::{AntiAliasing, FrameGeneration};
use launcher_core::devices::{self, Devices, Screen};
use launcher_core::programs::{self, Choice};
use launcher_core::{check, net, nvidia, settings, shell, sys};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Wakes the window so that it takes an answer.
type Wake = Arc<dyn Fn() + Send + Sync>;

/// A thread's answer to come.
struct Task<T>(Receiver<T>);

impl<T: Send + 'static> Task<T> {
    fn start(wake: &Wake, f: impl FnOnce() -> T + Send + 'static) -> Task<T> {
        let (tx, rx) = channel();
        let wake = wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            wake();
        });
        Task(rx)
    }
}

/// The answer of the task in `slot`, once it has come; the slot is empty then.
fn take<T>(slot: &mut Option<Task<T>>) -> Option<T> {
    match slot.as_ref()?.0.try_recv() {
        Ok(v) => {
            *slot = None;
            Some(v)
        }
        Err(TryRecvError::Empty) => None,
        // (The thread ended without an answer: nothing more to wait for.)
        Err(TryRecvError::Disconnected) => {
            *slot = None;
            None
        }
    }
}

/// A checked folder: the game's version and whether its executable is the tested one, or what it
/// lacks.
struct Checked {
    path: PathBuf,
    result: Result<(PathBuf, String, bool), String>,
    /// Chosen by the player just now (else the one kept from before).
    chosen: bool,
}

fn check_folder(path: PathBuf, chosen: bool) -> Checked {
    let result = dsconfig::game::check(&path).map(|g| {
        let tested = dsconfig::game::tested_executable(&g).unwrap_or(false);
        (g.app, g.version, tested)
    });
    Checked { path, result: result.map_err(|p| texts::problem(&p)), chosen }
}

/// What the preparation's thread shares with the window.
#[derive(Default)]
struct Progress {
    part: f32,
    minutes: Option<u64>,
    stopping: bool,
}

struct Preparing {
    shared: Arc<Mutex<Progress>>,
    stop: Arc<AtomicBool>,
    close: Arc<AtomicBool>,
    end: Option<Task<End>>,
}

/// Runs a preparation on a thread of its own (the window may sleep or be minimized meanwhile).
fn prepare(wake: &Wake, plan: Plan) -> Preparing {
    let shared = Arc::new(Mutex::new(Progress::default()));
    let (stop, close) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (sh, st, cl, wk) = (shared.clone(), stop.clone(), close.clone(), wake.clone());
    let end = Task::start(wake, move || {
        let mut p = match Preparation::begin(plan) {
            Ok(p) => p,
            Err(end) => return end,
        };
        loop {
            if let Some(end) = p.tick() {
                return end;
            }
            if cl.load(Relaxed) {
                p.end_for_close();
                return End::Stopped;
            }
            if st.load(Relaxed) {
                p.stop();
            }
            *sh.lock().unwrap_or_else(|e| e.into_inner()) = Progress { part: p.part(), minutes: p.left().map(|d| d.as_secs().div_ceil(60)), stopping: p.stopping() };
            wk();
            std::thread::sleep(Duration::from_millis(300));
        }
    });
    Preparing { shared, stop, close, end: Some(end) }
}

/// What NVIDIA's files are fetched for.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    /// NVIDIA's Frame Generation chosen.
    FrameGeneration,
    /// DLSS chosen.
    Dlss,
    /// What is chosen needs them: offered as the launcher opens.
    Open,
    /// The same, and Play was pressed.
    Play,
}

struct Download {
    done: Arc<AtomicU64>,
    total: u64,
    then: Then,
    end: Option<Task<Result<(), String>>>,
}

/// The running game: one this launcher started answers with its exit status; one found running
/// at the start is looked at now and then.
enum Running {
    Ours(Option<Task<i32>>),
    Found { pid: u32, looked: Instant },
}

/// What the open dialog's answer decides.
enum Asked {
    Nothing,
    FrameGeneration(FrameGeneration),
    /// NVIDIA's files, then what they are for.
    Download(Then, Want),
    LowDisk,
    /// Play without the shaders prepared.
    PlayAnyway,
    OpenLogs,
    Close,
}

pub struct Engine {
    paths: Paths,
    launch: Launch,
    wake: Wake,
    window: usize,
    folder: Option<PathBuf>,
    game: Game,
    gpu: Option<Result<sys::Gpu, String>>,
    answer: Option<check::Answer>,
    anti_aliasing: AntiAliasing,
    frame_generation: FrameGeneration,
    full_textures: bool,
    skip_intro: bool,
    /// The settings of `options::SETTINGS`, in its order.
    settings: Vec<u32>,
    display: settings::Display,
    sound: String,
    /// This PC's screens and sound outputs, once read.
    devices: Devices,
    reading_devices: Option<Task<Devices>>,
    picking: Option<Task<Option<PathBuf>>>,
    checking_folder: Option<Task<Checked>>,
    reading_gpu: Option<Task<Result<sys::Gpu, String>>>,
    checking_game: Option<Task<check::Answer>>,
    preparing: Option<Preparing>,
    downloading: Option<Download>,
    /// NVIDIA's files an earlier version's folder had, being copied into this one's.
    sharing: Option<Task<usize>>,
    /// The files still missing were offered as the launcher opened.
    offered: bool,
    running: Option<Running>,
    /// The programs to close while the game runs, those that hold video memory now, and when
    /// they were read.
    close_programs: Choice,
    programs: Option<Vec<programs::Program>>,
    reading_programs: Option<Task<Vec<programs::Program>>>,
    programs_read: Option<Instant>,
    /// The chosen ones closing before the game starts: the names of those that stayed open, and
    /// the memory the others held.
    closing_programs: Option<Task<(Vec<String>, u64)>>,
    /// Play pressed while the game's check had not answered: it goes on then.
    play_wanted: bool,
    /// The player agreed to prepare with little space left.
    low_disk_ok: bool,
    note: Option<String>,
    dialog: Option<(Dialog, Asked)>,
    /// Set once the player agreed to close during a preparation.
    pub closing: bool,
}

impl Engine {
    /// `window`: the window's handle, for the folder picker and to come back after the game.
    pub fn new(wake: Wake, window: usize) -> Engine {
        let paths = Paths::current();
        let launch = Launch::load(&paths);
        let mut e = Engine {
            launch,
            folder: None,
            game: Game::None,
            gpu: None,
            answer: None,
            anti_aliasing: AntiAliasing::Taa,
            frame_generation: FrameGeneration::Off,
            full_textures: false,
            skip_intro: false,
            settings: Vec::new(),
            display: settings::Display::default(),
            sound: String::new(),
            devices: Devices::default(),
            reading_devices: Some(Task::start(&wake, devices::read)),
            picking: None,
            checking_folder: None,
            reading_gpu: Some(Task::start(&wake, sys::gpu)),
            checking_game: None,
            preparing: None,
            downloading: None,
            sharing: None,
            offered: false,
            running: None,
            close_programs: Choice::default(),
            programs: None,
            reading_programs: None,
            programs_read: None,
            closing_programs: None,
            play_wanted: false,
            low_disk_ok: false,
            note: None,
            dialog: None,
            closing: false,
            paths,
            wake,
            window,
        };
        if let Some(shared) = e.shared_files() {
            let dir = e.paths.upscalers();
            e.sharing = Some(Task::start(&e.wake, move || nvidia::share(&dir, &shared)));
        }
        if e.paths.cache_problem().is_some() {
            e.say(texts::CACHE_TITLE, texts::CACHE_TEXT);
        } else if e.paths.layout == Layout::Installed {
            // (One folder for every process this launcher starts: `CACHE_ENV`.)
            // SAFETY: Windows guards the environment block with its own lock, and nothing here
            // reads the environment through the C runtime.
            unsafe { std::env::set_var(CACHE_ENV, &e.paths.cache) };
        }
        e.find_running();
        // (A launcher closed during the game left them closed.)
        if e.running.is_none() {
            e.open_programs();
        }
        e.default_frame_generation();
        e.read_settings();
        if let Some(dir) = e.paths.chosen_game().filter(|d| d.exists()) {
            e.check_folder(dir, false);
        }
        e
    }

    fn log(&self, line: &str) {
        log(&self.paths.logs(), line);
    }

    fn exe(&self) -> PathBuf {
        game_exe_in(&self.paths.exe_dir)
    }

    fn read_settings(&mut self) {
        let f = self.paths.settings_file();
        // (One this PC does not have, such as DLSS after a change of card: the game uses its TAA.)
        self.anti_aliasing = settings::anti_aliasing(&f).filter(|a| self.anti_aliasing_offered().contains(a)).unwrap_or(AntiAliasing::Taa);
        self.frame_generation = settings::frame_generation(&f, self.dlss_g_card()).unwrap_or(FrameGeneration::Off);
        self.full_textures = settings::full_textures(&f, self.vram());
        self.skip_intro = settings::skip_intro(&f);
        self.close_programs = programs::choice(&f);
        // (A value the launcher does not know, or Frame Generation off: the default's row.)
        let known = |s: &options::Setting| settings::get(&f, s.id).filter(|v| (s.first..s.first + s.values.len() as u32).contains(v)).unwrap_or(s.default);
        self.settings = options::SETTINGS.iter().map(known).collect();
        self.display = settings::display(&f);
        self.sound = settings::sound_device(&f);
    }

    fn card(&self) -> Option<&sys::Gpu> {
        self.gpu.as_ref()?.as_ref().ok()
    }

    fn anti_aliasing_offered(&self) -> Vec<AntiAliasing> {
        settings::anti_aliasing_offered(&self.paths.upscalers(), self.card().is_some_and(dlss_card))
    }

    /// DLSS is chosen where the player never chose, on a card that has it.
    fn default_anti_aliasing(&mut self) {
        let f = self.paths.settings_file();
        if self.running.is_none() && settings::anti_aliasing(&f).is_none() && self.anti_aliasing_offered().contains(&AntiAliasing::Dlss) {
            let r = settings::set_anti_aliasing(&f, AntiAliasing::Dlss);
            self.log(&format!("DLSS chosen by default: {r:?}"));
        }
    }

    /// Where NVIDIA's files are kept for every version's folder: beside the settings. (A portable
    /// or development folder has its own.)
    fn shared_files(&self) -> Option<PathBuf> {
        (self.paths.layout == Layout::Installed).then(|| self.paths.user.join("nvidia"))
    }

    fn dlss_g_card(&self) -> bool {
        self.card().is_some_and(|g| g.vendor == sys::VENDOR_NVIDIA && dlss_g_card(&g.name))
    }

    fn frame_generation_offered(&self) -> Vec<FrameGeneration> {
        settings::frame_generation_offered(&self.paths.upscalers(), self.dlss_g_card())
    }

    /// Frame Generation is on where the player never chose (the user's choice, 2026-12-23): DLSS's
    /// on the cards that have it, FSR's on the others (`settings::frame_generation`).
    fn default_frame_generation(&mut self) {
        let f = self.paths.settings_file();
        if self.running.is_none() && settings::frame_generation(&f, false).is_none() && self.frame_generation_offered().contains(&FrameGeneration::Amd) {
            let r = settings::set_frame_generation(&f, false, FrameGeneration::Amd);
            self.log(&format!("Frame Generation on by default: {r:?}"));
        }
    }

    fn missing(&self, want: Want) -> bool {
        !nvidia::missing(&self.paths.upscalers(), want).is_empty()
    }

    fn dlss_missing(&self) -> bool {
        self.anti_aliasing == AntiAliasing::Dlss && self.missing(Want::Dlss)
    }

    fn frame_generation_missing(&self) -> bool {
        self.frame_generation == FrameGeneration::Nvidia && self.missing(Want::FrameGeneration)
    }

    /// NVIDIA's files the settings ask for and this folder lacks.
    fn wanted(&self) -> Option<Want> {
        if self.frame_generation_missing() {
            Some(Want::FrameGeneration)
        } else {
            self.dlss_missing().then_some(Want::Dlss)
        }
    }

    /// NVIDIA's files declined: what does without them in their place, and a note of it.
    fn without_nvidia(&mut self) {
        let (dlss, fg) = (self.dlss_missing(), self.frame_generation_missing());
        if dlss {
            self.set_anti_aliasing(AntiAliasing::Taa);
        }
        if fg {
            self.set_frame_generation(FrameGeneration::Amd);
        }
        self.note = Some(texts::without_nvidia(dlss, fg).into());
    }

    fn vram(&self) -> u64 {
        self.card().map_or(0, |g| g.vram)
    }

    fn say(&mut self, title: &str, text: &str) {
        self.dialog = Some((Dialog { title: title.into(), text: text.into(), links: Vec::new(), accept: texts::ACCEPT, cancel: None }, Asked::Nothing));
    }

    fn ask(&mut self, asked: Asked, title: &str, text: String, accept: &'static str) {
        self.dialog = Some((Dialog { title: title.into(), text, links: Vec::new(), accept, cancel: Some(texts::CANCEL) }, asked));
    }

    /// A game left running by an earlier launcher, or a session that did not end well.
    fn find_running(&mut self) {
        let marker = self.paths.running_marker();
        let Ok(t) = std::fs::read_to_string(&marker) else { return };
        let pid = t.lines().find_map(|l| l.strip_prefix("pid ")).and_then(|p| p.trim().parse::<u32>().ok());
        match pid.filter(|&p| sys::process_alive(p)) {
            Some(pid) => self.running = Some(Running::Found { pid, looked: Instant::now() }),
            None => {
                let _ = std::fs::remove_file(&marker);
                self.note = Some(texts::NOTE_LAST_CRASHED.into());
            }
        }
    }

    fn check_folder(&mut self, path: PathBuf, chosen: bool) {
        if !chosen {
            self.folder = Some(path.clone());
            self.game = Game::Checking;
        }
        self.checking_folder = Some(Task::start(&self.wake, move || check_folder(path, chosen)));
    }

    /// Asks the game for its card, driver and the shaders' key, again after a setting they
    /// depend on changed (an earlier check's answer is dropped).
    fn check_game(&mut self) {
        self.answer = None;
        self.checking_game = None;
        if !matches!(self.game, Game::Ready { .. }) || self.paths.cache_problem().is_some() {
            return;
        }
        let (exe, dir) = (self.exe(), self.paths.exe_dir.clone());
        self.checking_game = Some(Task::start(&self.wake, move || check::ask(&exe, &dir)));
    }

    /// What prepared shaders must hold for: as the game's check says, else this PC's card.
    fn identity(&self) -> Identity {
        let translation = self.answer.as_ref().and_then(|a| a.translation.clone().ok()).unwrap_or_default();
        if let Some(g) = self.answer.as_ref().and_then(|a| a.game.as_ref()).filter(|g| !g.device.is_empty() && !g.driver.is_empty()) {
            return Identity { translation, device: g.device.clone(), driver: g.driver.clone() };
        }
        match &self.gpu {
            Some(Ok(g)) => Identity { translation, device: g.name.clone(), driver: g.driver.to_string() },
            _ => Identity { translation, ..Default::default() },
        }
    }

    fn shaders(&self) -> Shaders {
        if let Some(p) = &self.preparing {
            let s = p.shared.lock().unwrap_or_else(|e| e.into_inner());
            return Shaders::Preparing { part: s.part, minutes: s.minutes, stopping: s.stopping || p.stop.load(Relaxed) };
        }
        if self.checking_game.is_some() || self.checking_folder.is_some() && self.answer.is_none() {
            return Shaders::Checking;
        }
        if self.answer.is_none() {
            return Shaders::Unknown;
        }
        let (dir, id) = (self.paths.shaders(), self.identity());
        match state(&dir, &id) {
            Ok(_) => Shaders::Ready,
            Err(_) if outcome(&dir, &id).is_some() => Shaders::GivenUp,
            Err(s) => Shaders::Pending(texts::stale(s)),
        }
    }

    pub fn view(&self) -> View {
        View {
            folder: self.folder.as_ref().map(|p| p.display().to_string()),
            game: self.game.clone(),
            gpu: match &self.gpu {
                None => Gpu::Reading,
                Some(Ok(g)) => Gpu::Ready(format!("{}, {} GB", g.name, (g.vram as f64 / (1u64 << 30) as f64).round())),
                Some(Err(_)) => Gpu::Bad,
            },
            shaders: self.shaders(),
            anti_aliasing: self.anti_aliasing,
            anti_aliasing_offered: self.anti_aliasing_offered(),
            dlss_missing: self.dlss_missing(),
            frame_generation: self.frame_generation,
            frame_generation_offered: self.frame_generation_offered(),
            frame_generation_missing: self.frame_generation_missing(),
            full_textures: self.full_textures,
            skip_intro: self.skip_intro,
            settings: self.settings.clone(),
            monitor: self.monitors(),
            resolution: self.resolutions(),
            refresh: self.rates(),
            sound: self.sounds(),
            more_frames: self.card().is_some_and(|g| g.name.contains("RTX 50")),
            full_recommended: settings::full_textures_recommended(self.vram()),
            close_programs: self.close_programs.on,
            programs: self.programs.as_ref().map(|_| self.shown_programs().into_iter().map(|(_, p)| p).collect()),
            closing_programs: self.closing_programs.is_some(),
            running: self.running.is_some(),
            download: self.downloading.as_ref().map(|d| d.done.load(Relaxed) as f32 / d.total.max(1) as f32),
            note: if self.closing_programs.is_some() {
                Some(texts::CLOSING_PROGRAMS.into())
            } else if self.play_wanted { Some(texts::STATUS_WAIT_CHECK.into()) } else { self.note.clone() },
            dialog: self.dialog.as_ref().map(|(d, _)| d.clone()),
        }
    }

    /// Takes the threads' answers. How soon it must be called again when none comes.
    pub fn tick(&mut self) -> Option<Duration> {
        if let Some(g) = take(&mut self.reading_gpu) {
            self.gpu = Some(g);
            self.default_anti_aliasing();
            self.read_settings();
        }
        if let Some(d) = take(&mut self.reading_devices) {
            self.devices = d;
        }
        if let Some(n) = take(&mut self.sharing).filter(|&n| n > 0) {
            self.log(&format!("NVIDIA's files: {n} taken from an earlier version's"));
        }
        // (Once what this PC has is known, and nothing else asks or runs.)
        if !self.offered && self.gpu.is_some() && self.sharing.is_none() && self.dialog.is_none() && self.running.is_none() {
            self.offered = true;
            if let Some(want) = self.wanted() {
                self.ask_download(Then::Open, want);
            }
        }
        if let Some(picked) = take(&mut self.picking).flatten() {
            self.check_folder(picked, true);
        }
        if let Some(c) = take(&mut self.checking_folder) {
            self.folder_checked(c);
        }
        if let Some(a) = take(&mut self.checking_game) {
            self.game_checked(a);
        }
        if let Some(end) = self.preparing.as_mut().and_then(|p| take(&mut p.end)) {
            self.preparing = None;
            self.prepared(end);
        }
        if let Some((then, r)) = self.downloading.as_mut().and_then(|d| Some((d.then, take(&mut d.end)?))) {
            self.downloading = None;
            self.downloaded(then, r);
        }
        if let Some((stayed, bytes)) = take(&mut self.closing_programs) {
            self.log(&format!("programs closed for the game: {} MiB, stayed open {stayed:?}", bytes >> 20));
            if !stayed.is_empty() {
                self.note = Some(texts::stayed_open(&stayed));
            }
            self.open_game();
        }
        if let Some(p) = take(&mut self.reading_programs) {
            self.programs = Some(p);
            self.programs_read = Some(Instant::now());
        }
        let programs = self.close_programs.on && self.running.is_none() && self.closing_programs.is_none();
        if programs && self.reading_programs.is_none() && self.programs_read.is_none_or(|t| t.elapsed().as_secs() >= 3) {
            self.reading_programs = Some(Task::start(&self.wake, programs::list));
        }
        match &mut self.running {
            Some(Running::Ours(task)) => {
                if let Some(code) = take(task) {
                    self.ended(Some(code));
                }
            }
            Some(Running::Found { pid, looked }) if looked.elapsed().as_secs() >= 1 => {
                *looked = Instant::now();
                if !sys::process_alive(*pid) {
                    self.ended(None);
                }
            }
            _ => {}
        }
        let soon = self.downloading.is_some() || matches!(self.running, Some(Running::Found { .. }));
        if soon { Some(Duration::from_millis(500)) } else { programs.then(|| Duration::from_secs(3)) }
    }

    fn folder_checked(&mut self, c: Checked) {
        match c.result {
            Ok((app, version, tested)) => {
                if c.chosen {
                    if let Err(e) = self.paths.set_game(&app) {
                        self.say(texts::NOT_SAVED, &e.to_string());
                        return;
                    }
                }
                self.folder = Some(app);
                self.game = Game::Ready { version, tested };
                self.note = self.note.take().filter(|_| !c.chosen);
                self.check_game();
            }
            // (A folder that does not serve leaves the one before in its place.)
            Err(why) if c.chosen => self.say(texts::FOLDER_REFUSED, &why),
            Err(why) => {
                self.folder = Some(c.path);
                self.game = Game::Bad(why);
            }
        }
    }

    fn game_checked(&mut self, a: check::Answer) {
        self.log(&format!("Lone Shade {}; the game's check: {:?}", env!("CARGO_PKG_VERSION"), a));
        self.answer = Some(a);
        if std::mem::take(&mut self.play_wanted) {
            self.play();
        }
    }

    pub fn act(&mut self, a: Action) {
        match a {
            Action::ChooseFolder if self.picking.is_none() && self.checking_folder.is_none() => {
                let window = self.window;
                self.picking = Some(Task::start(&self.wake, move || shell::pick_folder_apart(window as _, texts::PICK_FOLDER)));
            }
            Action::ChooseFolder => {}
            Action::Play => self.play(),
            Action::PrepareAgain => {
                launcher_core::prepare::clear_outcome(&self.paths.shaders());
                self.play();
            }
            Action::StopPreparing => {
                if let Some(p) = &self.preparing {
                    p.stop.store(true, Relaxed);
                }
            }
            Action::AntiAliasing(AntiAliasing::Dlss) if self.missing(Want::Dlss) => self.ask_download(Then::Dlss, Want::Dlss),
            Action::AntiAliasing(a) => self.set_anti_aliasing(a),
            Action::FrameGeneration(to) => self.ask_frame_generation(to),
            Action::FullTextures(full) => {
                let r = settings::set_full_textures(&self.paths.settings_file(), self.vram(), full);
                self.saved(r);
            }
            Action::SkipIntro(on) => {
                let r = settings::set_skip_intro(&self.paths.settings_file(), on);
                self.saved(r);
            }
            Action::ClosePrograms(on) => {
                self.programs_read = None;
                self.choose_programs(Choice { on, ..self.close_programs.clone() });
            }
            Action::CloseProgram(i) => {
                let Some((key, p)) = self.shown_programs().into_iter().nth(i) else { return };
                let mut c = self.close_programs.clone();
                c.keys.retain(|k| *k != key);
                if !p.chosen {
                    c.keys.push(key);
                }
                self.choose_programs(c);
            }
            Action::Set(i, value) => self.set(&[(options::SETTINGS[i].id, value)]),
            Action::Preset(i) => self.set(&options::PRESETS[i].1),
            Action::Monitor(i) => {
                let screen = i.checked_sub(1).and_then(|i| self.devices.screens.get(i)).map(|s| s.device.clone()).unwrap_or_default();
                // (Its own resolutions and rates: the desktop's until chosen.)
                self.set_display(settings::Display { screen, ..Default::default() });
            }
            Action::Resolution(i) => {
                let resolution = i.checked_sub(1).and_then(|i| self.sizes().get(i).copied());
                self.set_display(settings::Display { resolution, hz: 0, ..self.display.clone() });
            }
            Action::Refresh(i) => {
                let hz = i.checked_sub(1).and_then(|i| self.hertz().get(i).copied()).unwrap_or(0);
                self.set_display(settings::Display { hz, ..self.display.clone() });
            }
            Action::Sound(i) => {
                let id = i.checked_sub(1).and_then(|i| self.devices.sound.get(i)).map(|d| d.0.clone()).unwrap_or_default();
                let r = settings::set_sound_device(&self.paths.settings_file(), &id);
                self.saved(r);
            }
            Action::OpenLogs => self.open_logs(),
            Action::OpenLink(url) => shell::open_url(url),
            Action::Dismiss => self.dialog = None,
            Action::Answer(yes) => {
                if let Some((_, asked)) = self.dialog.take() {
                    self.answered(asked, yes);
                }
            }
        }
    }

    /// The programs that hold video memory now, then the chosen ones that are not open, with
    /// their keys.
    fn shown_programs(&self) -> Vec<(String, view::Program)> {
        let open = self.programs.as_deref().unwrap_or_default();
        shown_programs(open.iter().map(|p| (p.key.as_str(), p.bytes)), &self.close_programs.keys)
    }

    fn choose_programs(&mut self, c: Choice) {
        let r = programs::set_choice(&self.paths.settings_file(), &c);
        self.saved(r);
    }

    /// Opens again what was closed for the game, on a thread of its own.
    fn open_programs(&self) {
        let f = self.paths.settings_file();
        if programs::waiting(&f) {
            let logs = self.paths.logs();
            std::thread::spawn(move || log(&logs, &format!("programs opened again: {}", programs::open_again(&f))));
        }
    }

    fn set(&mut self, values: &[(&str, u32)]) {
        let r = settings::set(&self.paths.settings_file(), values);
        self.saved(r);
    }

    fn set_display(&mut self, d: settings::Display) {
        let r = settings::set_display(&self.paths.settings_file(), &d);
        self.saved(r);
    }

    /// The screen chosen, else the primary one.
    fn screen(&self) -> Option<&Screen> {
        let all = &self.devices.screens;
        all.iter().find(|s| s.device.eq_ignore_ascii_case(&self.display.screen)).or_else(|| all.iter().find(|s| s.primary)).or(all.first())
    }

    /// The chosen screen's resolutions, the largest first.
    fn sizes(&self) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = self.screen().map(|s| s.modes.iter().map(|m| (m.0, m.1)).collect()).unwrap_or_default();
        v.sort_unstable_by_key(|&(w, h)| std::cmp::Reverse((w * h, w)));
        v.dedup();
        v
    }

    /// Its rates at the resolution chosen (all of them at the desktop's), the highest first.
    fn hertz(&self) -> Vec<u32> {
        let size = self.display.resolution;
        let mut v: Vec<u32> = self.screen().map(|s| s.modes.iter().filter(|m| size.is_none_or(|r| r == (m.0, m.1))).map(|m| m.2).collect()).unwrap_or_default();
        v.sort_unstable_by_key(|&hz| std::cmp::Reverse(hz));
        v.dedup();
        v
    }

    fn monitors(&self) -> List {
        let all = &self.devices.screens;
        let chosen = all.iter().position(|s| s.device.eq_ignore_ascii_case(&self.display.screen)).map_or(0, |i| i + 1);
        list(texts::PRIMARY, all.iter().map(|s| s.name.clone()), chosen)
    }

    fn resolutions(&self) -> List {
        let all = self.sizes();
        let chosen = self.display.resolution.and_then(|r| all.iter().position(|&s| s == r)).map_or(0, |i| i + 1);
        list(texts::DESKTOP, all.iter().map(|(w, h)| format!("{w} x {h}")), chosen)
    }

    fn rates(&self) -> List {
        let all = self.hertz();
        let chosen = all.iter().position(|&hz| hz == self.display.hz).map_or(0, |i| i + 1);
        list(texts::AUTOMATIC, all.iter().map(|hz| format!("{hz} Hz")), chosen)
    }

    fn sounds(&self) -> List {
        let all = &self.devices.sound;
        let chosen = all.iter().position(|d| d.0 == self.sound).map_or(0, |i| i + 1);
        list(texts::SYSTEM_DEFAULT, all.iter().map(|d| d.1.clone()), chosen)
    }

    fn saved(&mut self, r: std::io::Result<()>) {
        if let Err(e) = r {
            self.say(texts::NOT_SAVED, &e.to_string());
        }
        self.read_settings();
    }

    fn answered(&mut self, asked: Asked, yes: bool) {
        match (asked, yes) {
            (Asked::FrameGeneration(to), true) => self.set_frame_generation(to),
            (Asked::Download(then, want), true) => self.download(then, want),
            (Asked::Download(Then::Open, _), false) => self.without_nvidia(),
            (Asked::Download(Then::Play, _), false) => {
                self.without_nvidia();
                self.play();
            }
            (Asked::LowDisk, true) => {
                self.low_disk_ok = true;
                self.play();
            }
            (Asked::PlayAnyway, true) => self.start_game(),
            (Asked::OpenLogs, true) => self.open_logs(),
            (Asked::Close, true) => {
                if let Some(p) = &self.preparing {
                    p.close.store(true, Relaxed);
                }
                self.closing = true;
            }
            _ => {}
        }
    }

    /// Turning it on or off asks first, as the shaders are prepared again then; from one kind to the
    /// other they are the same.
    fn ask_frame_generation(&mut self, to: FrameGeneration) {
        if to == self.frame_generation {
            return;
        }
        if to == FrameGeneration::Nvidia && self.missing(Want::FrameGeneration) {
            self.ask_download(Then::FrameGeneration, Want::FrameGeneration);
        } else if to != FrameGeneration::Off && self.frame_generation != FrameGeneration::Off {
            self.set_frame_generation(to);
        } else {
            let (title, accept) = if to != FrameGeneration::Off { (texts::FG_TITLE_ON, texts::TURN_ON) } else { (texts::FG_TITLE_OFF, texts::TURN_OFF) };
            self.ask(Asked::FrameGeneration(to), title, texts::FG_CONFIRM.into(), accept);
        }
    }

    /// Offers NVIDIA's files, with their licenses.
    fn ask_download(&mut self, then: Then, want: Want) {
        let missing = nvidia::missing(&self.paths.upscalers(), want);
        let bytes: u64 = missing.iter().map(|f| f.size).sum();
        let mut links = Vec::new();
        for (name, url) in [(texts::LICENSE_DLSS, nvidia::LICENSE), (texts::LICENSE_REFLEX, nvidia::REFLEX_LICENSE)] {
            if missing.iter().any(|f| f.license == url) {
                links.push((name.to_string(), url));
            }
        }
        let after = match then {
            Then::FrameGeneration if self.frame_generation == FrameGeneration::Off => texts::DOWNLOAD_THEN_SHADERS,
            Then::Open | Then::Play => texts::without_nvidia(self.dlss_missing(), self.frame_generation_missing()),
            _ => "",
        };
        let text = texts::download_text(want == Want::FrameGeneration, bytes.div_ceil(1_000_000), links.len(), after);
        self.ask(Asked::Download(then, want), texts::DOWNLOAD_TITLE, text, texts::DOWNLOAD);
        if let Some((d, _)) = &mut self.dialog {
            d.links = links;
            if matches!(then, Then::Open | Then::Play) {
                d.cancel = Some(texts::NO_DOWNLOAD);
            }
        }
    }

    fn set_anti_aliasing(&mut self, a: AntiAliasing) {
        let r = settings::set_anti_aliasing(&self.paths.settings_file(), a);
        self.saved(r);
    }

    fn set_frame_generation(&mut self, to: FrameGeneration) {
        let switched = (to == FrameGeneration::Off) != (self.frame_generation == FrameGeneration::Off);
        let r = settings::set_frame_generation(&self.paths.settings_file(), self.dlss_g_card(), to);
        let ok = r.is_ok();
        self.saved(r);
        if ok && switched {
            // (The shaders' key depends on it: the game is asked again, or they would still be
            // shown as prepared.)
            self.check_game();
        }
    }

    fn download(&mut self, then: Then, want: Want) {
        let dir = self.paths.upscalers();
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| net::writable(&dir)) {
            self.say(texts::DOWNLOAD_FAILED, &e.to_string());
            return;
        }
        let done = Arc::new(AtomicU64::new(0));
        let total = nvidia::missing(&dir, want).iter().map(|f| f.size).sum();
        self.log("NVIDIA's files: the player accepted NVIDIA's licenses, the download started");
        let (d, shared) = (done.clone(), self.shared_files());
        let fetch = move || {
            nvidia::fetch(&dir, want, &d)?;
            if let Some(s) = shared {
                nvidia::share(&dir, &s);
            }
            Ok(())
        };
        self.downloading = Some(Download { done, total, then, end: Some(Task::start(&self.wake, fetch)) });
    }

    fn downloaded(&mut self, then: Then, r: Result<(), String>) {
        self.log(&format!("NVIDIA's files: {r:?}"));
        match r {
            Ok(()) => match then {
                Then::FrameGeneration => self.set_frame_generation(FrameGeneration::Nvidia),
                Then::Open => {}
                Then::Dlss => self.set_anti_aliasing(AntiAliasing::Dlss),
                Then::Play => self.play(),
            },
            Err(e) => self.say(texts::DOWNLOAD_FAILED, &e),
        }
    }

    /// Play: the shaders first when they are not prepared, then the game.
    fn play(&mut self) {
        if !self.view().can_play() {
            return;
        }
        if self.paths.cache_problem().is_some() {
            self.say(texts::CACHE_TITLE, texts::CACHE_TEXT);
            return;
        }
        // (Never in silence: without its files the game would take FSR's frame generation.)
        if let Some(want) = self.wanted() {
            self.ask_download(Then::Play, want);
            return;
        }
        if self.checking_game.is_some() {
            self.play_wanted = true;
            return;
        }
        self.note = None;
        if let Some(v) = self.answer.as_ref().and_then(|a| a.game.as_ref()).map(|g| g.version.clone()).filter(|v| v != env!("CARGO_PKG_VERSION")) {
            self.say(texts::NOT_STARTED, &texts::versions_differ(&v));
            return;
        }
        // (Not prepared for the game's check without an answer either: the game then says
        // itself what keeps it from starting.)
        if !self.launch.prepare_shaders || !matches!(self.shaders(), Shaders::Pending(_)) {
            self.start_game();
            return;
        }
        // (On battery the game comes first: preparing takes an hour of full load there.)
        if sys::battery().is_some() {
            self.note = Some(texts::NOTE_BATTERY.into());
            self.start_game();
            return;
        }
        let shaders = self.paths.shaders();
        if let Some(free) = sys::free_space(&shaders).filter(|&f| f < 5 << 30 && !self.low_disk_ok) {
            self.ask(Asked::LowDisk, texts::DISK_TITLE, texts::low_disk(&sys::gb(free)), texts::PREPARE);
            return;
        }
        let plan = Plan::native(&self.exe(), &shaders, &self.paths.logs(), self.identity());
        self.preparing = Some(prepare(&self.wake, plan));
    }

    fn prepared(&mut self, end: End) {
        match end {
            End::Done => self.start_game(),
            End::Stopped => self.note = Some(texts::NOTE_STOPPED.into()),
            End::BatteryLow => self.note = Some(texts::NOTE_BATTERY.into()),
            End::GameRunning => self.note = Some(texts::RUNNING.into()),
            End::Failed(Cause::Stuck) => self.say(texts::FAILED_TITLE, &texts::failed(&Cause::Stuck)),
            End::Failed(c) => self.ask(Asked::PlayAnyway, texts::FAILED_TITLE, texts::failed(&c), texts::PLAY_ANYWAY),
        }
        if self.running.is_none() {
            shell::bring_back(self.window as _);
        }
    }

    /// The game, after the player's other programs where they chose to close them.
    fn start_game(&mut self) {
        let Choice { on, keys } = self.close_programs.clone();
        if !on || keys.is_empty() {
            self.open_game();
        } else if programs::as_administrator() {
            // (Opened again from here they would be administrator's too.)
            self.open_game();
            self.note = Some(texts::NOTE_ADMINISTRATOR.into());
        } else {
            let f = self.paths.settings_file();
            self.closing_programs = Some(Task::start(&self.wake, move || programs::close(&f, &keys)));
        }
    }

    fn open_game(&mut self) {
        let exe = self.exe();
        match std::process::Command::new(&exe).current_dir(&self.paths.exe_dir).spawn() {
            Ok(mut child) => {
                self.running = Some(Running::Ours(Some(Task::start(&self.wake, move || child.wait().ok().and_then(|s| s.code()).unwrap_or(-1)))));
                shell::minimize(self.window as _);
            }
            Err(e) => {
                let name = exe.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.say(texts::NOT_STARTED, &format!("{name}: {e}"));
                self.open_programs();
            }
        }
    }

    /// The game ended (`code`: its exit status, when this launcher started it).
    fn ended(&mut self, code: Option<i32>) {
        self.running = None;
        self.open_programs();
        self.read_settings();
        if let Some(code) = code {
            // (This end is told here: its marker would tell the next start of a bad one.)
            let _ = std::fs::remove_file(self.paths.running_marker());
            if code != 0 {
                let errors = newest_log(&self.paths.logs()).map(|d| last_errors(&d)).unwrap_or_default();
                self.ask(Asked::OpenLogs, texts::GAME_ERROR, texts::game_error(code, &errors), texts::OPEN_LOGS);
                if let Some((d, _)) = &mut self.dialog {
                    d.cancel = Some(texts::CLOSE);
                }
            }
            shell::bring_back(self.window as _);
        }
        // (The game may have changed a setting the shaders depend on.)
        self.check_game();
    }

    fn open_logs(&mut self) {
        match newest_log(&self.paths.logs()) {
            Some(p) => shell::select_path(&p),
            None => shell::open_path(&self.paths.logs()),
        }
    }

    /// The window is asked to close: whether it may. During a preparation the player is asked.
    pub fn may_close(&mut self) -> bool {
        // (The game opens as soon as they have closed.)
        if self.closing_programs.is_some() {
            return false;
        }
        if self.preparing.is_none() || self.closing {
            return true;
        }
        self.ask(Asked::Close, texts::CLOSE_TITLE, texts::CLOSE_TEXT.into(), texts::CLOSE);
        false
    }

    /// Whether the preparation's processes have ended, for a window that waits to close.
    pub fn closed(&self) -> bool {
        self.closing && self.preparing.is_none()
    }
}

/// Whether the card has DLSS: NVIDIA's RTX ones.
fn dlss_card(g: &sys::Gpu) -> bool {
    g.vendor == sys::VENDOR_NVIDIA && g.name.contains("RTX")
}

/// The programs' rows, with their keys: the open ones, then the chosen ones that are not.
fn shown_programs<'a>(open: impl Iterator<Item = (&'a str, u64)>, chosen: &[String]) -> Vec<(String, view::Program)> {
    let mut v: Vec<(String, view::Program)> = Vec::new();
    for (key, bytes) in open {
        match v.iter_mut().find(|(k, _)| k == key) {
            Some((_, p)) => p.mib = p.mib.map(|m| m + (bytes >> 20)),
            None => v.push((key.into(), view::Program { name: programs::shown(key), mib: Some(bytes >> 20), chosen: chosen.iter().any(|k| k == key) })),
        }
    }
    let closed: Vec<&String> = chosen.iter().filter(|k| !v.iter().any(|(o, _)| o == *k)).collect();
    v.extend(closed.into_iter().map(|k| (k.clone(), view::Program { name: programs::shown(k), mib: None, chosen: true })));
    v
}

/// A list of devices after its first item, which leaves the choice to Windows.
fn list(first: &str, others: impl Iterator<Item = String>, chosen: usize) -> List {
    List { names: std::iter::once(first.to_string()).chain(others).collect(), chosen }
}

/// Whether the card has DLSS Frame Generation: GeForce RTX 40 and 50.
fn dlss_g_card(name: &str) -> bool {
    name.split_once("RTX ").is_some_and(|(_, n)| matches!(n.as_bytes(), [b'4' | b'5', b'0', b'5'..=b'9', b'0', ..]))
}

/// The newest session's folder in the logs (they are named by their time).
fn newest_log(logs: &Path) -> Option<PathBuf> {
    let dated = |p: &PathBuf| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()));
    std::fs::read_dir(logs).ok()?.flatten().map(|e| e.path()).filter(dated).max()
}

/// The last error lines of a session's log (the time stamps left out).
fn last_errors(dir: &Path) -> Vec<String> {
    let Ok(b) = std::fs::read(dir.join("dsport.log")) else { return Vec::new() };
    let t = String::from_utf8_lossy(&b);
    let errs: Vec<String> = t.lines().filter_map(|l| l.split_once("] E: ").map(|(_, m)| m.chars().take(200).collect())).collect();
    errs[errs.len().saturating_sub(3)..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_with_dlss_frame_generation() {
        for n in ["NVIDIA GeForce RTX 5060 Ti", "NVIDIA GeForce RTX 4090", "NVIDIA GeForce RTX 4050 Laptop GPU"] {
            assert!(dlss_g_card(n), "{n}");
        }
        for n in ["NVIDIA GeForce RTX 3080", "Quadro RTX 4000", "NVIDIA GeForce GTX 1080", "AMD Radeon RX 7900 XT"] {
            assert!(!dlss_g_card(n), "{n}");
        }
    }

    #[test]
    fn the_programs_open_and_those_chosen_before() {
        let v = shown_programs([("firefox.exe", 300 << 20), ("steam.exe", 90 << 20), ("firefox.exe", 50 << 20)].into_iter(), &["firefox.exe".into(), "discord.exe".into()]);
        let row = |name: &str, mib, chosen| view::Program { name: name.into(), mib, chosen };
        assert_eq!(v.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(), [row("Firefox", Some(350), true), row("Steam", Some(90), false), row("Discord", None, true)]);
        assert_eq!(v[2].0, "discord.exe");
    }

    #[test]
    fn cards_with_dlss() {
        let card = |vendor, name: &str| sys::Gpu { vendor, name: name.into(), ..Default::default() };
        assert!(dlss_card(&card(sys::VENDOR_NVIDIA, "NVIDIA GeForce RTX 2060")));
        assert!(!dlss_card(&card(sys::VENDOR_NVIDIA, "NVIDIA GeForce GTX 1660")));
        assert!(!dlss_card(&card(sys::VENDOR_AMD, "AMD Radeon RX 7900 XTX")));
    }

    #[test]
    fn the_last_errors_of_the_newest_session() {
        let d = std::env::temp_dir().join(format!("lone-shade-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["20261219-100000", "20261220-090000", "checks"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        let newest = newest_log(&d).unwrap();
        assert!(newest.ends_with("20261220-090000"));
        std::fs::write(newest.join("dsport.log"), "[1] I: a\n[2] E: one\n[3] E: two\n[4] E: three\n[5] E: four\n").unwrap();
        assert_eq!(last_errors(&newest), ["two", "three", "four"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
