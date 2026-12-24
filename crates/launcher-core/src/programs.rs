//! The player's other programs and the video memory they hold: the chosen ones are closed while
//! the game runs and opened again after it (off until the player turns it on). Minimizing or
//! freezing a program gives none of its video memory back, only its end does (Firefox, 2026-12-24:
//! 1,658 MiB minimized and frozen, 0 closed).
//!
//! They are asked to close through Windows' Restart Manager, as an installer asks: a program with
//! something unsaved can refuse, and then it stays open. None is ever ended by force.

use crate::shell::wide;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};

/// Under this a program is not worth closing.
const WORTH: u64 = 30 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// Its executable's file name, lower case: what the player's choice is kept by (the folder
    /// changes with the version in some).
    pub key: String,
    /// The bytes it and its helpers hold in the card.
    pub bytes: u64,
    /// Its first process, one for each time it is open. (Its helpers end with it: asked too, they
    /// made Windows refuse them all, Firefox's 17 processes on 2026-12-24.)
    roots: Vec<u32>,
}

/// A name to show for a program's key: `firefox.exe`, "Firefox".
pub fn shown(key: &str) -> String {
    let stem = key.strip_suffix(".exe").unwrap_or(key);
    let mut c = stem.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A process as the snapshot has it, with its program's path (empty: not the player's to close).
#[derive(Clone, Debug, Default)]
struct Process {
    parent: u32,
    path: String,
}

/// The program a process belongs to: the first of its line of parents in the same folder or above
/// it (Steam's web pages run from a folder within Steam's). What Windows runs for a program, such
/// as its WebView pages, counts as that program's; Windows' own processes as nobody's.
fn owner(pid: u32, all: &HashMap<u32, Process>, windows: &str) -> Option<u32> {
    let folder = |p: &str| p.rsplit_once('\\').map(|(d, _)| format!("{d}\\")).unwrap_or_default();
    let lent = |p: &str| p.is_empty() || p.starts_with(windows) || p.ends_with("\\msedgewebview2.exe");
    let mut at = pid;
    // (A bound: a parent's id may have been given to a later process, even in a ring.)
    for _ in 0..16 {
        let p = all.get(&at)?;
        match all.get(&p.parent).filter(|_| p.parent != at) {
            Some(up) if lent(&p.path) => {
                if lent(&up.path) && !up.path.ends_with("\\msedgewebview2.exe") {
                    return None;
                }
                at = p.parent;
            }
            Some(up) if !lent(&up.path) && p.path.starts_with(&folder(&up.path)) => at = p.parent,
            _ => return (!lent(&p.path)).then_some(at),
        }
    }
    None
}

fn processes() -> HashMap<u32, Process> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut out = HashMap::new();
    // SAFETY: the snapshot is closed after its walk; the entry says its size.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let path = opened(e.th32ProcessID, path_of).flatten().unwrap_or_default().to_lowercase();
            out.insert(e.th32ProcessID, Process { parent: e.th32ParentProcessID, path });
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// `f` on the process's handle, when it can be opened to be asked about.
fn opened<T>(pid: u32, f: impl FnOnce(HANDLE) -> T) -> Option<T> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: the handle lives through the call.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let r = f(h);
        CloseHandle(h);
        Some(r)
    }
}

fn path_of(h: HANDLE) -> Option<String> {
    use windows_sys::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    // SAFETY: the buffer and its length.
    (unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, b.as_mut_ptr(), &mut n) } != 0).then(|| String::from_utf16_lossy(&b[..n as usize]))
}

fn started(h: HANDLE) -> Option<FILETIME> {
    use windows_sys::Win32::System::Threading::GetProcessTimes;
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut c, mut e, mut k, mut u) = (zero, zero, zero, zero);
    // SAFETY: four times to fill.
    (unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) } != 0).then_some(c)
}

/// The arguments a process was started with (what follows its program).
fn arguments(h: HANDLE) -> Option<String> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(h: HANDLE, class: i32, out: *mut core::ffi::c_void, size: u32, len: *mut u32) -> i32;
    }
    const COMMAND_LINE: i32 = 60;
    // (A UNICODE_STRING, then its text: Windows' limit is 32,767 characters.)
    let mut b = vec![0u64; 8200];
    let mut n = 0;
    // SAFETY: the buffer and its size; on success it starts with the string's length and address,
    // which lies in the buffer.
    let line = unsafe {
        if NtQueryInformationProcess(h, COMMAND_LINE, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut n) < 0 || b[1] == 0 {
            return None;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(b[1] as *const u16, (b[0] & 0xFFFF) as usize / 2))
    };
    Some(after_program(&line).to_string())
}

