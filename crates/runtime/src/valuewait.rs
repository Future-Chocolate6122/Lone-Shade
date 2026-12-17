//! `DS_VALUE_WAIT=1` (diagnosis): the title's waits on a value in memory (PPSA01341 01.007.000).
//! BPE waits for `*addr <op> value` (a signed 64-bit compare; op 0 =, 1 <=, 2 <, 3 >=, 4 >) in one
//! function (eboot+0x8351b0): a job on a fiber is parked with its condition, which the workers'
//! takes test again until it holds; another thread spins. A hook after its prologue (`titlefix`)
//! records each wait whose condition does not hold yet, a hook at its return ends it (the job
//! runs on); between them the checks after the GPU's labels land (`cp::native_guest_write`) and at
//! every wait's start find when the condition first held and whether a label written over its
//! address made it hold. Control command `valuewaits`: by caller, how many waits, how long, how
//! long from holding to the job running on, and the addresses. `DS_VALUE_WAIT=2` also logs each
//! wait longer than 2 ms.

use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The level (`DS_VALUE_WAIT`: 0 off, 1 census, 2 census and the long waits one by one).
pub fn level() -> u32 {
    static L: OnceLock<u32> = OnceLock::new();
    *L.get_or_init(|| std::env::var("DS_VALUE_WAIT").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0))
}

const EBOOT: u64 = 0x8_0000_0000;

struct Pending {
    addr: u64,
    value: i64,
    op: u32,
    caller: u64,
    start: Instant,
    /// When the condition was first seen to hold, and whether at a label over its address.
    held: Option<(Instant, bool)>,
}

#[derive(Default)]
struct Stat {
    calls: u64,
    /// Waits that did not hold at their start, of them those ended (their return seen), those
    /// that held at a label over their address, the ended waits' time (ns, all and the longest)
    /// and their time from the condition holding to the return (ns).
    unmet: u64,
    ended: u64,
    by_label: u64,
    ns: u64,
    max_ns: u64,
    after_ns: u64,
    after_n: u64,
    addrs: HashMap<u64, u64>,
}

static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());
static N_OPEN: AtomicUsize = AtomicUsize::new(0);
static STATS: Mutex<Option<HashMap<u64, Stat>>> = Mutex::new(None);

fn holds(cur: i64, op: u32, value: i64) -> bool {
    match op {
        0 => cur == value,
        1 => cur <= value,
        2 => cur < value,
        3 => cur >= value,
        4 => cur > value,
        _ => false,
    }
}

fn read(addr: u64) -> i64 {
    unsafe { std::ptr::read_volatile(addr as *const i64) }
}

fn op_name(op: u32) -> &'static str {
    ["==", "<=", "<", ">=", ">"].get(op as usize).copied().unwrap_or("?")
}

/// The hook at eboot+0x8351c3 (`mov r12,rdi; mov r15,rsi`, after the prologue): rsi the address,
/// rdx the value, ecx the compare, rbp the frame (its return address at rbp+8).
pub extern "sysv64" fn wait_hook(regs: *const u64, _: u32) {
    if level() == 0 {
        return;
    }
    let r = unsafe { std::slice::from_raw_parts(regs, 16) };
    let (addr, value, op) = (r[6], r[2] as i64, r[1] as u32);
    let caller = unsafe { ((r[5] + 8) as *const u64).read() }.wrapping_sub(EBOOT);
    let met = holds(read(addr), op, value);
    {
        let mut g = STATS.lock();
        let s = g.get_or_insert_with(HashMap::new).entry(caller).or_default();
        s.calls += 1;
        *s.addrs.entry(addr).or_default() += 1;
        s.unmet += !met as u64;
    }
    check(None);
    if !met {
        let mut p = PENDING.lock();
        if p.len() >= 512 {
            p.remove(0);
        }
        p.push(Pending { addr, value, op, caller, start: Instant::now(), held: None });
        N_OPEN.fetch_add(1, Ordering::Relaxed);
    }
}

