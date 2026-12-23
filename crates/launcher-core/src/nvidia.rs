//! NVIDIA's DLSS files: which are missing from the upscalers folder, and their download from
//! NVIDIA's own repositories once the player accepts NVIDIA's licenses. They are never part of the
//! port's package. Each download must be exactly that file (its size and SHA-256).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// DLSS's file's name in the upscalers folder.
pub const FILE: &str = "nvngx_dlss.dll";
/// Whether frame generation's files are offered: since 0.2.0, whose native renderer has DLSS's
/// frame generation (0.1.10 left it out: the user's word of 2026-12-02).
pub const FG_OFFERED: bool = true;
/// Frame generation's.
pub const FG_FILE: &str = "nvngx_dlssg.dll";
/// Reflex's Vulkan library, which frame generation needs (Streamline's sl.reflex loads it).
pub const REFLEX_FILE: &str = "NvLowLatencyVk.dll";

/// One of NVIDIA's files: its name, its place in NVIDIA's repository on GitHub, its size, SHA-256
/// and license.
pub struct NvFile {
    pub name: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub license: &'static str,
}

const FILES: [NvFile; 3] = [
    NvFile {
        name: FILE,
        url: "https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlss.dll",
        size: 58_956_912,
        sha256: "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
        license: LICENSE,
    },
    NvFile {
        name: FG_FILE,
        url: "https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssg.dll",
        size: 7_506_544,
        sha256: "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
        license: LICENSE,
    },
    NvFile {
        // (Streamline's repository keeps it in Git LFS: GitHub's media host serves the file
        // itself, its pointer at the tag names this SHA-256 and size.)
        name: REFLEX_FILE,
        url: "https://media.githubusercontent.com/media/NVIDIA-RTX/Streamline/v2.14.16/external/reflex-sdk-vk/lib/NvLowLatencyVk.dll",
        size: 57_840,
        sha256: "2a77dc3e1c724b7eea5755be0ae7423752e79a2459fae72181a9f00e3507e5d6",
        license: REFLEX_LICENSE,
    },
];

/// NVIDIA's license for DLSS's files (shown before the download and on the page's button).
pub const LICENSE: &str = "https://github.com/NVIDIA/DLSS/blob/v310.9.16/LICENSE.txt";
/// NVIDIA's license for Reflex's library (shown before its download).
pub const REFLEX_LICENSE: &str = "https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.16/external/reflex-sdk-vk/reflex.license.txt";

/// What NVIDIA's files are wanted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Dlss,
    /// DLSS, its frame generation and Reflex, which that needs.
    FrameGeneration,
}

/// NVIDIA's files for `want` not in the upscalers folder.
pub fn missing(dir: &Path, want: Want) -> Vec<&'static NvFile> {
    FILES.iter().filter(|f| (want == Want::FrameGeneration || f.name == FILE) && !dir.join(f.name).is_file()).collect()
}

/// Whether `p` is `f` as NVIDIA released it.
fn whole(p: &Path, f: &NvFile) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.len() == f.size) && dsconfig::sha::file_sha256(p).is_ok_and(|s| s.eq_ignore_ascii_case(f.sha256))
}

/// Copies `from` beside `to` first, then names it: never a part of a file under its name.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let part = to.with_extension("copy");
    std::fs::copy(from, &part).and_then(|_| std::fs::rename(&part, to)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// NVIDIA's files kept in `shared` too, beside the player's settings, so that another version's
/// folder has them without another download: those `dir` (its upscalers folder) lacks are copied
/// from there, those only `dir` has are copied there. Only NVIDIA's own, whole; a file the player
/// put in `dir` is never replaced. How many were copied into `dir`.
pub fn share(dir: &Path, shared: &Path) -> usize {
    share_files(&FILES, dir, shared)
}

fn share_files(files: &[NvFile], dir: &Path, shared: &Path) -> usize {
    let mut n = 0;
    for f in files {
        let (here, there) = (dir.join(f.name), shared.join(f.name));
        if !here.exists() {
            n += (dir.is_dir() && whole(&there, f) && copy(&there, &here).is_ok()) as usize;
        } else if !there.exists() && whole(&here, f) {
            let _ = std::fs::create_dir_all(shared).and_then(|_| copy(&here, &there));
        }
    }
    n
}

/// The missing files' downloads into `dir` (each resumed where an earlier try stopped), checked,
/// then named; `done` counts the bytes of all of them.
pub fn fetch(dir: &Path, want: Want, done: &AtomicU64) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("the upscalers folder: {e}"))?;
    let mut before = 0u64;
    for f in missing(dir, want) {
        let part: PathBuf = dir.join(format!("{}.part", f.name));
        let this = AtomicU64::new(0);
        let r = std::thread::scope(|s| {
            let watch = s.spawn(|| {
                // (The whole download's count for the page: the files before this one and this one's.)
                while done.load(Relaxed) != u64::MAX {
                    done.store(before + this.load(Relaxed), Relaxed);
                    if this.load(Relaxed) >= f.size {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            });
            let r = crate::net::download(f.url, &part, f.size, &this);
            this.store(f.size, Relaxed);
            let _ = watch.join();
            r
        });
        r?;
        let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let sha = dsconfig::sha::file_sha256(&part).map_err(|e| format!("reading the download: {e}"))?;
        if got != f.size || !sha.eq_ignore_ascii_case(f.sha256) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("the download of {} is not NVIDIA's file as released", f.name));
        }
        let to = dir.join(f.name);
        if to.exists() {
            // (One appeared meanwhile, the player's own: it stays.)
            let _ = std::fs::remove_file(&part);
        } else {
            std::fs::rename(&part, &to).map_err(|e| format!("naming {}: {e}", f.name))?;
        }
        before += f.size;
        done.store(before, Relaxed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for NVIDIA's file: "abc", with its SHA-256.
    const ABC: [NvFile; 1] = [NvFile { name: "a.dll", url: "", size: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", license: "" }];

    #[test]
    fn a_new_versions_folder_takes_the_files_an_earlier_one_had() {
        let d = std::env::temp_dir().join(format!("launcher-core-{}-share", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (old, new, shared) = (d.join("old"), d.join("new"), d.join("shared"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("a.dll"), "abc").unwrap();
        assert_eq!(share_files(&ABC, &old, &shared), 0);
        assert_eq!(share_files(&ABC, &new, &shared), 1);
        assert_eq!(std::fs::read(new.join("a.dll")).unwrap(), b"abc");
        // The player's own copy stays, and is not shared: it is not NVIDIA's as released.
        std::fs::write(new.join("a.dll"), "own").unwrap();
        std::fs::remove_file(shared.join("a.dll")).unwrap();
        assert_eq!(share_files(&ABC, &new, &shared), 0);
        assert_eq!(std::fs::read(new.join("a.dll")).unwrap(), b"own");
        assert!(!shared.join("a.dll").exists());
        // A damaged shared one is not taken.
        std::fs::write(shared.join("a.dll"), "abd").unwrap();
        std::fs::remove_file(new.join("a.dll")).unwrap();
        assert_eq!(share_files(&ABC, &new, &shared), 0);
        assert!(!new.join("a.dll").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
