//! What the window shows (`View`, made by the engine) and what the player asks of it (`Action`):
//! the drawing knows nothing else of the game.

use launcher_core::settings::{AntiAliasing, FrameGeneration};

/// The game folder, as the page shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Game {
    /// None chosen.
    None,
    Checking,
    /// Its version, and whether its executable is the one the port was tested with.
    Ready { version: String, tested: bool },
    Bad(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gpu {
    Reading,
    /// Its name and video memory.
    Ready(String),
    /// No Vulkan or no card with it.
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shaders {
    /// No game yet, or the game's check has not answered.
    Unknown,
    Checking,
    Ready,
    /// Prepared when Play is pressed, and why.
    Pending(&'static str),
    /// Could not be prepared on this PC: the game makes them while it plays.
    GivenUp,
    Preparing { part: f32, minutes: Option<u64>, stopping: bool },
}

#[derive(Clone, Debug, Default)]
pub struct List {
    pub names: Vec<String>,
    pub chosen: usize,
}

/// A program that holds video memory, or one chosen earlier that is not open now.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: String,
    /// What it holds now, in MiB (none: not open).
    pub mib: Option<u64>,
    pub chosen: bool,
}

#[derive(Clone, Debug)]
pub struct View {
    /// The game's folder or archive, for its line.
    pub folder: Option<String>,
    pub game: Game,
    pub gpu: Gpu,
    pub shaders: Shaders,
    pub anti_aliasing: AntiAliasing,
    /// What can be chosen on this PC, in their order.
    pub anti_aliasing_offered: Vec<AntiAliasing>,
    /// DLSS is chosen and NVIDIA's file for it is still to be fetched.
    pub dlss_missing: bool,
    pub frame_generation: FrameGeneration,
    /// What can be chosen on this PC, in their order.
    pub frame_generation_offered: Vec<FrameGeneration>,
    /// NVIDIA's is chosen and its files are still to be fetched.
    pub frame_generation_missing: bool,
    pub full_textures: bool,
    /// The settings of `options::SETTINGS`, in its order.
    pub settings: Vec<u32>,
    /// The lists of this PC's devices: names, and the one chosen.
    pub monitor: List,
    pub resolution: List,
    pub refresh: List,
    pub sound: List,
    /// The card generates more than one frame for each of the game's (RTX 50).
    pub more_frames: bool,
    /// The logos and the opening movie are skipped when the game starts.
    pub skip_intro: bool,
    pub full_recommended: bool,
    /// The chosen programs are closed while the game runs.
    pub close_programs: bool,
    /// None: being read.
    pub programs: Option<Vec<Program>>,
    /// They are closing now, and the game opens after them.
    pub closing_programs: bool,
    /// The game runs: it owns its settings file, and Play waits.
    pub running: bool,
    /// NVIDIA's files being downloaded: the part done.
    pub download: Option<f32>,
    /// The last thing to say in the bottom line, over the usual one.
    pub note: Option<String>,
    pub dialog: Option<Dialog>,
}

impl View {
    /// Whether the folder and the settings can change now.
    pub fn idle(&self) -> bool {
        !self.running && !self.closing_programs && self.download.is_none() && !matches!(self.shaders, Shaders::Preparing { .. })
    }

    /// Whether Play does something now.
    pub fn can_play(&self) -> bool {
        self.idle() && matches!(self.game, Game::Ready { .. })
    }
}

/// A question or a message over the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    pub title: String,
    pub text: String,
    /// Web pages offered in it: their names and addresses.
    pub links: Vec<(String, &'static str)>,
    pub accept: &'static str,
    /// None: a message with one button.
    pub cancel: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    ChooseFolder,
    Play,
    StopPreparing,
    /// Prepare the shaders again after it could not be done.
    PrepareAgain,
    AntiAliasing(AntiAliasing),
    FrameGeneration(FrameGeneration),
    FullTextures(bool),
    SkipIntro(bool),
    ClosePrograms(bool),
    /// A program of `View::programs` by its place: closed with the others, or not.
    CloseProgram(usize),
    /// A setting of `options::SETTINGS` by its place, and its value.
    Set(usize, u32),
    Preset(usize),
    Monitor(usize),
    Resolution(usize),
    Refresh(usize),
    Sound(usize),
    OpenLogs,
    /// The open dialog's answer.
    Answer(bool),
    /// The open dialog closed without an answer (Escape, a click outside it).
    Dismiss,
    OpenLink(&'static str),
}
