//! Reductions over a wave, outside lockstep mode.
//!
//! The title's compiler reduces a value over a wave64 with every lane enabled, scans within rows
//! of 16, a swap of the rows' halves, and reads the two halves' results from their last lanes:
//!
//! ```text
//!   s_orn2_saveexec_b64 vcc, exec          ; every lane on
//!   v_cndmask_b32 vR, identity, vX         ; lanes EXEC had off: the identity
//!   v_or_b32 vR, vR(dpp row_shr:1), vR     ; the same by 2, 4 and 8
//!   v_permlanex16_b32 vT, vR, -1, -1
//!   v_or_b32 vR, vR, vT
//!   s_mov_b64 exec, vcc
//!   v_readlane_b32 sA, vR, 31
//!   v_readlane_b32 sB, vR, 63
//!   s_or_b32 sA, sA, sB
//! ```
//!
//! Translated per lane (`Spec::lockstep_off`), an invocation that left the code before it (its lane
//! outside the image, a block it skipped) takes no part, and its value reads as 0: with lane 31
//! gone the whole subgroup's result was lost (the froxel fog without its lights in the groups the
//! image's right edge cuts, 2026-12-19). There the scan is left out and each read gives the
//! reduction of vR over the invocations present: each 32-lane half its own, which is what a
//! program that then tests each lane's own value needs (the union of the lanes' masks, walked; the
//! range of their depths). vR and vT are not read after it (checked for the programs the runtime
//! translates this way).

