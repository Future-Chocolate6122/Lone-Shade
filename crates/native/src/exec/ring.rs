//! The records' ring's census (`DS_NATIVE_RING_CENSUS=1`, plan 2 task 4, docs/perf/resultados.md):
//! each write into the ring (`Exec::ring_put`) by kind of word, compared with the flip before's at
//! the same place. Its copy to video memory by differences (`DS_NATIVE_RING_DELTA`, the words the
//! copy already held there left out) was measured and discarded: it took the copy from 10.0 to
//! 3.6-3.7 MiB a flip (12.9 to 4.9-5.5 MiB a frame) and ~1.7 ms off the GPU's work, but the
//! comparison cost the lister ~5-9 ms a flip and the frame 2.4-4.4 ms (pairs -222324 / -222804
//! and 20261217-224327 / -223637; local-data/patches/plan2-tarea4-anillo-delta.patch, made on
//! 12835f4c).

/// `DS_NATIVE_RING_CENSUS=1` (diagnosis): what the records' ring holds a flip, by kind of word, and
/// how much of it is the flip before's at the same place (`Census`).
pub fn census_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("DS_NATIVE_RING_CENSUS").ok().as_deref() == Some("1"))
}

/// What a write into the ring is (the census's kinds of words).
#[derive(Clone, Copy, Debug)]
pub enum Put {
    /// A command's record with its program's parts (`rec_parts`): the dword offsets where its
    /// resolved scalar loads, resource information blocks, program address and LOD words, address
    /// block and native handles begin (user data before the first).
    Record([u32; 5]),
    /// A table of a run's or joined draws' entries.
    Table,
    /// A guard pass's table of gathered records (`guard_gather`).
    Guard,
}

/// A record's parts (`Put::Record`) for a program's plan, as `rdna::translate` lays them out.
pub fn rec_parts(plan: &rdna::analysis::Plan) -> [u32; 5] {
    use rdna::translate as tl;
    [tl::SGPR_DATA_USER, tl::res_info_offset(plan), tl::code_base_offset(plan), tl::addr_info_offset(plan), tl::sgpr_data_dwords(plan)]
}

/// The census's kinds of words: user data, resolved scalar loads (those the CPU wrote), resource
/// blocks (information and address blocks), the program's address and LOD words, native handles,
/// loads the GPU copies into the record from the mirror, tables, guard tables.
pub const KINDS: usize = 8;
pub const KIND_NAMES: [&str; KINDS] = ["user data", "scalar loads", "resource blocks", "program address and LOD words", "handles", "loads copied on the GPU", "tables", "guard tables"];
const K_LOADS_GPU: usize = 5;

/// The census's counts (`Stats::ring_census`), so far: [0] flips, [1] bytes allocated, then bytes
/// written by kind (`KINDS`), bytes equal to the flip before's at the same place by kind, the
/// writes, the writes equal whole (but for the loads the GPU copies), and their bytes.
pub const CENSUS_N: usize = 2 + 2 * KINDS + 3;
pub const C_WRITTEN: usize = 2;
pub const C_SAME: usize = 2 + KINDS;
pub const C_PUTS: usize = 2 + 2 * KINDS;

/// Whether dword `i` of a write is one the GPU copies into it (`loads`: dword offset, dwords).
fn loaded(loads: &[(u32, u32)], i: u32) -> bool {
    loads.iter().any(|&(d, n)| i >= d && i < d + n)
}

fn kind_of(put: Put, loads: &[(u32, u32)], i: u32) -> usize {
    match put {
        Put::Record(p) => {
            if loaded(loads, i) {
                K_LOADS_GPU
            } else if i < p[0] {
                0
            } else if i < p[1] {
                1
            } else if i < p[2] {
                2
            } else if i < p[3] {
                3
            } else if i < p[4] {
                2
            } else {
                4
            }
        }
        Put::Table => 6,
        Put::Guard => 7,
    }
}

fn bit(v: &[u64], i: usize) -> bool {
    v.get(i / 64).is_some_and(|w| w >> (i % 64) & 1 != 0)
}

fn set_bit(v: &mut Vec<u64>, i: usize, on: bool) {
    if v.len() <= i / 64 {
        v.resize(i / 64 + 1, 0);
    }
    if on {
        v[i / 64] |= 1 << (i % 64);
    } else {
        v[i / 64] &= !(1 << (i % 64));
    }
}

