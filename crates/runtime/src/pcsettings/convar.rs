//! The title's console variables the PC settings set while the game runs (PPSA01341
//! 01.007.000; FINDINGS.md 2026-11-06 afternoon and night). Each is an object in the main
//! executable's data, built the first time code uses it (`ConVar` constructors: bool
//! eboot+0x450a20, int +0x431500, float +0x9260b0; each stores its vtable at +0, a pointer to
//! its storage at +0x60 and its value at +0x68). The storage of the render variables is a field
//! of the render settings block (eboot+0x2f13b40, 0xD8A bytes), which the renderer copies for
//! each view (memcpy at eboot+0xa22e45, +0xa4f2dd) and reads from the copy: the port writes the
//! value into both, once the object exists (its vtable set), and keeps the title's own value to
//! put back. Each object is checked by its name string first (another title version is left
//! alone and logged).

use parking_lot::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool,
    Int,
    Float,
}

pub struct Var {
    pub name: &'static str,
    /// Module-relative addresses of the name string and the object.
    string: u64,
    obj: u64,
    pub kind: Kind,
}

const fn v(name: &'static str, string: u64, obj: u64, kind: Kind) -> Var {
    Var { name, string, obj, kind }
}

pub const VARS: &[Var] = &[
    // The renderer's own: whether its draws' jobs wait in the frame for the GPU's index cull
    // counts, to leave out the draws the culls emptied (`apply`).
    v("cullZeroIndexIndirectCalls", 0x24bc876, 0x2f32ae0, Kind::Bool),
    v("r_bloomEnable", 0x24ebf06, 0x2f0ba58, Kind::Bool),
    v("r_bloomOverrideEnable", 0x2479775, 0x2f0bc48, Kind::Bool),
    v("r_dofOverrideEnable", 0x2440f19, 0x2f0c8f8, Kind::Bool),
    v("r_dofFarAmount", 0x241a954, 0x2f0cce8, Kind::Float),
    v("r_dofNearAmount", 0x2423fb6, 0x2f0c9e8, Kind::Float),
    v("r_vignetteOverrideEnable", 0x23c6d08, 0x2f0c228, Kind::Bool),
    v("r_vignetteScale", 0x23fe798, 0x2f0c518, Kind::Float),
    v("r_enableCascadeShadows", 0x23eb9ca, 0x2f1cce0, Kind::Bool),
    v("r_enableSpotShadows", 0x23cfe9e, 0x2f1a190, Kind::Bool),
    v("r_contactShadowsEnabled", 0x24a95a9, 0x2f1c300, Kind::Bool),
    v("r_ssrMaxIterations", 0x2407e0b, 0x2f20008, Kind::Int),
    v("r_virtualGeometryScaleMultiplier", 0x2470e6c, 0x2f2deb8, Kind::Float),
    v("r_virtualGeometryNumShadowCascades", 0x23c6f14, 0x2f2dfb8, Kind::Int),
    v("r_aaHistorySharpeningStrength", 0x2424018, 0x2f0e0b8, Kind::Float),
    v("r_motionBlurAmount", 0x2451804, 0x2f0d0d8, Kind::Float),
    v("r_forceLod", 0x23ebbb8, 0x2f2fb30, Kind::Int),
    // The tessellation the title's render configs set per Visual Mode (misc/renderconfig_ps5_*.txt:
    // density 8 Performance, 13 PS5 Pro, 18 Cinematic; fade-out start 12, 13, 15; smallest edge
    // 0.04, 0.04, 0.02): float ConVars built at eboot+0x961bd0, +0x961da7, +0x961d0a.
    v("r_tessellationDensity", 0x2482e48, 0x2f2bb88, Kind::Float),
    v("r_tessellationFadeOutStart", 0x23cff49, 0x2f2be88, Kind::Float),
    v("r_tessellationSmallestEdgeLength", 0x24bc7b7, 0x2f2bd88, Kind::Float),
    // An enum (an int in the render settings): EAAMethods::Off 0, TAA 1 (the title's).
    v("r_aaMethod", 0x246708e, 0x2f0d5d8, Kind::Int),
    // The TAA's projection jitter (bool, built at eboot+0x9222ce) and a jitter index forced in
    // its place (int, -1 the default: the title's own sequence; at most 100; +0x9223ec): the
    // upscalers hold the title's jitter at a phase of their choosing (`gpu::upscale`).
    v("r_aaEnableTemporalProjectMatrixJitter", 0x2467099, 0x2f0d7d8, Kind::Bool),
    v("r_aaForceJitterIndex", 0x23cfd87, 0x2f0d9b8, Kind::Int),
    // The wind simulation the grass and plants sway by (diagnosis: the grass glitch).
    v("r_windSimEnable", 0x2482de5, 0x2f24508, Kind::Bool),
    v("r_windSimAsync", 0x2407e6d, 0x2f245f8, Kind::Bool),
    v("r_virtualGeometryDisplacement_Enable", 0x24a087d, 0x2f2e1b8, Kind::Bool),
    // The title's index-buffer culling, for diagnosis (`convar <name> 0|1|title`): per visible
    // item, compute passes that compact the item's index buffer before its draw (bool ConVars
    // built at eboot+0x97626e and +0x9762ef; their storage the render settings' +0xcaa and
    // +0xcab: the culling's own value at +0x68 stayed 1 while the title's console turned it off,
    // memory dumps of run -022418). Off ran x0.944-0.997 in-run everywhere measured (FINDINGS.md
    // 2026-11-16).
    v("doIndexBufferCulling", 0x24a093d, 0x2f32cc0, Kind::Bool),
    v("doSunShadowIndexBufferCulling", 0x23d9927, 0x2f32db0, Kind::Bool),
    // The sun's shadows: how far from the camera they reach and where its cascades end (float
    // ConVars built at eboot+0x947a63 to +0x947d02, each 0 to 1000; their storage the render
    // settings' +0xd8 to +0xe8). The static items' draws into the cascades are the largest
    // block of commands at the heavy places (FINDINGS.md 2026-11-17 night): a shorter reach
    // draws fewer of them (`Setting_PC_ShadowDistance`).
    v("sunShadowMaxDistance", 0x244115b, 0x2f1d380, Kind::Float),
    v("sunShadowCascadeDistance0", 0x24c5eaf, 0x2f1d480, Kind::Float),
    v("sunShadowCascadeDistance1", 0x24a0710, 0x2f1d580, Kind::Float),
    v("sunShadowCascadeDistance2", 0x244a8d4, 0x2f1d680, Kind::Float),
    v("sunShadowCascadeDistance3", 0x248c595, 0x2f1d780, Kind::Float),
    // The particle ribbons' tessellation, for diagnosis (the straight lines on souls' and
    // sparks' trails players see; float density 10 and int limit 10, ConVars built at
    // eboot+0x95ec9a and +0x95ed37).
    v("particleRibbonTessDensity", 0x242dc91, 0x2f26fa8, Kind::Float),
    v("particleRibbonTessLimit", 0x23ebafa, 0x2f270a8, Kind::Int),
    // Whether the frame updates the indirect light's probes (bool; `pcsettings::gi_every`).
    v("GIEnableUpdates", 0x23f53b5, 0x2f21d28, Kind::Bool),
    // The culling switches, for diagnosis (`DS_CONVARS`): which of the title's in-frame waits for
    // GPU culling results each one removes (bool ConVars, found by their name's lea and the
    // constructor call after it).
    v("doIndexBufferCulling", 0x24a093d, 0x2f32cc0, Kind::Bool),
    v("doSunShadowIndexBufferCulling", 0x23d9927, 0x2f32db0, Kind::Bool),
    v("forceUseLastIndexBufferCullingResults", 0x23ebbd9, 0x2f32ea0, Kind::Bool),
    v("threadedCulling", 0x24d8f8c, 0x2f32620, Kind::Bool),
    v("groupCulling", 0x23d991a, 0x2f32530, Kind::Bool),
    v("r_EnableOptimizedFrustumCulling", 0x2482d72, 0x2f1cec0, Kind::Bool),
    v("r_enableLightOcclusionCulling", 0x24534f9, 0x2f19900, Kind::Bool),
    v("r_enableVirtualGeometryOcclusion", 0x244121e, 0x2f2dae8, Kind::Bool),
    v("r_tessellationEnableObjectOcclusion", 0x24961f6, 0x2f2af08, Kind::Bool),
    // The async compute switches and the frame wait, for diagnosis (`DS_CONVARS`): the port runs
    // the title's compute queues in turn with graphics, each change a submission.
    v("r_ForceGpuWaitForPrevFrame", 0x2424351, 0x2f32070, Kind::Bool),
    v("r_tessellationEnableAsyncCompute", 0x2436dc4, 0x2f2ae18, Kind::Bool),
    v("r_waterEnableAsyncCompute", 0x24a9608, 0x2f29988, Kind::Bool),
    v("r_windSimAsync", 0x2407e6d, 0x2f245f8, Kind::Bool),
];