/// A command line without its first word, the program.
fn after_program(line: &str) -> &str {
    let line = line.trim_start();
    let rest = match line.strip_prefix('"') {
        Some(l) => l.split_once('"').map_or("", |(_, r)| r),
        None => line.split_once(char::is_whitespace).map_or("", |(_, r)| r),
    };
    rest.trim()
}

/// A Store app's id, by which Windows opens it (its executable cannot be started by itself).
fn store_id(h: HANDLE) -> Option<String> {
    use windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    let mut b = [0u16; 256];
    let mut n = b.len() as u32;
    // SAFETY: the buffer and its length, the closing zero counted.
    (unsafe { GetApplicationUserModelId(h, &mut n, b.as_mut_ptr()) } == 0).then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]))
}

/// Each process's memory in the card now (`Local Usage`: `Dedicated Usage` counts what programs
/// share once for each, and came to 1,037 MiB with 568 in use).
fn held() -> HashMap<u32, u64> {
    use windows_sys::Win32::System::Performance::*;
    let mut out = HashMap::new();
    // SAFETY: the query is closed at the end; the array's items lie in the buffer sized for them.
    unsafe {
        let mut q = std::ptr::null_mut();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
            return out;
        }
        let mut c = std::ptr::null_mut();
        let path = wide("\\GPU Process Memory(*)\\Local Usage");
        if PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) == 0 && PdhCollectQueryData(q) == 0 {
            let (mut size, mut count) = (0, 0);
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut size, &mut count, std::ptr::null_mut()) == PDH_MORE_DATA {
                let mut b = vec![0u64; (size as usize).div_ceil(8)];
                let items = b.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                if PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut size, &mut count, items) == 0 {
                    for it in std::slice::from_raw_parts(items, count as usize) {
                        let len = (0..).take_while(|&i| *it.szName.add(i) != 0).count();
                        let name = String::from_utf16_lossy(std::slice::from_raw_parts(it.szName, len));
                        if let Some(pid) = name.strip_prefix("pid_").and_then(|n| n.split('_').next()?.parse::<u32>().ok()) {
                            *out.entry(pid).or_default() += it.FmtValue.Anonymous.largeValue.max(0) as u64;
                        }
                    }
                }
            }
        }
        PdhCloseQuery(q);
    }
    out
}

/// The programs holding video memory now, the largest first. Not Windows' own, this launcher or
/// the game.
pub fn list() -> Vec<Program> {
    let all = processes();
    let windows = format!("{}\\", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase());
    let ours = std::env::current_exe().ok().and_then(|p| Some(format!("{}\\", p.parent()?.display()).to_lowercase())).unwrap_or_default();
    let held = held();
    let mut by: HashMap<&str, Program> = HashMap::new();
    for &pid in all.keys() {
        let Some(root) = owner(pid, &all, &windows) else { continue };
        let path = &all[&root].path;
        if !ours.is_empty() && path.starts_with(&ours) {
            continue;
        }
        // (By its path: two programs may share a file name, as Claude's app and its terminal do.)
        let key = || path.rsplit('\\').next().unwrap_or_default().to_string();
        let p = by.entry(path).or_insert_with(|| Program { key: key(), bytes: 0, roots: Vec::new() });
        p.bytes += held.get(&pid).copied().unwrap_or(0);
        if !p.roots.contains(&root) {
            p.roots.push(root);
        }
    }
    let mut v: Vec<Program> = by.into_values().filter(|p| p.bytes >= WORTH).collect();
    v.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.key.cmp(&b.key)));
    v
}

/// The player's choice, in a file beside the settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub on: bool,
    /// The keys of the programs to close.
    pub keys: Vec<String>,
}

fn choice_file(settings: &Path) -> PathBuf {
    settings.with_file_name("close-programs.txt")
}

pub fn choice(settings: &Path) -> Choice {
    let t = std::fs::read_to_string(choice_file(settings)).unwrap_or_default();
    let keys = t.lines().filter_map(|l| l.strip_prefix("program=")).map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()).collect();
    Choice { on: t.lines().any(|l| l.trim() == "on=1"), keys }
}

pub fn set_choice(settings: &Path, c: &Choice) -> std::io::Result<()> {
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let programs: String = c.keys.iter().map(|k| format!("program={k}\n")).collect();
    std::fs::write(choice_file(settings), format!("# Programs closed while the game runs, written by the launcher\non={}\n{programs}", c.on as u32))
}

