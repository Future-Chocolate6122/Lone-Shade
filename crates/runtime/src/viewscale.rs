//! The detail of far objects (`tune far_lines`, `far_parts`).
//!
//! The title works out, once a frame, the pixels a unit of size takes on a screen of 1080 lines
//! (eboot+0xa11aae, `r_forceViewportHeightForPixelSizeCalc`; the result at +0x14 of the frame's
//! view parameters). Each of its views reads it when it chooses its objects' level of detail and
//! leaves out those too small to see: the camera's and the shadows' alike. With fewer lines the
//! console variable makes far objects simpler or leaves them out, but at 780 a dark room of 1-1
//! was lit as by day: the camera's culling on the CPU does it (alone it does, the shadows' parts
//! do not); what it leaves out there is not known.
//!
//! Here the views read the scale from a block of the port's own, at `far_lines` of 1080, only
//! where `far_parts` says (a bit each, by who reads it). The camera's constants alone, what the
//! GPU's culling works with, give four fifths of the gain and leave the light as it is
//! (docs/perf/resultados.md, 2026-12-19).

use std::sync::atomic::{AtomicU32, Ordering};

/// The camera's culling on the CPU.
pub const CAMERA_CPU: u64 = 1;
/// The camera's constants (the GPU's culling and the shaders read them).
pub const CAMERA_CONSTANTS: u64 = 2;
/// The culling of the other views on the CPU (jobs: the shadows of the sun and of the lights).
pub const JOBS_CPU: u64 = 4;
/// The constants of the sun's cascades and of the lights' shadows.
pub const CASCADE_CONSTANTS: u64 = 8;
pub const LIGHT_CONSTANTS: u64 = 16;
pub const ANY_OTHER: u64 = 32;

/// The title's lines.
const LINES: u64 = 1080;
/// Where the scale is in the view's parameters.
const SCALE: u64 = 0x14;

/// What the views read in place of the title's parameters: only the scale is read from it.
static SCALED: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];

/// The return addresses (module-relative) that tell the readers apart.
fn part(cpu: bool, caller: u64, callers_caller: u64) -> u64 {
    match (cpu, caller, callers_caller) {
        (true, _, 0xa0de14 | 0xa0e078) => CAMERA_CPU,
        (true, _, _) => JOBS_CPU,
        (false, 0xa12f03, _) => CASCADE_CONSTANTS,
        (false, 0xa13ea8, _) => LIGHT_CONSTANTS,
        (false, 0xa0e50f | 0xa0e491 | 0xa0eee9 | 0xa16119 | 0xa14ede | 0xa17f8e | 0xa17fb6 | 0xaad8f4 | 0xa18104, _) => CAMERA_CONSTANTS,
        _ => ANY_OTHER,
    }
}

/// Points register `reg`, the view's parameters, at the scaled block for the wanted parts.
fn scale(regs: *const u64, reg: usize, of: impl Fn(u64) -> u64) {
    let lines = crate::gpu::tune::far_lines();
    if lines >= LINES || lines == 0 {
        return;
    }
    unsafe {
        if crate::gpu::tune::far_parts() & of(*regs.add(5)) == 0 {
            return;
        }
        let s = ((*regs.add(reg) + SCALE) as *const f32).read_volatile() * (lines as f32 / LINES as f32);
        SCALED[SCALE as usize / 4].store(s.to_bits(), Ordering::Relaxed);
        *(regs as *mut u64).add(reg) = SCALED.as_ptr() as u64;
    }
}

/// The callers of the function whose frame is at `rbp` and of that one.
fn callers(rbp: u64) -> (u64, u64) {
    let base = crate::pcsettings::convar::base();
    unsafe {
        let up = *(rbp as *const u64);
        ((*((rbp + 8) as *const u64)).wrapping_sub(base), (*((up + 8) as *const u64)).wrapping_sub(base))
    }
}

/// eboot+0xaaec0c, a view's culling on the CPU: rdx the view's parameters, read here alone.
pub extern "sysv64" fn cull_hook(regs: *const u64, _arg: u32) {
    scale(regs, 2, |rbp| {
        let (a, b) = callers(rbp);
        part(true, a, b)
    });
}

/// eboot+0xab4760, the camera's other culling on the CPU: rax the same.
pub extern "sysv64" fn camera_hook(regs: *const u64, _arg: u32) {
    scale(regs, 0, |_| CAMERA_CPU);
}

/// eboot+0xa03d0e, a view's constants made: rax the same.
pub extern "sysv64" fn constants_hook(regs: *const u64, _arg: u32) {
    scale(regs, 0, |rbp| {
        let (a, b) = callers(rbp);
        part(false, a, b)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts() {
        assert_eq!(part(true, 0xab3323, 0xa0de14), CAMERA_CPU);
        assert_eq!(part(true, 0xab3323, 0x83c463), JOBS_CPU);
        assert_eq!(part(false, 0xa12f03, 0x83c463), CASCADE_CONSTANTS);
        assert_eq!(part(false, 0xa13ea8, 0xa136f5), LIGHT_CONSTANTS);
        assert_eq!(part(false, 0xa14ede, 0x83c47e), CAMERA_CONSTANTS);
        assert_eq!(part(false, 0x1234, 0), ANY_OTHER);
    }

    #[test]
    fn title_scale_untouched_outside_the_wanted_parts() {
        let params = [0f32, 0.0, 0.0, 0.0, 1.5, 2000.0];
        let regs = [params.as_ptr() as u64; 16];
        scale(regs.as_ptr(), 2, |_| 0);
        assert_eq!(regs[2], params.as_ptr() as u64);
    }
}