/// The variables: `VARS`, then those of `DS_CONVAR_FILE` (diagnosis: a text file, a line each of
/// `<name> <string> <object> bool|int|float`, the addresses module-relative in hex).
fn vars() -> &'static [Var] {
    static ALL: OnceLock<Vec<Var>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Var> = VARS.iter().map(|x| v(x.name, x.string, x.obj, x.kind)).collect();
        if let Ok(path) = std::env::var("DS_CONVAR_FILE") {
            match std::fs::read_to_string(&path) {
                Ok(text) => all.extend(text.lines().filter_map(parse_line).filter(|x| VARS.iter().all(|k| k.name != x.name))),
                Err(e) => crate::warn!("pc settings: DS_CONVAR_FILE: {e}"),
            }
        }
        all
    })
}

/// One line of `DS_CONVAR_FILE`; its object must lie in the executable's data.
fn parse_line(line: &str) -> Option<Var> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let [name, string, obj, kind] = w[..] else { return None };
    let hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    let kind = match kind {
        "bool" => Kind::Bool,
        "int" => Kind::Int,
        "float" => Kind::Float,
        _ => return None,
    };
    let obj = hex(obj).filter(|o| *o >= DATA.start && *o + 0x70 <= DATA.end)?;
    Some(v(Box::leak(name.to_string().into_boxed_str()), hex(string)?, obj, kind))
}