/// How to open a closed program again: its file and arguments, or a Store app's id.
#[derive(Clone, Debug, PartialEq)]
struct Closed {
    file: String,
    arguments: String,
}

/// The closed programs still to be opened again: kept in a file, so that a launcher closed or
/// ended during the game opens them at its next start.
fn closed_file(settings: &Path) -> PathBuf {
    settings.with_file_name("closed-programs.txt")
}

fn write_closed(settings: &Path, all: &[Closed]) -> std::io::Result<()> {
    let f = closed_file(settings);
    if all.is_empty() {
        return match std::fs::remove_file(f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    std::fs::write(f, all.iter().map(|c| format!("{}\t{}\n", c.file, c.arguments)).collect::<String>())
}

fn read_closed(settings: &Path) -> Vec<Closed> {
    let t = std::fs::read_to_string(closed_file(settings)).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once('\t')).map(|(f, a)| Closed { file: f.into(), arguments: a.into() }).collect()
}

/// Asks the programs in `keys` that are open to close, all at once, and waits for them (Windows
/// gives each some 30 s). The names of those that stayed open, and the bytes the others held.
pub fn close(settings: &Path, keys: &[String]) -> (Vec<String>, u64) {
    let chosen: Vec<Program> = list().into_iter().filter(|p| keys.contains(&p.key)).collect();
    let how: Vec<Option<Closed>> = chosen
        .iter()
        .map(|p| {
            opened(p.roots[0], |h| match store_id(h) {
                Some(id) => Some(Closed { file: format!("shell:AppsFolder\\{id}"), arguments: String::new() }),
                None => Some(Closed { file: path_of(h)?, arguments: arguments(h).filter(|a| !a.contains(['\n', '\r']))? }),
            })
            .flatten()
        })
        .collect();
    // (Kept before any closes. One that could not be opened again is left alone.)
    let mut back = read_closed(settings);
    back.extend(how.iter().flatten().cloned());
    if write_closed(settings, &back).is_err() {
        return (chosen.iter().map(|p| shown(&p.key)).collect(), 0);
    }
    let ended: Vec<bool> = std::thread::scope(|s| {
        let all: Vec<_> = chosen.iter().zip(&how).map(|(p, h)| s.spawn(move || h.is_some() && ask_to_close(&p.roots))).collect();
        all.into_iter().map(|t| t.join().unwrap_or(false)).collect()
    });
    let (mut stayed, mut bytes) = (Vec::new(), 0);
    for ((p, h), ended) in chosen.iter().zip(&how).zip(ended) {
        if ended {
            bytes += p.bytes;
        } else {
            stayed.push(shown(&p.key));
            back.retain(|b| Some(b) != h.as_ref());
        }
    }
    let _ = write_closed(settings, &back);
    (stayed, bytes)
}

/// Whether these processes ended when asked.
fn ask_to_close(pids: &[u32]) -> bool {
    use windows_sys::Win32::System::RestartManager::*;
    let id = |&pid: &u32| Some(RM_UNIQUE_PROCESS { dwProcessId: pid, ProcessStartTime: opened(pid, started)?? });
    let all: Vec<RM_UNIQUE_PROCESS> = pids.iter().filter_map(id).collect();
    // SAFETY: the key's buffer has the size asked for; the processes live through the calls. No
    // flag: a program that refuses stays open.
    unsafe {
        let (mut session, mut key) = (0, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return false;
        }
        let r = RmRegisterResources(session, 0, std::ptr::null(), all.len() as u32, all.as_ptr(), 0, std::ptr::null());
        let ended = r == 0 && RmShutdown(session, 0, None) == 0;
        RmEndSession(session);
        ended
    }
}

/// Whether any closed program waits to be opened again.
pub fn waiting(settings: &Path) -> bool {
    closed_file(settings).exists()
}

/// Opens again the programs `close` closed, minimized where they let it, except those the player
/// opened meanwhile. How many.
pub fn open_again(settings: &Path) -> usize {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWMINNOACTIVE;
    let back = read_closed(settings);
    let _ = write_closed(settings, &[]);
    let running: Vec<String> = processes().into_values().map(|p| p.path).collect();
    let mut n = 0;
    for c in back.iter().filter(|c| !running.contains(&c.file.to_lowercase())) {
        let folder = Path::new(&c.file).parent().filter(|p| p.is_absolute()).map(|p| wide(&p.display().to_string()));
        // SAFETY: strings closed by a zero that live through the call.
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), wide(&c.file).as_ptr(), wide(&c.arguments).as_ptr(), folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()), SW_SHOWMINNOACTIVE) };
        n += (r as isize > 32) as usize;
    }
    n
}

