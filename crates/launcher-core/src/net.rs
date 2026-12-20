//! HTTPS requests through Windows' WinHTTP (no library of our own), downloads that go on where
//! they stopped, and whether a folder takes new files.

use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use crate::shell::wide;
use windows_sys::Win32::Networking::WinHttp::*;

/// The answer's status, and for a range the first byte it holds.
pub struct Answer {
    pub status: u32,
    pub range_start: Option<u64>,
}

struct H(*mut core::ffi::c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn failed(what: &str) -> String {
    format!("{what} failed ({})", std::io::Error::last_os_error())
}

/// Whether `url` names this PC itself (tests only).
pub fn local(url: &str) -> bool {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")).unwrap_or("");
    let host = rest.split(['/', '?']).next().unwrap_or("");
    let host = host.rsplit_once(':').filter(|(h, p)| !h.is_empty() && p.chars().all(|c| c.is_ascii_digit())).map_or(host, |(h, _)| h);
    matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "[::1]")
}

/// GET `url` (https, or http to this PC's own address for tests), from byte `from` on (a
/// range) when not 0: its status code; its body goes to `sink` in pieces, with the answer.
pub fn get(url: &str, from: u64, accept: &str, sink: &mut dyn FnMut(&Answer, &[u8]) -> Result<(), String>) -> Result<u32, String> {
    let w = wide(url);
    let mut host = vec![0u16; 256];
    let mut path = vec![0u16; 4096];
    let mut extra = vec![0u16; 4096];
    let mut uc = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: host.as_mut_ptr(),
        dwHostNameLength: host.len() as u32,
        lpszUrlPath: path.as_mut_ptr(),
        dwUrlPathLength: path.len() as u32,
        lpszExtraInfo: extra.as_mut_ptr(),
        dwExtraInfoLength: extra.len() as u32,
        ..Default::default()
    };
    if unsafe { WinHttpCrackUrl(w.as_ptr(), 0, 0, &mut uc) } == 0 {
        return Err(format!("not an address: {url}"));
    }
    let host_s = String::from_utf16_lossy(&host[..uc.dwHostNameLength as usize]);
    let secure = uc.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
    let local = matches!(host_s.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]");
    if !secure && !(uc.nScheme == WINHTTP_INTERNET_SCHEME_HTTP && local) {
        return Err(format!("not a secure address: {url}"));
    }
    let mut object: Vec<u16> = path[..uc.dwUrlPathLength as usize].to_vec();
    object.extend_from_slice(&extra[..uc.dwExtraInfoLength as usize]);
    object.push(0);
    let host_w = wide(&host_s);
    unsafe {
        let agent = wide(&format!("Regaliant-launcher/{}", env!("CARGO_PKG_VERSION")));
        let s = H(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
        if s.0.is_null() {
            return Err(failed("WinHttpOpen"));
        }
        WinHttpSetTimeouts(s.0, 15_000, 15_000, 30_000, 60_000);
        let c = H(WinHttpConnect(s.0, host_w.as_ptr(), uc.nPort, 0));
        if c.0.is_null() {
            return Err(failed("connecting"));
        }
        let verb = wide("GET");
        let r = H(WinHttpOpenRequest(c.0, verb.as_ptr(), object.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }));
        if r.0.is_null() {
            return Err(failed("the request"));
        }
        if !secure {
            // (A test server's answer is not followed anywhere else.)
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            WinHttpSetOption(r.0, WINHTTP_OPTION_REDIRECT_POLICY, &never as *const u32 as *const _, 4);
        }
        let mut headers = format!("Accept: {accept}\r\n");
        if from > 0 {
            headers += &format!("Range: bytes={from}-\r\n");
        }
        let hw = wide(&headers);
        WinHttpAddRequestHeaders(r.0, hw.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD);
        if WinHttpSendRequest(r.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 {
            return Err(failed("sending the request"));
        }
        if WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 {
            return Err(failed("the answer"));
        }
        let mut status = 0u32;
        let mut len = 4u32;
        if WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut status as *mut u32 as *mut _, &mut len, std::ptr::null_mut()) == 0 {
            return Err(failed("the answer's status"));
        }
        let mut range_start = None;
        if status == 206 {
            let mut buf = vec![0u16; 128];
            let mut len = (buf.len() * 2) as u32;
            if WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CONTENT_RANGE, std::ptr::null(), buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut()) != 0 {
                range_start = content_range_start(&String::from_utf16_lossy(&buf[..(len / 2) as usize]));
            }
        }
        let answer = Answer { status, range_start };
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let mut n = 0u32;
            if WinHttpReadData(r.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut n) == 0 {
                return Err(failed("reading the answer"));
            }
            if n == 0 {
                break;
            }
            sink(&answer, &buf[..n as usize])?;
        }
        Ok(status)
    }
}

