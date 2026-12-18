#!/usr/bin/env python3
"""The frame's tail and the next frame's start in a session's GPU profiles (`native gpuprofile`,
gpu-profile-<flip>.tsv and gpu-syncs-<flip>.tsv in the run folder), ms of GPU per flip, mean over
the profiles' flips (docs/perf/resultados.md, "La cola del fotograma"):

- the tail: from the last long idle (a command buffer's start that waited GAP µs or more) before
  the flip mark to it, split at the upscaler's evaluation (the longest hook): the title's work
  before it, the hook, and what follows it; by kind and the costliest programs;
- the start: from the flip mark to the culling label the title's CPU waits for (a release of
  one of CULL_LABELS by the graphics queue within 600 marks), its work and idle by kind.

Several runs of the same variant are pooled. A run's ms carry the profile's own cost (a timestamp
after every command): compare runs, don't read them as absolutes.

    python scripts/gprof-tail.py <run> [<run> ...] [--gap US] [--top N]
"""
import argparse
import collections
import glob
import os
import sys

# The title's culling labels, the two frames' structures in turn (resultados.md, "Qué espera el
# juego en la parada" and "La cola del fotograma").
CULL_LABELS = {"0x1016fff180", "0x135b2fef00"}


def flips_of(run):
    """[(rows, syncs)] of each profile in the run."""
    out = []
    for f in sorted(glob.glob(os.path.join(run, "gpu-profile-*.tsv"))):
        s = f.replace("gpu-profile", "gpu-syncs")
        if not os.path.exists(s):
            continue
        rows = [l.rstrip("\n").split("\t") for l in open(f)][1:]
        syncs = [l.rstrip("\n").split("\t") for l in open(s)][1:]
        out.append((rows, syncs))
    return out


def tail(rows, flip, gap_ns):
    """(work before the hook, the hook, after it, the idle before the tail, kinds, programs) or None."""
    hooks = [i for i in range(flip) if rows[i][0] == "hooks" and int(rows[i][3]) > 500_000]
    if not hooks:
        return None
    h = hooks[-1]
    i = h
    while i > 0 and not (rows[i][0] == "command" and int(rows[i][3]) >= gap_ns):
        i -= 1
    kinds, progs = collections.Counter(), collections.Counter()
    for p in rows[i + 1:flip]:
        ms = int(p[3]) / 1e6
        kinds[p[0]] += ms
        if p[0] in ("dispatches", "draws"):
            progs[(p[0], p[1])] += ms
    ms = lambda a, b: sum(int(p[3]) for p in rows[a:b]) / 1e6
    return ms(i + 1, h), int(rows[h][3]) / 1e6, ms(h + 1, flip), int(rows[i][3]) / 1e6, kinds, progs


def start(rows, syncs, flip):
    """(work, idle, kinds) from the flip mark to the culling label, or None."""
    c = [int(p[0]) for p in syncs if p[1] == "release" and p[2] in CULL_LABELS and flip < int(p[0]) < flip + 600]
    if not c:
        return None
    seg = rows[flip:c[0]]
    kinds = collections.Counter()
    for p in seg:
        if p[0] != "command":
            kinds[p[0]] += int(p[3]) / 1e6
    return sum(kinds.values()), sum(int(p[3]) for p in seg if p[0] == "command") / 1e6, kinds


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--gap", type=float, default=300, help="µs of idle that starts the tail (300)")
    ap.add_argument("--top", type=int, default=10)
    a = ap.parse_args()
    tails, starts = [], []
    for run in a.runs:
        profs = flips_of(run)
        if not profs:
            sys.exit(f"no gpu-profile-*.tsv with its gpu-syncs in {run}")
        for rows, syncs in profs:
            for fl in (int(p[0]) for p in syncs if p[1] == "flip"):
                t = tail(rows, fl, a.gap * 1000)
                if t:
                    tails.append(t)
                s = start(rows, syncs, fl)
                if s:
                    starts.append(s)
    if not tails:
        sys.exit("no flip with an upscaler's hook before it")
    n = len(tails)
    mean = lambda k: sum(t[k] for t in tails) / n
    print(f"{n} flips: the tail {mean(0) + mean(1) + mean(2):.2f} ms of GPU: the title's work to the hook {mean(0):.2f}, the hook {mean(1):.2f}, after it {mean(2):.2f}; idle before the tail {mean(3):.2f}")
    kinds, progs = collections.Counter(), collections.Counter()
    for t in tails:
        kinds.update({k: v / n for k, v in t[4].items()})
        progs.update({k: v / n for k, v in t[5].items()})
    print("  by kind: " + ", ".join(f"{k} {v:.2f}" for k, v in kinds.most_common()))
    print("  programs: " + ", ".join(f"{k[0][:4]} {k[1]} {v:.2f}" for k, v in progs.most_common(a.top)))
    if starts:
        m = len(starts)
        sk = collections.Counter()
        for s in starts:
            sk.update({k: v / m for k, v in s[2].items()})
        print(f"{m} flips: the start to the culling label: work {sum(s[0] for s in starts) / m:.2f} ms, idle {sum(s[1] for s in starts) / m:.2f}; by kind: " + ", ".join(f"{k} {v:.2f}" for k, v in sk.most_common(6)))


if __name__ == "__main__":
    main()
