#!/usr/bin/env python3
"""Whether the next frame's start could run before this frame's upscaler and what follows it: the
hazard census (`DS_NATIVE_HAZARD_CENSUS=<walk flip>[:<flips>]`, hazard-<flip>.tsv in the run
folder) split, in the walk's order, into

- A, frame N after its TAA dispatch (`T`, the upscaler's place) up to its flip (`F`): the upscaler,
  the output-size passes, the interface, the composite;
- B, frame N+1 from that flip to the title's culling label (a label write to one of CULL_LABELS),
  the work the title's CPU waits for before it builds the frame's second part;

and each overlap between them: B writing what A reads or writes (A would see B's values), B
reading what A writes (B would miss A's values). Images count by their base (an image's base inside
a buffer range counts too). Label writes are listed apart: B's queues wait for A's end-of-frame
labels by design.

    python scripts/hazard-census.py <run folder or hazard tsv> [--show N]
"""
import argparse
import bisect
import collections
import glob
import os
import sys

CULL_LABELS = {0x1016FFF180, 0x135B2FEF00}
WRITES = set("WJCZ")
READS = set("RI")
KIND = {"R": "buffer read", "W": "buffer write", "I": "image sampled", "J": "image stored", "C": "colour target", "Z": "depth target", "L": "label"}


def load(path):
    if os.path.isdir(path):
        files = sorted(glob.glob(os.path.join(path, "hazard-*.tsv")))
        if not files:
            sys.exit(f"no hazard-*.tsv in {path}")
        path = files[0]
    rows = []
    with open(path) as f:
        next(f)
        for line in f:
            k, q, sub, lo, hi, prog = line.rstrip("\n").split("\t")
            rows.append((k, int(q, 16), int(sub), int(lo, 16), int(hi, 16), int(prog, 16)))
    return rows


def segments(rows):
    """[(flip, A rows, B rows)]: each flip with a TAA before it and a culling label after it."""
    flips = [i for i, r in enumerate(rows) if r[0] == "F"]
    out = []
    for j, f in enumerate(flips):
        prev = flips[j - 1] if j else 0
        taa = [i for i in range(prev, f) if rows[i][0] == "T"]
        if not taa:
            continue
        end = flips[j + 1] if j + 1 < len(flips) else len(rows)
        cull = next((i for i in range(f + 1, end) if rows[i][0] == "L" and rows[i][3] in CULL_LABELS), None)
        if cull is None:
            continue
        out.append((rows[f][5], rows[taa[-1] + 1:f], rows[f + 1:cull + 1]))
    return out


class Spans:
    """Ranges [lo, hi) of rows, asked for overlaps."""

    def __init__(self, rows):
        self.rows = sorted(rows, key=lambda r: r[3])
        self.los = [r[3] for r in self.rows]
        self.maxlen = max((r[4] - r[3] for r in self.rows), default=0)

    def overlapping(self, lo, hi):
        i = bisect.bisect_left(self.los, lo - self.maxlen)
        out = []
        while i < len(self.rows) and self.rows[i][3] < hi:
            r = self.rows[i]
            if r[4] > lo:
                out.append(r)
            i += 1
        return out


def hazards(a, b):
    """[(what, B's row, A's row)]."""
    a_w = Spans([r for r in a if r[0] in WRITES])
    a_all = Spans([r for r in a if r[0] in WRITES | READS])
    out = []
    for r in b:
        if r[0] in WRITES:
            for x in a_all.overlapping(r[3], max(r[4], r[3] + 1)):
                out.append(("B writes what A " + ("writes" if x[0] in WRITES else "reads"), r, x))
        elif r[0] in READS:
            for x in a_w.overlapping(r[3], max(r[4], r[3] + 1)):
                out.append(("B reads what A writes", r, x))
    return out


def fmt(r):
    return f"{KIND.get(r[0], r[0])} {r[3]:#x}+{r[4] - r[3]:#x} queue {r[1]:#x} program {r[5]:016x}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("path")
    ap.add_argument("--show", type=int, default=12)
    a = ap.parse_args()
    rows = load(a.path)
    segs = segments(rows)
    if not segs:
        sys.exit("no flip with a TAA dispatch before it and a culling label after it")
    for flip, sa, sb in segs:
        count = lambda s: collections.Counter(r[0] for r in s)
        print(f"flip {flip}: A (TAA to flip) {len(sa)} rows {dict(count(sa))}; B (flip to the culling label) {len(sb)} rows {dict(count(sb))}")
        hz = hazards(sa, sb)
        kinds = collections.Counter(h[0] for h in hz)
        print(f"  overlaps: {len(hz)} " + (str(dict(kinds)) if hz else "(none)"))
        seen = set()
        shown = 0
        for what, rb, ra in hz:
            key = (what, rb[0], rb[5], ra[0], ra[5], rb[3] >> 12, ra[3] >> 12)
            if key in seen:
                continue
            seen.add(key)
            print(f"    {what}: B {fmt(rb)} / A {fmt(ra)}")
            shown += 1
            if shown >= a.show:
                break
        la = sorted({r[3] for r in sa if r[0] == "L"})
        lb = sorted({r[3] for r in sb if r[0] == "L"})
        print(f"  labels written: A {', '.join(hex(x) for x in la) or '-'}; B {', '.join(hex(x) for x in lb) or '-'}")


if __name__ == "__main__":
    main()