/// The render settings block (its storage the render variables' own) and its size.
const SETTINGS: u64 = 0x2f13b40;
const SETTINGS_LEN: u64 = 0xD8A;

/// Bool variables on in one frame of every so many alone (`want_every`): (variable, frames). Their
/// value is changed in the frame's copy of the settings, so each frame's work reads one value
/// throughout, and the title's own stays as it is.
static EVERY: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());
static ANY_EVERY: AtomicBool = AtomicBool::new(false);

/// Wants a bool variable on in one of every `n` frames only (1 or 0: in all, as the title has it).
pub fn want_every(name: &str, n: u64) -> Result<(), String> {
    let i = index(name).filter(|&i| vars()[i].kind == Kind::Bool).ok_or_else(|| format!("no bool console variable {name}"))?;
    let mut e = EVERY.lock();
    e.retain(|x| x.0 != i);
    if n > 1 {
        e.push((i, n));
    }
    ANY_EVERY.store(!e.is_empty(), Ordering::Relaxed);
    Ok(())
}

/// The frame's copy of the render settings just made at `copy` (`dispmode::hook_snapshot`).
pub fn frame_copy(copy: u64) {
    if !ANY_EVERY.load(Ordering::Relaxed) {
        return;
    }
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed);
    let base = BASE.load(Ordering::Relaxed);
    for &(i, n) in EVERY.lock().iter() {
        if frame % n == 0 || base == 0 || !ok(i) {
            continue;
        }
        let obj = base + vars()[i].obj;
        if unsafe { (obj as *const u64).read_volatile() } == 0 {
            continue;
        }
        if let Some(at) = fields(base, obj).1.and_then(|s| copy_offset(s - base)) {
            unsafe { ((copy + at) as *mut u8).write_volatile(0) };
        }
    }
}

/// Where a variable whose storage lies at `storage` (module-relative) is in a copy of the settings.
fn copy_offset(storage: u64) -> Option<u64> {
    storage.checked_sub(SETTINGS).filter(|o| *o < SETTINGS_LEN)
}

const VALUE: u64 = 0x68;
const STORAGE: u64 = 0x60;
/// The main executable's writable data (its PT_LOAD at 0x26dc000, 0xc957c1 bytes in memory):
/// a storage pointer elsewhere is not followed.
const DATA: std::ops::Range<u64> = 0x26dc000..0x33717c1;

