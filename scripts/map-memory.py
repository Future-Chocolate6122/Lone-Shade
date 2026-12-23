#!/usr/bin/env python3
"""The memory each map leaves in use, visit by visit (docs/perf/plan-memoria-mapas.md).

    map-memory.py <run folder or dsport.log> [--every <s>]

A visit begins where a route's script loads a level (`dsport-route: level`, perf-route.py) or, in
a player's session, where the game reads a map's area load list (m02_00_00_00.arealoadlist).
Of each: how long the load took (a route's: to the script's `load` mark), the frame rate and, from
the executor's `native exec: memory:` lines (one every ~10 s), the video memory in use against its
budget, the images, their slabs' free space, the mirror's pages and blocks, `holes` (the slabs'
free space and the blocks' unused part: memory held and empty), the process's commit and the PC's
free RAM; before the load, and as the visit goes. MiB. `port` is the port's own memory (the
2-minute census: outside the title's range, without the driver's write-combined), GiB.
With --every, a line at least that many seconds apart; else at 30, 60 and 120 s and the last.
"""

import argparse
import re
from pathlib import Path

LINE = re.compile(r"^\[\s*([\d.]+)\]\[[^\]]*\]\s*(.*)")
MEMORY = re.compile(
    r"native exec: memory: (?P<ram>\d+) MiB of memory and \d+ MiB of commit available; this process (?P<commit>\d+) MiB committed, (?P<resident>\d+) MiB resident"
    r".*?video memory \(the process\) (?P<vram>\d+) of budget (?P<budget>\d+) MiB, system memory's heap (?P<sysheap>\d+)"
    r".*?executor's images (?P<images>\d+) MiB.*?slabs (?P<slabs>\d+) MiB \(the slabs' \d+ MiB given out, (?P<slab_free>\d+) MiB free"
    r".*?mirror's pages (?P<pages>\d+) MiB \(in (?P<blocks>\d+) MiB of blocks"
)
CENSUS = re.compile(r"memory: private commit [\d.]+ GiB.*?below it ([\d.]+), above it ([\d.]+) \(write-combined ([\d.]+)")
FLIPS = re.compile(r"the last (\d+) flips in ([\d.]+) s \(")
ROUTE = re.compile(r"dsport-route: level (\d-\d)")
LOADED = re.compile(r"dsport-frames: (\d-\d) load")
AREA = re.compile(r"apr: read \S*/map/(m\d\d_\d\d)_00_00/\S*\.arealoadlist")
SETTING = re.compile(r"pc settings: (Setting_PC_(?:AntiAliasing|UpscaleMode|RenderScale|FrameGeneration)\w* = \S+)")


def read(path):
    r = {"memory": [], "census": [], "flips": [], "visits": [], "settings": []}
    route = False
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            m = LINE.match(line)
            if not m:
                continue
            t, s = float(m[1]) / 1000, m[2]
            if x := MEMORY.search(s):
                r["memory"].append({"t": t, **{k: int(v) for k, v in x.groupdict().items()}})
            elif x := CENSUS.search(s):
                r["census"].append((t, float(x[1]) + float(x[2]) - float(x[3])))
            elif x := FLIPS.search(s):
                r["flips"].append((t, int(x[1]), float(x[2])))
            elif x := SETTING.search(s):
                r["settings"].append((t, x[1]))
            elif x := ROUTE.search(s):
                if not route:
                    route, r["visits"] = True, []
                r["visits"].append({"t": t, "map": x[1], "loaded": None})
            elif x := LOADED.search(s):
                if r["visits"] and r["visits"][-1]["loaded"] is None:
                    r["visits"][-1]["loaded"] = t
            elif (x := AREA.search(s)) and not route:
                if not r["visits"] or t - r["visits"][-1]["t"] > 20:
                    r["visits"].append({"t": t, "map": x[1], "loaded": None})
    return r


def rate(r, lo, hi):
    """The title's frames a second between two times (None: nothing said about them)."""
    w = [(n, s) for t, n, s in r["flips"] if lo < t <= hi]
    return sum(n for n, _ in w) / sum(s for _, s in w) if w else None


def row(r, name, m, fps):
    port = [v for t, v in r["census"] if t <= m["t"]]
    holes = m["slab_free"] + m["blocks"] - m["pages"]
    print(
        f"{name:>12} | {m['vram']:>5} {m['vram'] / m['budget'] * 100:>4.0f}% | {m['images']:>5} {m['slab_free']:>5} | {m['pages']:>5} {m['blocks']:>5} | {holes:>5}"
        f" | {m['commit']:>6} {port[-1] if port else 0:>4.1f} | {m['ram']:>6} | {f'{fps:.1f}' if fps is not None else '-':>5}"
    )


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("run")
    ap.add_argument("--every", type=float, default=0)
    a = ap.parse_args()
    p = Path(a.run)
    r = read(p / "dsport.log" if p.is_dir() else p)
    mem = r["memory"]
    if not mem:
        raise SystemExit("map-memory: no memory lines in this log")
    print(f"{'':>12} | {'VRAM':>5} {'':>5} | {'imag':>5} {'libre':>5} | {'espej':>5} {'bloq':>5} | {'hueco':>5} | {'commit':>6} {'port':>4} | {'RAM':>6} | {'fps':>5}")
    ends = [v["t"] for v in r["visits"][1:]] + [mem[-1]["t"] + 1]
    for n, (v, end) in enumerate(zip(r["visits"], ends), 1):
        begun = v["loaded"] or v["t"]
        took = f", cargado en {v['loaded'] - v['t']:.1f} s" if v["loaded"] else ""
        print(f"-- visita {n}: {v['map']} a los {v['t']:.0f} s{took}")
        for t, s in r["settings"]:
            if v["t"] <= t < end:
                print(f"{'':>12}   {t:.0f} s: {s}")
        before = [m for m in mem if m["t"] < v["t"]]
        if before:
            row(r, "antes", before[-1], rate(r, v["t"] - 30, v["t"]))
        inside = [m for m in mem if begun <= m["t"] < end]
        if not inside:
            continue
        if a.every:
            picked, last = [], -1e9
            for m in inside:
                if m["t"] - last >= a.every:
                    picked.append(m)
                    last = m["t"]
        else:
            picked = []
            for s in (30, 60, 120):
                near = [m for m in inside if m["t"] - begun >= s - 5]
                if near and near[0] not in picked:
                    picked.append(near[0])
            if inside[-1] not in picked:
                picked.append(inside[-1])
        prev = begun
        for m in picked:
            row(r, f"+{m['t'] - begun:.0f} s", m, rate(r, prev, m["t"]))
            prev = m["t"]


if __name__ == "__main__":
    main()