/// The first byte of a `Content-Range: bytes <first>-<last>/<size>` header.
pub fn content_range_start(v: &str) -> Option<u64> {
    v.trim().strip_prefix("bytes ")?.split('-').next()?.trim().parse().ok()
}

/// Downloads `url` (`size` bytes) into `part`, going on from what an earlier try left there when
/// the server sends that range (and starting again when it sends the whole).
pub fn download(url: &str, part: &Path, size: u64, done: &AtomicU64) -> Result<(), String> {
    let io = |e: std::io::Error| format!("the download: {e}");
    for _ in 0..2 {
        let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(part).map_err(io)?;
        let mut have = f.seek(SeekFrom::End(0)).map_err(io)?;
        if have >= size {
            f.set_len(0).map_err(io)?;
            have = f.seek(SeekFrom::Start(0)).map_err(io)?;
        }
        let from = have;
        let mut first = true;
        let status = get(url, from, "application/octet-stream", &mut |a, b| {
            if first {
                first = false;
                if a.status == 200 && have > 0 {
                    f.set_len(0).map_err(io)?;
                    have = f.seek(SeekFrom::Start(0)).map_err(io)?;
                }
                if a.status == 206 && a.range_start != Some(from) {
                    return Err(format!("the server sent another part of the file ({:?} for {from})", a.range_start));
                }
            }
            if a.status != 200 && a.status != 206 {
                return Ok(());
            }
            have += b.len() as u64;
            if have > size {
                return Err("the download is larger than announced".into());
            }
            f.write_all(b).map_err(io)?;
            done.store(have, Relaxed);
            Ok(())
        })?;
        f.sync_all().map_err(io)?;
        drop(f);
        match status {
            200 | 206 if have == size => return Ok(()),
            200 | 206 => return Err(format!("the download stopped at {} of {} MB", have >> 20, size >> 20)),
            // (What is there no longer fits the file on the server: once more from the start.)
            416 => {
                let _ = std::fs::remove_file(part);
            }
            s => return Err(format!("the download answered {s}")),
        }
    }
    Err("the download could not be resumed".into())
}

/// Whether Windows lets the launcher change `dir`: a folder made there and removed again. Not
/// under Program Files' permissions or Controlled folder access (`update`, and the DLSS download
/// into the upscalers folder, `dlss::start`).
pub fn writable(dir: &Path) -> std::io::Result<()> {
    // (A probe folder an earlier launcher could not remove, an antivirus holding it, is removed
    // first and its name not taken again: one left in the way read as a refusal, the review of
    // 2026-12-12. Uninstall removes any left, `own_files`.)
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(PROBE) {
            let _ = std::fs::remove_dir(e.path());
        }
    }
    let mut taken = None;
    for k in 0..4 {
        let probe = dir.join(format!("{PROBE}{}-{k}", std::process::id()));
        match std::fs::create_dir(&probe) {
            Ok(()) => {
                let _ = std::fs::remove_dir(&probe);
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => taken = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(taken.unwrap_or_else(|| std::io::Error::other("no probe name free")))
}

/// The names of `writable`'s probe folders.
pub const PROBE: &str = ".regaliant-write-check-";