/// The variable's value fields: its own (+0x68) and, when it has one in the executable's
/// data, its storage (what the renderer reads).
fn fields(base: u64, obj: u64) -> (u64, Option<u64>) {
    let storage = unsafe { ((obj + STORAGE) as *const u64).read_volatile() };
    let valid = storage >= base + DATA.start && storage + 4 <= base + DATA.end;
    (obj + VALUE, valid.then_some(storage))
}

unsafe fn read(kind: Kind, at: u64) -> u32 {
    unsafe {
        match kind {
            Kind::Bool => (at as *const u8).read_volatile() as u32,
            _ => (at as *const u32).read_volatile(),
        }
    }
}

unsafe fn write(kind: Kind, at: u64, bits: u32) {
    unsafe {
        match kind {
            Kind::Bool => (at as *mut u8).write_volatile((bits & 0xff) as u8),
            _ => (at as *mut u32).write_volatile(bits),
        }
    }
}

struct State {
    /// Wanted value (bits) per var; `None`: the title's own.
    want: Vec<Option<u32>>,
    /// A float variable wanted as the title's own value times this factor (`want_scaled`),
    /// where no fixed value is wanted.
    scale: Vec<Option<f32>>,
    /// A float variable wanted no higher than this (`want_capped`), where neither a fixed
    /// value nor a factor is wanted: the title's own value where that is lower.
    cap: Vec<Option<f32>>,
    /// The title's own value, read before the first write.
    orig: Vec<Option<u32>>,
    /// What the port wrote last.
    wrote: Vec<Option<u32>>,
}

static BASE: AtomicU64 = AtomicU64::new(0);
static OK: OnceLock<Vec<bool>> = OnceLock::new();