/// Whether the launcher runs as administrator: what it opened would too, so it closes nothing.
pub fn as_administrator() -> bool {
    // SAFETY: a question without arguments.
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("launcher-core-programs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("settings.txt")
    }

    #[test]
    fn nothing_is_closed_until_chosen() {
        let f = settings("choice");
        assert_eq!(choice(&f), Choice::default());
        let c = Choice { on: true, keys: vec!["firefox.exe".into(), "discord.exe".into()] };
        set_choice(&f, &c).unwrap();
        assert_eq!(choice(&f), c);
        set_choice(&f, &Choice { on: false, ..c.clone() }).unwrap();
        assert_eq!(choice(&f), Choice { on: false, ..c });
    }

    #[test]
    fn closed_programs_wait_for_the_next_start() {
        let f = settings("closed");
        assert!(!waiting(&f));
        let all = [Closed { file: r"C:\Programas\a b\x.exe".into(), arguments: "--start \"c d\"".into() }, Closed { file: r"shell:AppsFolder\App!Id".into(), arguments: String::new() }];
        write_closed(&f, &all).unwrap();
        assert!(waiting(&f));
        assert_eq!(read_closed(&f), all);
        write_closed(&f, &[]).unwrap();
        assert!(!waiting(&f));
        write_closed(&f, &[]).unwrap();
    }

    #[test]
    fn helpers_belong_to_their_program() {
        let p = |parent, path: &str| Process { parent, path: path.to_lowercase() };
        let all = HashMap::from([
            (1, p(0, r"C:\Windows\explorer.exe")),
            (2, p(1, r"C:\Program Files (x86)\Steam\steam.exe")),
            (3, p(2, r"C:\Program Files (x86)\Steam\bin\cef\steamwebhelper.exe")),
            (4, p(3, r"C:\Program Files (x86)\Steam\bin\cef\steamwebhelper.exe")),
            (5, p(2, r"C:\Windows\System32\conhost.exe")),
            (6, p(1, r"C:\Program Files (x86)\Microsoft\EdgeWebView\msedgewebview2.exe")),
            (7, p(2, r"D:\Juegos\otro.exe")),
            (8, p(99, r"C:\Program Files\Mozilla Firefox\firefox.exe")),
            (9, p(8, r"C:\Program Files\Mozilla Firefox\firefox.exe")),
            (10, p(1, "")),
            (11, p(12, r"C:\a\a.exe")),
            (12, p(11, r"C:\a\a.exe")),
        ]);
        let of = |pid| owner(pid, &all, r"c:\windows\");
        assert_eq!([of(2), of(3), of(4), of(5)], [Some(2); 4]);
        assert_eq!([of(1), of(6), of(10), of(11), of(77)], [None; 5]);
        assert_eq!([of(7), of(8), of(9)], [Some(7), Some(8), Some(8)]);
    }

    #[test]
    fn the_program_is_left_out_of_its_command_line() {
        assert_eq!(after_program(r#""C:\a b\x.exe" --y "z w""#), r#"--y "z w""#);
        assert_eq!(after_program(r"C:\x.exe -a"), "-a");
        assert_eq!(after_program(r#""C:\a b\x.exe""#), "");
        assert_eq!(after_program("x.exe"), "");
        assert_eq!(shown("firefox.exe"), "Firefox");
    }

    /// `cargo test ... -- --ignored`: this PC's programs; `DS_TEST_PROGRAM=<name.exe>`: that one
    /// closed and opened again.
    #[test]
    #[ignore]
    fn this_pc() {
        let t = std::time::Instant::now();
        for p in list() {
            println!("{:>6} MiB  {}  {:?}", p.bytes >> 20, p.key, p.roots);
        }
        println!("read in {:?}, as administrator: {}", t.elapsed(), as_administrator());
        let Ok(key) = std::env::var("DS_TEST_PROGRAM") else { return };
        let f = settings("this-pc");
        let t = std::time::Instant::now();
        let (stayed, bytes) = close(&f, &[key.clone()]);
        println!("closed in {:?}: {} MiB, stayed open {stayed:?}", t.elapsed(), bytes >> 20);
        std::thread::sleep(std::time::Duration::from_secs(3));
        println!("open after: {:?}, waiting {}", list().iter().find(|p| p.key == key), waiting(&f));
        println!("opened again: {}", open_again(&f));
    }
}
