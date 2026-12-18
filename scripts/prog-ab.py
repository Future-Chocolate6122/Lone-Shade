#!/usr/bin/env python3
"""An A/B of the translation's forms within one session, from the programs' timer
(`DS_NATIVE_PROG_TIMER`, `DS_NATIVE_FORM_ALT`; prog-timer.tsv in the run folder): each program's GPU
ms a flip by variant and view, and its difference from the control variant, paired by round.

The variants go there and back (0,1,1,0,...), so a round of 2n flips holds each variant twice, on an
even and an odd flip and at the same mean time. A round's difference is the variant's mean there less
the control's; a view gives the median of its rounds, the whole the mean of the views' medians. The
interval is of that mean, by resampling the rounds of each view (95 %).

    python scripts/prog-ab.py <run> [<run> ...] [--control K] [--views] [--names a,b,...]
"""
import argparse
import collections
import random
import re
import statistics
import sys
from pathlib import Path

RUNS = Path(__file__).resolve().parent.parent / "local-data" / "runs"
AT = re.compile(r'native exec: window "(.+?)" at executor flip (\d+)')
OVER = re.compile(r'native exec: window "(.+?)": a flip op\'s time over (\d+) flips')
# A flip past this many times its view's median of the GPU's busy time is a load's or a hitch's.
OUTLIER = 2.0


def find_run(arg):
    p = Path(arg) if Path(arg).is_dir() else RUNS / arg
    if not (p / "prog-timer.tsv").is_file():
        sys.exit(f"{arg}: no prog-timer.tsv there")
    return p


def windows(run):
    """[(name, first flip, last flip)] of the session's named windows, by the executor's flips."""
    ends, out = {}, []
    for line in (run / "dsport.log").read_text(encoding="utf-8", errors="replace").splitlines():
        if m := AT.search(line):
            ends[m[1]] = int(m[2])
        elif (m := OVER.search(line)) and m[1] in ends:
            e = ends.pop(m[1])
            # ("reset": the flips between windows, loads and the menu.)
            if m[1] != "reset" and not m[1].endswith(" load"):
                out.append((m[1], e - int(m[2]) + 1, e))
    return out


def load(run):
    """flip -> (variant, {program: ns})."""
    flips = {}
    with open(run / "prog-timer.tsv", encoding="ascii", errors="replace") as f:
        next(f)
        for line in f:
            p = line.split()
            if len(p) != 4:
                continue
            fl, v, h, ns = int(p[0]), int(p[1]), p[2], int(p[3])
            e = flips.setdefault(fl, (v, collections.Counter()))
            e[1]["gpu" if int(h, 16) == 0 else h] += ns
    return flips


def rounds(flips, first, last, n):
    """The whole rounds of [first, last]: [{program: [mean ms by variant]}]."""
    busy = [flips[f][1]["gpu"] for f in range(first, last + 1) if f in flips]
    if not busy:
        return []
    top = OUTLIER * statistics.median(busy)
    out = []
    r = -(-first // (2 * n))
    while 2 * n * (r + 1) - 1 <= last:
        fl = [flips.get(f) for f in range(2 * n * r, 2 * n * (r + 1))]
        r += 1
        if any(x is None or not 0 < x[1]["gpu"] <= top for x in fl):
            continue
        by = collections.defaultdict(lambda: [0.0] * n)
        for v, t in fl:
            for h, ns in t.items():
                by[h][v] += ns / 2e6
        out.append(by)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--control", type=int, default=0, help="the control variant's position (0)")
    ap.add_argument("--views", action="store_true", help="each view's medians too")
    ap.add_argument("--names", default="", help="the variants' names, by position")
    a = ap.parse_args()
    random.seed(1)
    views, n = {}, 0
    for arg in a.runs:
        run = find_run(arg)
        flips = load(run)
        n = max(n, 1 + max(v for v, _ in flips.values()))
        for name, first, last in windows(run):
            views.setdefault(name, []).extend(rounds(flips, first, last, n))
    views = {k: v for k, v in views.items() if len(v) >= 5}
    if not views:
        sys.exit("no window with 5 whole rounds")
    names = a.names.split(",") if a.names else []
    names += [f"v{k}" for k in range(len(names), n)]
    progs = collections.Counter()
    for rs in views.values():
        for r in rs:
            for h, t in r.items():
                progs[h] += t[a.control] / len(rs) / len(views)
    print(f"{len(views)} views, {sum(map(len, views.values()))} rounds of {2 * n} flips; ms of GPU a flip; control: {names[a.control]}")
    mean_of = lambda f: statistics.fmean(f(rs) for rs in views.values())
    zero = [0.0] * n
    tot = {h: None for h in progs}
    for h, _ in progs.most_common():
        base = mean_of(lambda rs: statistics.median(r.get(h, zero)[a.control] for r in rs))
        print(f"\n{'GPU busy (whole flip)' if h == 'gpu' else h}: {base:.3f}")
        for v in range(n):
            if v == a.control:
                continue
            d = {k: [r.get(h, zero)[v] - r.get(h, zero)[a.control] for r in rs] for k, rs in views.items()}
            mid = statistics.fmean(statistics.median(x) for x in d.values())
            boot = sorted(statistics.fmean(statistics.median(random.choices(x, k=len(x))) for x in d.values()) for _ in range(400))
            tot[h] = tot[h] or {}
            tot[h][v] = mid
            per = " ".join(f"{k.split()[-1]} {statistics.median(x):+.3f}" for k, x in d.items()) if a.views else ""
            print(f"   {names[v]:>14}: {mid:+.4f}  [{boot[9]:+.4f}, {boot[389]:+.4f}]  {100 * mid / base if base else 0:+.1f} %  {per}")
    print("\nsum of the timed programs: " + ", ".join(f"{names[v]} {sum(t[v] for h, t in tot.items() if h != 'gpu' and t):+.3f}" for v in range(n) if v != a.control))


if __name__ == "__main__":
    main()