fn ok(i: usize) -> bool {
    OK.get().is_some_and(|o| o[i])
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static DIRTY: AtomicBool = AtomicBool::new(false);

/// Checks each object's name in the main executable's image (`base` its load address).
pub fn init(base: u64, image: &[u8]) {
    BASE.store(base, Ordering::Relaxed);
    let mut bad = Vec::new();
    let mut found = Vec::new();
    for var in vars() {
        let s = var.string as usize;
        let ok = image.get(s..s + var.name.len() + 1).is_some_and(|b| &b[..var.name.len()] == var.name.as_bytes() && b[var.name.len()] == 0);
        found.push(ok);
        if !ok {
            bad.push(var.name);
        }
    }
    let _ = OK.set(found);
    if bad.is_empty() {
        crate::info!("pc settings: {} title console variables found", vars().len());
    } else {
        crate::warn!("pc settings: console variables not where expected (another title version?), left alone: {}", bad.join(", "));
    }
    *STATE.lock() = Some(State { want: vec![None; vars().len()], scale: vec![None; vars().len()], cap: vec![None; vars().len()], orig: vec![None; vars().len()], wrote: vec![None; vars().len()] });
    // The stored PC settings (read before the executable loaded).
    super::apply();
}

/// The main executable's load address (0 before it loaded).
pub fn base() -> u64 {
    BASE.load(Ordering::Relaxed)
}

fn index(name: &str) -> Option<usize> {
    vars().iter().position(|v| v.name == name)
}

pub fn float(v: f32) -> u32 {
    v.to_bits()
}

/// Sets the wanted value of a variable (`None`: the title's own); applied at the next `tick`.
pub fn want(name: &str, bits: Option<u32>) {
    let Some(i) = index(name) else {
        crate::warn!("pc settings: no console variable {name}");
        return;
    };
    if let Some(s) = STATE.lock().as_mut() {
        if s.want[i] != bits {
            s.want[i] = bits;
            DIRTY.store(true, Ordering::Relaxed);
        }
    }
}

/// Wants a float variable at the title's own value times `factor` (`None`: no scaling), applied at
/// the next `tick`; the title's own value follows the title's later writes (its setting changed).
pub fn want_scaled(name: &str, factor: Option<f32>) {
    let Some(i) = index(name) else {
        crate::warn!("pc settings: no console variable {name}");
        return;
    };
    if let Some(s) = STATE.lock().as_mut() {
        if s.scale[i] != factor {
            s.scale[i] = factor;
            DIRTY.store(true, Ordering::Relaxed);
        }
    }
}

/// Wants a float variable no higher than `cap` (`None`: no cap), applied at the next `tick`: the
/// title's own value stays where it is lower, and follows the title's later writes (a level's
/// own setting).
pub fn want_capped(name: &str, cap: Option<f32>) {
    let Some(i) = index(name) else {
        crate::warn!("pc settings: no console variable {name}");
        return;
    };
    if let Some(s) = STATE.lock().as_mut() {
        if s.cap[i] != cap {
            s.cap[i] = cap;
            DIRTY.store(true, Ordering::Relaxed);
        }
    }
}

/// A scaled value as the port writes it: one bit off the plain value, -0.0 for zero. The title's
/// own later write of the plain value (its setting moved there, as the Motion Blur slider to 0
/// while the mouse blur is Off) then differs from the port's and is taken as its new own value.
fn marked(v: f32) -> u32 {
    if v == 0.0 { (-0.0f32).to_bits() } else { v.to_bits() ^ 1 }
}

fn fmt(kind: Kind, bits: u32) -> String {
    match kind {
        Kind::Bool => ((bits & 0xff) != 0).to_string(),
        Kind::Int => (bits as i32).to_string(),
        Kind::Float => f32::from_bits(bits).to_string(),
    }
}

/// Writes the wanted values into the objects that exist (each flip, cheap when nothing waits).
/// Every ~2 s the wanted values are checked again: the title writes some of them itself when its
/// display mode changes (its render configs: the tessellation), as the render scale's pulses do.
pub fn tick() {
    static TICKS: AtomicU64 = AtomicU64::new(0);
    if TICKS.fetch_add(1, Ordering::Relaxed) % 120 == 119 && STATE.lock().as_ref().is_some_and(|s| s.want.iter().any(Option::is_some) || s.scale.iter().any(Option::is_some) || s.cap.iter().any(Option::is_some)) {
        DIRTY.store(true, Ordering::Relaxed);
    }
    if !DIRTY.load(Ordering::Relaxed) {
        return;
    }
    let base = BASE.load(Ordering::Relaxed);
    if base == 0 {
        return;
    }
    let mut g = STATE.lock();
    let Some(s) = g.as_mut() else { return };
    let mut waiting = false;
    for (i, var) in vars().iter().enumerate() {
        if !ok(i) {
            continue;
        }
        let obj = base + var.obj;
        let built = unsafe { (obj as *const u64).read_volatile() } != 0;
        let scaled = var.kind == Kind::Float && s.want[i].is_none() && s.scale[i].is_some();
        let capped = var.kind == Kind::Float && s.want[i].is_none() && !scaled && s.cap[i].is_some();
        if s.want[i].is_none() && !scaled && !capped && s.wrote[i].is_none() {
            continue;
        }
        if !built {
            waiting = true;
            continue;
        }
        let (own, storage) = fields(base, obj);
        // What the renderer reads: the storage when the variable has one.
        let cur = unsafe { read(var.kind, storage.unwrap_or(own)) };
        let own_cur = unsafe { read(var.kind, own) };
        if s.orig[i].is_none() {
            s.orig[i] = Some(cur);
            if storage.is_none() {
                crate::info!("pc settings: {} has no storage in the render settings (its own value only)", var.name);
            }
        } else if s.wrote[i].is_none() {
            // No write of the port's outstanding: the value now is the title's own (its setting
            // may have changed meanwhile).
            s.orig[i] = Some(cur);
        } else if s.wrote[i].is_some_and(|w| cur != w) {
            // The title wrote it since the port did (its own setting changed): its new own value.
            s.orig[i] = Some(cur);
            crate::info!("pc settings: {} set by the title to {}", var.name, fmt(var.kind, cur));
        }
        // What the port wants written: a fixed value, the title's own times a factor, or a
        // cap below the title's own; else the title's own put back after a write of the port's.
        let ports = s.want[i]
            .or_else(|| if scaled { s.orig[i].map(|o| marked(f32::from_bits(o) * s.scale[i].unwrap_or(1.0))) } else { None })
            .or_else(|| match (capped, s.cap[i], s.orig[i]) {
                (true, Some(cap), Some(o)) if f32::from_bits(o) > cap => Some(marked(cap)),
                _ => None,
            });
        let target = ports.or(if s.wrote[i].is_some() { s.orig[i] } else { None });
        let Some(target) = target else { continue };
        if cur != target || own_cur != target || s.wrote[i] != Some(target) {
            unsafe {
                write(var.kind, own, target);
                if let Some(st) = storage {
                    write(var.kind, st, target);
                }
            }
            crate::info!(
                "pc settings: {} = {} (the title's own {})",
                var.name,
                fmt(var.kind, target),
                s.orig[i].map(|o| fmt(var.kind, o)).unwrap_or_default()
            );
            s.wrote[i] = if ports.is_some() { Some(target) } else { None };
        }
    }
    if !waiting {
        DIRTY.store(false, Ordering::Relaxed);
    }
}

/// The title's own value of a variable, once read (for the log and the presets).
pub fn title_value(name: &str) -> Option<u32> {
    let i = index(name)?;
    STATE.lock().as_ref()?.orig[i]
}

/// Logs every variable: whether the title built it, its value, what the port wants (`convars`).
pub fn report() {
    let base = BASE.load(Ordering::Relaxed);
    let g = STATE.lock();
    let Some(s) = g.as_ref() else { return };
    let lines: Vec<String> = vars()
        .iter()
        .enumerate()
        .map(|(i, var)| {
            let obj = base + var.obj;
            let ok = ok(i);
            let built = ok && base != 0 && unsafe { (obj as *const u64).read_volatile() } != 0;
            let cur = built.then(|| {
                let (own, storage) = fields(base, obj);
                unsafe { read(var.kind, storage.unwrap_or(own)) }
            });
            format!(
                "{} {}",
                var.name,
                match (ok, cur) {
                    (false, _) => "not found".to_string(),
                    (true, None) => "not built yet".to_string(),
                    (true, Some(c)) => format!("= {}{}", fmt(var.kind, c), s.want[i].map(|w| format!(" (wanted {})", fmt(var.kind, w))).unwrap_or_default()),
                }
            )
        })
        .collect();
    crate::info!("pc settings: console variables: {}", lines.join("; "));
}

/// A variable set by name for a test (`convar <name> <value|title>`): the value parsed by the
/// variable's kind; `title` puts the title's own back.
pub fn set_for_test(name: &str, value: &str) -> Result<(), String> {
    // (`every:<n>`: on in one of every n frames, `want_every`.)
    if let Some(n) = value.strip_prefix("every:") {
        return want_every(name, n.parse().map_err(|_| format!("bad number of frames '{n}'"))?);
    }
    if ANY_EVERY.load(Ordering::Relaxed) && value == "title" {
        let _ = want_every(name, 1);
    }
    let i = index(name).ok_or_else(|| format!("no console variable {name} (known: {})", vars().iter().map(|v| v.name).collect::<Vec<_>>().join(", ")))?;
    let bits = if value == "title" {
        None
    } else {
        Some(match vars()[i].kind {
            Kind::Bool => match value {
                "1" | "true" | "on" => 1,
                "0" | "false" | "off" => 0,
                _ => return Err(format!("bad bool '{value}'")),
            },
            Kind::Int => value.parse::<i32>().map_err(|_| format!("bad int '{value}'"))? as u32,
            Kind::Float => value.parse::<f32>().map_err(|_| format!("bad float '{value}'"))?.to_bits(),
        })
    };
    want(name, bits);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_offsets() {
        assert_eq!(copy_offset(SETTINGS + 0xd30), Some(0xd30));
        assert_eq!(copy_offset(SETTINGS + SETTINGS_LEN), None);
        assert_eq!(copy_offset(SETTINGS - 1), None);
    }

    #[test]
    fn file_lines() {
        let x = parse_line("r_someOption 0x23c6f14 0x2f2dfb8 int").unwrap();
        assert_eq!((x.name, x.string, x.obj, x.kind), ("r_someOption", 0x23c6f14, 0x2f2dfb8, Kind::Int));
        // Not four words, an unknown kind, an object outside the executable's data.
        for bad in ["", "a 0x1 0x2f2dfb8", "a 0x1 0x2f2dfb8 text", "a 0x1 0x10 int"] {
            assert!(parse_line(bad).is_none(), "{bad}");
        }
    }
}
