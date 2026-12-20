//! Small Win32 helpers: controls laid out in DPI-independent units, text, check boxes, list
//! views, a progress bar, folder pickers, message boxes.

pub use launcher_core::shell::{from_wide, open_path, open_url, pick_file, pick_folder, select_path, short, wide};
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, HFONT, LOGFONTW};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The layout scale: device pixels per 1/96 inch.
#[derive(Clone, Copy)]
pub struct Scale(pub u32);

impl Scale {
    pub fn px(self, v: i32) -> i32 {
        (v as i64 * self.0 as i64 / 96) as i32
    }
}

/// The message font at a DPI (normal, and bold when `bold`).
pub unsafe fn message_font(dpi: u32, bold: bool, size_pct: i32) -> HFONT {
    let mut ncm: NONCLIENTMETRICSW = unsafe { std::mem::zeroed() };
    ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
    unsafe { SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0, dpi) };
    let mut lf: LOGFONTW = ncm.lfMessageFont;
    lf.lfHeight = lf.lfHeight * size_pct / 100;
    if bold {
        lf.lfWeight = 600;
    }
    unsafe { CreateFontIndirectW(&lf) }
}

pub struct Builder {
    pub parent: HWND,
    pub scale: Scale,
    pub font: windows_sys::Win32::Graphics::Gdi::HFONT,
}

impl Builder {
    /// A child control at (x, y, w, h) in 1/96-inch units.
    pub unsafe fn add(&self, class: &str, text: &str, style: u32, ex: u32, r: (i32, i32, i32, i32), id: i32) -> HWND {
        let s = self.scale;
        let c = wide(class);
        let t = wide(text);
        let h = unsafe {
            CreateWindowExW(ex, c.as_ptr(), t.as_ptr(), WS_CHILD | WS_VISIBLE | style, s.px(r.0), s.px(r.1), s.px(r.2), s.px(r.3), self.parent, id as isize as _, std::ptr::null_mut(), std::ptr::null())
        };
        unsafe { SendMessageW(h, WM_SETFONT, self.font as WPARAM, 1) };
        h
    }

    pub unsafe fn label(&self, text: &str, r: (i32, i32, i32, i32), id: i32) -> HWND {
        unsafe { self.add("STATIC", text, 0x80 /* SS_NOPREFIX */, 0, r, id) }
    }

    pub unsafe fn button(&self, text: &str, r: (i32, i32, i32, i32), id: i32) -> HWND {
        unsafe { self.add("BUTTON", text, WS_TABSTOP | BS_PUSHBUTTON as u32, 0, r, id) }
    }

    pub unsafe fn check(&self, text: &str, r: (i32, i32, i32, i32), id: i32) -> HWND {
        unsafe { self.add("BUTTON", text, WS_TABSTOP | BS_AUTOCHECKBOX as u32 | BS_MULTILINE as u32, 0, r, id) }
    }

    pub unsafe fn group(&self, text: &str, r: (i32, i32, i32, i32)) -> HWND {
        unsafe { self.add("BUTTON", text, BS_GROUPBOX as u32, 0, r, -1) }
    }

    pub unsafe fn edit(&self, text: &str, r: (i32, i32, i32, i32), id: i32) -> HWND {
        unsafe { self.add("EDIT", text, WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, r, id) }
    }

    /// A read-only text field (selectable, copyable).
    pub unsafe fn field(&self, text: &str, r: (i32, i32, i32, i32), id: i32) -> HWND {
        unsafe { self.add("EDIT", text, WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_READONLY as u32, WS_EX_CLIENTEDGE, r, id) }
    }

    pub unsafe fn progress(&self, r: (i32, i32, i32, i32), id: i32) -> HWND {
        let h = unsafe { self.add("msctls_progress32", "", 0, 0, r, id) };
        unsafe { SendMessageW(h, PBM_SETRANGE32, 0, 1000) };
        h
    }
}

pub unsafe fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    unsafe { SetWindowTextW(h, w.as_ptr()) };
}

pub unsafe fn get_text(h: HWND) -> String {
    let n = unsafe { GetWindowTextLengthW(h) }.max(0) as usize;
    let mut b = vec![0u16; n + 1];
    unsafe { GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32) };
    from_wide(&b)
}

pub unsafe fn set_check(h: HWND, on: bool) {
    unsafe { SendMessageW(h, BM_SETCHECK, on as WPARAM, 0) };
}

pub unsafe fn checked(h: HWND) -> bool {
    unsafe { SendMessageW(h, BM_GETCHECK, 0, 0) == 1 }
}

pub unsafe fn enable(h: HWND, on: bool) {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h, on as i32) };
}

pub unsafe fn show(h: HWND, on: bool) {
    unsafe { ShowWindow(h, if on { SW_SHOW } else { SW_HIDE }) };
}

/// Repaints a window and all its controls now. The main window does not clip its children, so
/// an erase of part of it can leave controls there unpainted (the Game page's lower half was
/// blank in a first start, 2026-11-11).
pub unsafe fn redraw(h: HWND) {
    use windows_sys::Win32::Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW};
    unsafe { RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW) };
}

/// The progress bar at `permille` (0-1000).
pub unsafe fn set_progress(h: HWND, permille: u32) {
    unsafe { SendMessageW(h, PBM_SETPOS, permille.min(1000) as WPARAM, 0) };
}

pub unsafe fn message(parent: HWND, text: &str, title: &str, flags: MESSAGEBOX_STYLE) -> i32 {
    let (t, m) = (wide(title), wide(text));
    unsafe { MessageBoxW(parent, m.as_ptr(), t.as_ptr(), flags) }
}

/// A report-style list view with columns (title, width).
pub unsafe fn list_view(b: &Builder, r: (i32, i32, i32, i32), id: i32, cols: &[(&str, i32)]) -> HWND {
    let h = unsafe { b.add("SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, WS_EX_CLIENTEDGE, r, id) };
    unsafe {
        SendMessageW(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as LPARAM);
        for (i, (t, w)) in cols.iter().enumerate() {
            let mut tw = wide(t);
            let col = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH | LVCF_SUBITEM, cx: b.scale.px(*w), pszText: tw.as_mut_ptr(), iSubItem: i as i32, ..Default::default() };
            SendMessageW(h, LVM_INSERTCOLUMNW, i, &col as *const _ as LPARAM);
        }
    }
    h
}

pub unsafe fn lv_clear(h: HWND) {
    unsafe { SendMessageW(h, LVM_DELETEALLITEMS, 0, 0) };
}

pub unsafe fn lv_add(h: HWND, cells: &[String]) {
    let n = unsafe { SendMessageW(h, LVM_GETITEMCOUNT, 0, 0) } as i32;
    for (c, text) in cells.iter().enumerate() {
        let mut w = wide(text);
        let mut it: LVITEMW = unsafe { std::mem::zeroed() };
        it.mask = LVIF_TEXT;
        it.iItem = n;
        it.iSubItem = c as i32;
        it.pszText = w.as_mut_ptr();
        unsafe {
            if c == 0 {
                SendMessageW(h, LVM_INSERTITEMW, 0, &it as *const _ as LPARAM);
            } else {
                SendMessageW(h, LVM_SETITEMTEXTW, n as WPARAM, &it as *const _ as LPARAM);
            }
        }
    }
}

pub unsafe fn lv_selected(h: HWND) -> Option<usize> {
    let r = unsafe { SendMessageW(h, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as LPARAM) };
    (r >= 0).then_some(r as usize)
}
