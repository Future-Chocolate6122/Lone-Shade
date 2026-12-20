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

/// `pick_folder` from a thread that has no window (it starts COM for itself).
pub fn pick_folder_apart(parent: HWND, title: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let p = pick_folder(parent, title);
        if com.is_ok() {
            CoUninitialize();
        }
        p
    }
}

/// Minimizes the window (the game starts).
pub fn minimize(window: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_MINIMIZE, ShowWindow};
    unsafe { ShowWindow(window, SW_MINIMIZE) };
}

/// Shows the window again if it was minimized, in front.
pub fn bring_back(window: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window);
    }
}

/// A window titled `title`, if there is one.
pub fn find_window(title: &str) -> Option<HWND> {
    let w = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(std::ptr::null(), wide(title).as_ptr()) };
    (!w.is_null()).then_some(w)
}

/// An error box, for a program that has no window yet.
pub fn error_box(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), MB_ICONERROR) };
}

/// Whether this is the first program to take `name` in this Windows session; it holds it until
/// it ends.
pub fn first_instance(name: &str) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, wide(&format!("Local\\{name}")).as_ptr()) };
    h.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
}

/// Gives the window the program's own icon (its resource 1, `icon_res.rs`): for the title bar and
/// for the taskbar, each from the picture drawn for its size.
pub fn own_icon(window: HWND) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LoadImageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON};
    for (which, side) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        unsafe {
            let px = GetSystemMetrics(side);
            let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON, px, px, 0);
            if !icon.is_null() {
                SendMessageW(window, WM_SETICON, which as usize, icon as isize);
            }
        }
    }
}