/// The census (`census_on`): each flip's ring words by their place (dwords from the flip's first
/// allocation, the allocations rounded as the ring rounds them), compared with the flip before's.
#[derive(Default)]
pub struct Census {
    flip: Option<u64>,
    pos: u64,
    /// This flip's allocations: ring offset to place.
    places: std::collections::HashMap<u64, u64>,
    cur: Vec<u32>,
    cur_set: Vec<u64>,
    prev: Vec<u32>,
    prev_set: Vec<u64>,
}

impl Census {
    fn at_flip(&mut self, flip: u64, counts: &mut [u64; CENSUS_N]) {
        if self.flip != Some(flip) {
            if self.flip.is_some() {
                counts[0] += 1;
            }
            self.flip = Some(flip);
            std::mem::swap(&mut self.cur, &mut self.prev);
            std::mem::swap(&mut self.cur_set, &mut self.prev_set);
            self.cur.clear();
            self.cur_set.clear();
            self.places.clear();
            self.pos = 0;
        }
    }

    /// An allocation of `n` bytes (rounded) at ring offset `at` in flip `flip`.
    pub fn alloc(&mut self, flip: u64, at: u64, n: u64, counts: &mut [u64; CENSUS_N]) {
        self.at_flip(flip, counts);
        self.places.insert(at, self.pos);
        self.pos += n / 4;
        counts[1] += n;
    }

    /// `words` written `off` bytes into the allocation at `base`.
    pub fn put(&mut self, base: u64, off: u64, words: &[u32], put: Put, loads: &[(u32, u32)], counts: &mut [u64; CENSUS_N]) {
        let Some(&place) = self.places.get(&base) else { return };
        let p0 = (place + off / 4) as usize;
        if self.cur.len() < p0 + words.len() {
            self.cur.resize(p0 + words.len(), 0);
        }
        let mut whole = true;
        for (i, &w) in words.iter().enumerate() {
            let k = kind_of(put, loads, i as u32);
            let p = p0 + i;
            counts[C_WRITTEN + k] += 4;
            let same = bit(&self.prev_set, p) && self.prev.get(p) == Some(&w);
            if same {
                counts[C_SAME + k] += 4;
            } else if k != K_LOADS_GPU {
                whole = false;
            }
            self.cur[p] = w;
            set_bit(&mut self.cur_set, p, true);
        }
        counts[C_PUTS] += 1;
        if whole {
            counts[C_PUTS + 1] += 1;
            counts[C_PUTS + 2] += 4 * words.len() as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn census_compares_by_place() {
        let mut c = Census::default();
        let mut n = [0u64; CENSUS_N];
        let parts = Put::Record([2, 4, 6, 7, 8]);
        // Flip 1: a record of 10 dwords (user 0..2, loads 2..4 with 2..3 copied on the GPU,
        // resources 4..6, program address 6, address block 7, handles 8..10) and a table.
        let rec: Vec<u32> = (0..10).collect();
        c.alloc(1, 0, 256, &mut n);
        c.put(0, 0, &rec, parts, &[(2, 1)], &mut n);
        c.alloc(1, 256, 256, &mut n);
        c.put(256, 0, &[5, 6], Put::Table, &[], &mut n);
        assert_eq!((n[0], n[1], n[C_PUTS]), (0, 512, 2));
        assert_eq!(n[C_WRITTEN..C_WRITTEN + KINDS], [8, 4, 12, 4, 8, 4, 8, 0]);
        assert_eq!(n[C_SAME..C_SAME + KINDS].iter().sum::<u64>(), 0);
        // Flip 2 at other ring offsets, the same places: the record with one handle word and its
        // GPU-copied word changed (still the same whole), the table with an entry changed.
        let mut rec2 = rec.clone();
        rec2[2] = 99;
        rec2[9] = 77;
        c.alloc(2, 4096, 256, &mut n);
        c.put(4096, 0, &rec2, parts, &[(2, 1)], &mut n);
        c.alloc(2, 8192, 256, &mut n);
        c.put(8192, 4, &[7], Put::Table, &[], &mut n);
        assert_eq!(n[0], 1);
        assert_eq!(n[C_SAME..C_SAME + KINDS], [8, 4, 12, 4, 4, 0, 0, 0]);
        // (The record not the same whole: a handle changed. The table's second entry differs.)
        assert_eq!((n[C_PUTS], n[C_PUTS + 1], n[C_PUTS + 2]), (4, 0, 0));
        c.alloc(3, 0, 256, &mut n);
        c.put(0, 0, &rec2, parts, &[(2, 1)], &mut n);
        assert_eq!((n[0], n[C_PUTS + 1], n[C_PUTS + 2]), (2, 1, 40));
    }
}