/// The hook at the return (eboot+0x8351e1, `add rsp,8; pop rbx`): r15 the address, r14 the value,
/// ebx the compare. The oldest open wait on the same condition ends.
pub extern "sysv64" fn end_hook(regs: *const u64, _: u32) {
    if level() == 0 {
        return;
    }
    let r = unsafe { std::slice::from_raw_parts(regs, 16) };
    let (addr, value, op) = (r[15], r[14] as i64, r[3] as u32);
    let now = Instant::now();
    let w = {
        let mut p = PENDING.lock();
        match p.iter().position(|w| w.addr == addr && w.value == value && w.op == op) {
            Some(i) => p.remove(i),
            None => return,
        }
    };
    if w.held.is_none() {
        N_OPEN.fetch_sub(1, Ordering::Relaxed);
    }
    let ns = now.duration_since(w.start).as_nanos() as u64;
    let mut g = STATS.lock();
    let s = g.get_or_insert_with(HashMap::new).entry(w.caller).or_default();
    s.ended += 1;
    s.ns += ns;
    s.max_ns = s.max_ns.max(ns);
    if let Some((t, by_label)) = w.held {
        s.by_label += by_label as u64;
        s.after_ns += now.duration_since(t).as_nanos() as u64;
        s.after_n += 1;
    }
    // (Within a submit timeline, `native timeline`: every wait over 0.5 ms, at its end on the log's
    // clock, to set against the title's stops.)
    if crate::native_rt::shadow::TIMELINE_ON.load(Ordering::Relaxed) && ns > 500_000 {
        crate::info!(
            "value wait ended: eboot+{:#x} on {addr:#x} {} {value:#x} after {:.3} ms; held {:.3} ms before{}",
            w.caller,
            op_name(op),
            ns as f64 / 1e6,
            w.held.map_or(-1.0, |(t, _)| now.duration_since(t).as_secs_f64() * 1e3),
            if w.held.is_some_and(|h| h.1) { " at a label" } else { "" }
        );
    } else if level() >= 2 && ns > 2_000_000 {
        crate::info!(
            "value wait: eboot+{:#x} on {addr:#x} {} {value:#x} for {:.2} ms{}",
            w.caller,
            op_name(op),
            ns as f64 / 1e6,
            match w.held {
                Some((t, true)) => format!(", {:.3} ms after a label the GPU wrote over it", now.duration_since(t).as_secs_f64() * 1e3),
                Some((t, false)) => format!(", {:.3} ms after it held (no label over it)", now.duration_since(t).as_secs_f64() * 1e3),
                None => String::new(),
            }
        );
    }
}

/// The open waits whose condition holds now are marked; `label`: the range a label was just
/// written over.
fn check(label: Option<(u64, u64)>) {
    if N_OPEN.load(Ordering::Relaxed) == 0 {
        return;
    }
    let now = Instant::now();
    let mut p = PENDING.lock();
    for w in p.iter_mut().filter(|w| w.held.is_none()) {
        if holds(read(w.addr), w.op, w.value) {
            let by_label = label.is_some_and(|(a, len)| w.addr < a + len && w.addr + 8 > a);
            w.held = Some((now, by_label));
            N_OPEN.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// A label the GPU wrote over guest [a, a+len) (`cp::native_guest_write`).
pub fn written(a: u64, len: u64) {
    if level() != 0 {
        check(Some((a, len)));
    }
}

/// The census since the last report, the longest total wait first.
pub fn report() -> String {
    let m = STATS.lock().take().unwrap_or_default();
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.ns.cmp(&a.1.ns).then(b.1.unmet.cmp(&a.1.unmet)));
    let mut s = String::from("    value waits by caller (`DS_VALUE_WAIT`):\n");
    for (caller, st) in v.into_iter().take(30) {
        let mut addrs: Vec<_> = st.addrs.into_iter().collect();
        addrs.sort_by(|a, b| b.1.cmp(&a.1));
        s.push_str(&format!(
            "      eboot+{caller:#x}: {} calls, {} not held at the start, {} ended ({} held at a label over them): {:.2} ms each, longest {:.2} ms, {:.3} ms from holding to running on; addresses {}: {}\n",
            st.calls,
            st.unmet,
            st.ended,
            st.by_label,
            st.ns as f64 / 1e6 / st.ended.max(1) as f64,
            st.max_ns as f64 / 1e6,
            st.after_ns as f64 / 1e6 / st.after_n.max(1) as f64,
            addrs.len(),
            addrs.iter().take(4).map(|(a, n)| format!("{a:#x} x{n}")).collect::<Vec<_>>().join(", "),
        ));
    }
    s
}
