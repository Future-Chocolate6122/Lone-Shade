//! The other programs' windows, minimized while the game runs so that it has the card's memory.
//!
//! A program that draws keeps its video memory, even behind a fullscreen game; minimized it stops,
//! and Windows moves its memory to the PC's as soon as the game asks for more. Firefox on a page
//! that never stops drawing, against 6,800 MiB asked for (2026-12-24): it kept 757 MiB in view or
//! covered, 40 minimized.

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A window minimized for the game, with its process (Windows gives a closed window's handle to
/// another one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Minimized {
    window: isize,
    process: u32,
}

fn process_of(w: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: the id to fill; no window gives 0.
    unsafe { GetWindowThreadProcessId(w, &mut pid) };
    pid
}

/// Whether a window is one a person would minimize: shown, on its own, with the button for it.
/// Not the desktop, the task bar, a tool's palette, or one Windows hides (a suspended Store app).
fn ordinary(w: HWND) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    // SAFETY: questions about a window that may be gone: they fail then.
    unsafe {
        let (style, ex) = (GetWindowLongW(w, GWL_STYLE) as u32, GetWindowLongW(w, GWL_EXSTYLE) as u32);
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        IsWindowVisible(w) != 0 && IsIconic(w) == 0 && GetWindow(w, GW_OWNER).is_null() && style & WS_MINIMIZEBOX != 0 && ex & WS_EX_TOOLWINDOW == 0 && cloaked == 0
    }
}

/// Minimizes every other program's windows, on every screen; the ones it did, the front one first.
pub fn minimize_others() -> Vec<Minimized> {
    unsafe extern "system" fn each(w: HWND, all: LPARAM) -> i32 {
        // SAFETY: `all` is the list below, alive through the enumeration.
        unsafe { (*(all as *mut Vec<HWND>)).push(w) };
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs within the call.
    unsafe { EnumWindows(Some(each), &raw mut all as LPARAM) };
    let me = std::process::id();
    let mut done = Vec::new();
    for w in all.into_iter().filter(|&w| process_of(w) != me && ordinary(w)) {
        // SAFETY: as in `ordinary`; asked without waiting for a program that does not answer.
        unsafe {
            done.push(Minimized { window: w as isize, process: process_of(w) });
            ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
        }
    }
    done
}

/// Puts back the windows still minimized as they were, maximized ones too, the back one first; how
/// many.
pub fn put_back(all: &[Minimized]) -> usize {
    let mut n = 0;
    for m in all.iter().rev() {
        let w = m.window as HWND;
        // SAFETY: a handle that is no window, or another program's by now, is left alone.
        unsafe {
            if process_of(w) == m.process && IsIconic(w) != 0 {
                n += (ShowWindowAsync(w, SW_SHOWNOACTIVATE) != 0) as usize;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_gone_is_left_alone() {
        assert_eq!(put_back(&[Minimized { window: 0, process: 1 }]), 0);
    }

    /// `--ignored`: this PC's windows minimized for three seconds and put back.
    #[test]
    #[ignore]
    fn this_pc() {
        let all = minimize_others();
        println!("{all:?}");
        std::thread::sleep(std::time::Duration::from_secs(3));
        println!("minimized: {}", all.iter().filter(|m| unsafe { IsIconic(m.window as HWND) } != 0).count());
        println!("put back: {}", put_back(&all));
        std::thread::sleep(std::time::Duration::from_secs(1));
        println!("maximized: {}", all.iter().filter(|m| unsafe { IsZoomed(m.window as HWND) } != 0).count());
    }
}
