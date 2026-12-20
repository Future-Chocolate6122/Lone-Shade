//! Windows' shell for the launchers: text for its functions, the folder and file pickers,
//! Explorer and the browser.

use std::path::PathBuf;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(b: &[u16]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

/// A folder picker (the shell's file dialog in folder mode).
pub fn pick_folder(parent: HWND, title: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = d.GetOptions().ok()?;
        d.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let t = wide(title);
        let _ = d.SetTitle(windows::core::PCWSTR(t.as_ptr()));
        d.Show(Some(windows::Win32::Foundation::HWND(parent as _))).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// A file picker (the shell's file dialog) for `kind` files matching `spec` (e.g. "*.zar"); with
/// `save`, a save dialog starting in that folder with that file name.
pub fn pick_file(parent: HWND, title: &str, kind: &str, spec: &str, save: Option<(&std::path::Path, &str)>) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
    use windows::core::{Interface, PCWSTR};
    unsafe {
        let d: IFileDialog = match save {
            Some(_) => CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?.cast().ok()?,
            None => CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?.cast().ok()?,
        };
        let opts = d.GetOptions().ok()?;
        d.SetOptions(opts | FOS_FORCEFILESYSTEM | if save.is_some() { FOS_OVERWRITEPROMPT } else { FOS_FILEMUSTEXIST }).ok()?;
        let (t, k, s, ext) = (wide(title), wide(kind), wide(spec), wide(spec.trim_start_matches("*.")));
        let _ = d.SetTitle(PCWSTR(t.as_ptr()));
        let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(k.as_ptr()), pszSpec: PCWSTR(s.as_ptr()) }]);
        let _ = d.SetDefaultExtension(PCWSTR(ext.as_ptr()));
        if let Some((folder, name)) = save {
            let (f, n) = (wide(&folder.display().to_string()), wide(name));
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(f.as_ptr()), None) {
                let _ = d.SetFolder(&item);
            }
            let _ = d.SetFileName(PCWSTR(n.as_ptr()));
        }
        d.Show(Some(windows::Win32::Foundation::HWND(parent as _))).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Opens a folder (made first when missing) with Explorer.
pub fn open_path(p: &std::path::Path) {
    let _ = std::fs::create_dir_all(p);
    let (op, f) = (wide("open"), wide(&p.display().to_string()));
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// Opens Explorer at the folder holding `item`, with `item` selected.
pub fn select_path(item: &std::path::Path) {
    let (op, exe, args) = (wide("open"), wide("explorer.exe"), wide(&format!("/select,\"{}\"", item.display())));
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), exe.as_ptr(), args.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// Opens a web address in the default browser.
pub fn open_url(u: &str) {
    let (op, f) = (wide("open"), wide(u));
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// A path for one line of a page (its middle left out when long).
pub fn short(p: &std::path::Path, max: usize) -> String {
    let s = p.display().to_string();
    let c: Vec<char> = s.chars().collect();
    if c.len() <= max {
        return s;
    }
    let head = max / 3;
    let tail = max - head - 3;
    format!("{}...{}", c[..head].iter().collect::<String>(), c[c.len() - tail..].iter().collect::<String>())
}