use super::{e, HashMap, Inst, Word, R, T};
use crate::{Ext, HashSet, OP_VGPR0};
use rspirv::spirv::{self, Capability, GroupOperation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReduceOp {
    Or,
    And,
    MinF,
    MaxF,
    MinU,
    MaxU,
    MinI,
    MaxI,
}

fn op_of(name: &str) -> Option<ReduceOp> {
    Some(match name {
        "v_or_b32" => ReduceOp::Or,
        "v_and_b32" => ReduceOp::And,
        "v_min_f32" => ReduceOp::MinF,
        "v_max_f32" => ReduceOp::MaxF,
        "v_min_u32" => ReduceOp::MinU,
        "v_max_u32" => ReduceOp::MaxU,
        "v_min_i32" => ReduceOp::MinI,
        "v_max_i32" => ReduceOp::MaxI,
        _ => return None,
    })
}

/// The reductions of a program: the pcs of their scans (nothing to translate), and those of the
/// reads of their results with the operation and the VGPR reduced.
#[derive(Default, Debug)]
pub struct Reductions {
    pub scans: HashSet<u32>,
    pub reads: HashMap<u32, (ReduceOp, u32)>,
}

/// The wave64 reductions of `code` (the module's pattern), each within one basic block.
pub fn wave_reductions(code: &[Inst]) -> Reductions {
    let starts = super::block_starts(code);
    let mut out = Reductions::default();
    let lane_read = |i: &Inst, lane: u16| (i.base_name() == Some("v_readlane_b32") && i.src(0) >= OP_VGPR0 && i.src(1) == 128 + lane).then(|| i.src(0) - OP_VGPR0);
    for (k, lo) in code.iter().enumerate() {
        let Some(r) = lane_read(lo, 31) else { continue };
        let Some(hi) = code[k + 1..].iter().take(3).take_while(|i| !starts.contains(&i.pc)).find(|i| lane_read(i, 63) == Some(r)) else { continue };
        // Back from the read: the join of the halves, the swap, the scans by 8, 4, 2 and 1.
        let mut scans = Vec::new();
        let (mut op, mut t, mut want) = (None, None, 8);
        let mut j = k;
        while want > 0 && j > 0 && k - j < 32 && !starts.contains(&code[j].pc) {
            j -= 1;
            let i = &code[j];
            let name = i.base_name().unwrap_or("");
            let src1 = || if i.enc == crate::Enc::Vop2 { OP_VGPR0 + (i.w0 >> 9 & 0xff) as u16 } else { i.src(1) };
            let defs = |v: u16| super::vgpr_def(i, v).is_some();
            match (op, t) {
                // The join: vR = op(vR, vT).
                (None, _) if defs(r) => {
                    let (Some(o), Ext::None) = (op_of(name), i.ext) else { break };
                    let (a, b) = (i.src(0), src1());
                    let other = if a == OP_VGPR0 + r { b } else if b == OP_VGPR0 + r { a } else { break };
                    if other < OP_VGPR0 || i.vdst() != r {
                        break;
                    }
                    op = Some(o);
                    t = Some(other - OP_VGPR0);
                    scans.push(i.pc);
                }
                // The swap: vT = permlanex16(vR, -1, -1).
                (Some(_), Some(x)) if defs(x) => {
                    if name != "v_permlanex16_b32" || i.src(0) != OP_VGPR0 + r || i.src(1) != 193 || i.src(2) != 193 {
                        break;
                    }
                    t = None;
                    scans.push(i.pc);
                }
                // The scans: vR = op(vR shifted by `want` in its row, vR).
                (Some(o), None) if defs(r) => {
                    let Ext::Dpp16(d) = i.ext else { break };
                    if op_of(name) != Some(o) || i.enc != crate::Enc::Vop2 || (d & 0xff) as u16 != r || src1() != OP_VGPR0 + r || d >> 8 & 0x1ff != 0x110 + want || d >> 24 != 0xff {
                        break;
                    }
                    want /= 2;
                    scans.push(i.pc);
                }
                _ => {}
            }
        }
        if let (Some(o), 0) = (op, want) {
            out.scans.extend(scans);
            out.reads.insert(lo.pc, (o, r as u32));
            out.reads.insert(hi.pc, (o, r as u32));
        }
    }
    out
}

/// VGPR `v` reduced over the invocations present in the subgroup.
pub fn emit(tr: &mut T, op: ReduceOp, v: u32) -> R<Word> {
    tr.b.capability(Capability::GroupNonUniformArithmetic);
    let sg = tr.u(spirv::Scope::Subgroup as u32);
    let x = tr.vreg(v)?;
    let (u, i, f) = (tr.t.u32, tr.t.i32, tr.t.f32);
    let g = GroupOperation::Reduce;
    let cast = |tr: &mut T, t: Word, x: Word| e(tr.b.bitcast(t, None, x));
    match op {
        ReduceOp::Or => e(tr.b.group_non_uniform_bitwise_or(u, None, sg, g, x, None)),
        ReduceOp::And => e(tr.b.group_non_uniform_bitwise_and(u, None, sg, g, x, None)),
        ReduceOp::MinU => e(tr.b.group_non_uniform_u_min(u, None, sg, g, x, None)),
        ReduceOp::MaxU => e(tr.b.group_non_uniform_u_max(u, None, sg, g, x, None)),
        ReduceOp::MinF | ReduceOp::MaxF => {
            let x = cast(tr, f, x)?;
            let r = if op == ReduceOp::MinF { e(tr.b.group_non_uniform_f_min(f, None, sg, g, x, None))? } else { e(tr.b.group_non_uniform_f_max(f, None, sg, g, x, None))? };
            cast(tr, u, r)
        }
        ReduceOp::MinI | ReduceOp::MaxI => {
            let x = cast(tr, i, x)?;
            let r = if op == ReduceOp::MinI { e(tr.b.group_non_uniform_s_min(i, None, sg, g, x, None))? } else { e(tr.b.group_non_uniform_s_max(i, None, sg, g, x, None))? };
            cast(tr, u, r)
        }
    }
}

/// Whether every LDS access of `code` is the compiler's register spill (`ds_write_addtid_b32`,
/// `ds_read_addtid_b32`: each lane its own dwords).
pub fn lds_only_spills(code: &[Inst]) -> bool {
    code.iter().filter(|i| i.enc == crate::Enc::Ds && !i.ds_gds()).all(|i| i.name().is_some_and(|n| n.ends_with("_addtid_b32")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::*;

    fn op(t: Table, n: &str) -> u32 {
        t.iter().find(|(_, x)| x.split('/').next() == Some(n)).unwrap().0 as u32
    }

    /// v1 reduced by `name` over the wave into s4 and s5, a scan's shift `first` in place of 1.
    fn kernel(name: &str, first: u32) -> Vec<u32> {
        let o = op(VOP2, name) << 25 | 1 << 17 | 1 << 9;
        let mut w = Vec::new();
        for by in [first, 2, 4, 8] {
            w.extend([o | 250, 0xff << 24 | (0x110 + by) << 8 | 1]);
        }
        w.extend([0x35 << 26 | op(VOP3, "v_permlanex16_b32") << 16 | 2, 193 << 18 | 193 << 9 | 257]);
        w.push(op(VOP2, name) << 25 | 1 << 17 | 2 << 9 | 257);
        for (s, lane) in [(4, 31), (5, 63)] {
            w.extend([0x35 << 26 | op(VOP3, "v_readlane_b32_e64") << 16 | s, (128 + lane) << 9 | 257]);
        }
        w.push(0xBF81_0000);
        w
    }

    /// Per lane where the cross-lane work of code some lanes skip is a wave's reductions alone.
    #[test]
    fn per_lane_where_only_reductions_are_divergent() {
        let sopp = |n: &str, d: u32| 0x17F << 23 | op(SOPP, n) << 16 | d;
        let skip = |body: &[u32]| {
            // v_cmpx_lt_u32 5, v3: some lanes go on; s_cbranch_execz over the body.
            let mut w = vec![0x3E << 25 | op(VOPC, "v_cmpx_lt_u32") << 17 | 3 << 9 | 133, sopp("s_cbranch_execz", body.len() as u32)];
            w.extend_from_slice(body);
            w.push(0xBF81_0000);
            crate::decode_program(&w).unwrap()
        };
        let mut body = kernel("v_or_b32", 1);
        body.pop();
        assert!(super::super::per_lane_exact(&skip(&body)));
        // A scan by other shifts is other cross-lane work; LDS another lane may read too.
        let mut other = kernel("v_or_b32", 3);
        other.pop();
        assert!(!super::super::per_lane_exact(&skip(&other)));
        body.extend([0x36 << 26 | op(DS, "ds_write_b32") << 18, 3 << 8]);
        assert!(!super::super::per_lane_exact(&skip(&body)));
        // (Nothing divergent across lanes: lockstep mode has no reason to take it.)
        assert!(!super::super::per_lane_exact(&skip(&[])));
    }

    #[test]
    fn a_waves_reduction_is_found_whole() {
        for (name, want) in [("v_or_b32", ReduceOp::Or), ("v_min_f32", ReduceOp::MinF), ("v_max_f32", ReduceOp::MaxF)] {
            let code = crate::decode_program(&kernel(name, 1)).unwrap();
            let r = wave_reductions(&code);
            assert_eq!(r.scans.len(), 6, "{name}: {r:?}");
            assert_eq!(r.reads.len(), 2, "{name}");
            assert!(r.reads.values().all(|x| *x == (want, 1)), "{name}: {r:?}");
            assert!(!r.reads.keys().any(|pc| r.scans.contains(pc)));
        }
        // A scan that is not the wave's whole reduction stays as it is.
        let r = wave_reductions(&crate::decode_program(&kernel("v_or_b32", 3)).unwrap());
        assert!(r.scans.is_empty() && r.reads.is_empty(), "{r:?}");
        // (A sum counts each half once: not one the halves may make alone.)
        assert!(wave_reductions(&crate::decode_program(&kernel("v_add_f32", 1)).unwrap()).reads.is_empty());
    }
}
