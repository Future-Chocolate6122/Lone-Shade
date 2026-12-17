#!/usr/bin/env python3
"""Faults on held pages crossed with the long frames (plan 2, task 6).

Reads a session's dsport.log run with `DS_NATIVE_HOLD_FAULT_LOG=1`:
- `held page fault: t <ms> thread <name> page <address> waited <ms>`: one line per fault the
  release service answered (t on the log's clock, at the fault);
- `hitch: flip N took D ms (median M)`: perf-report.py's hitches; the frame is taken as the D ms
  before the line's time (the line is written at the flip's present). Only those of 40 ms or
  more count as long frames, as perf-report.py's count of them;
- `pace: flip N ... tick T` (`DS_PACE_TRACE=1`, every flip shown in the route's windows): when
  present, a second crossing with every frame of 40 ms or more from one flip's tick to the next
  (consecutive flips only), not only those the hitch lines name (a hitch needs 1.5x the median of
  the last 60 frames: at a 33 ms median, as at the level's load, a 45 ms frame is none);
- `memory pressure on` / `memory pressure off` (VRAM over ~90 % of its budget) and `images given
  back draining a slab` (a drain round): a long frame inside a pressure window, or one ending
  within 0.2 s of a drain, is marked as such (plan 2 task 1: most 3-4 vblank frames are those).

A fault "falls in" a long frame when its stop (from t to t + waited) overlaps the frame.

    python scripts/hold-faults.py <run folder or dsport.log> [--thread native-walk] [--all]

Prints per thread the faults, those in a long frame (and of those, in pressure), and the rule
of task 6 for the chosen thread (default native-walk): at least half of its faults in a long
frame. --all lists every fault of the thread with its frame.
"""
import bisect
import re
import sys
from collections import defaultdict
from pathlib import Path

LINE = re.compile(r"^\[\s*([\d.]+)\]\[([^\]]+)\] \w: (.*)$")
FAULT = re.compile(r"^held page fault: t ([\d.]+) thread (\S+) page (0x[0-9a-f]+) waited ([\d.]+)")
HITCH = re.compile(r"^hitch: flip (\d+) took (\d+) ms \(median (\d+)\)")
PACE = re.compile(r"^pace: flip (\d+) .*? tick ([\d.]+) ")
ROUTE = re.compile(r"^frames at (\S+ \S+): ")
LONG_MS = 40
DRAIN_NEAR_MS = 200.0


def parse(lines):
    """(faults, frames, pressure windows, drains, route windows' ends, paced frames) from the
    log's lines. faults: (t ms, thread, page, waited ms); frames: (start ms, end ms, flip, ms) of
    the hitches of LONG_MS or more; pressure: (start, end) in ms; drains: times in ms; paced
    frames: as frames, from the `pace:` lines' ticks (empty without them); the pace lines' span
    (first tick, last tick) or None."""
    faults, frames, pressure, drains, windows, paced = [], [], [], [], [], []
    tick = None
    first_tick = None
    on = None
    last = 0.0
    for line in lines:
        m = LINE.match(line)
        if not m:
            continue
        t, text = float(m.group(1)), m.group(3)
        last = t
        f = FAULT.match(text)
        if f:
            faults.append((float(f.group(1)), f.group(2), int(f.group(3), 16), float(f.group(4))))
            continue
        pc = PACE.match(text)
        if pc:
            n, tk = int(pc.group(1)), float(pc.group(2))
            if tick and tick[0] + 1 == n and tk - tick[1] >= LONG_MS:
                paced.append((tick[1], tk, n, tk - tick[1]))
            tick = (n, tk)
            if first_tick is None:
                first_tick = tk
            continue
        h = HITCH.match(text)
        if h:
            ms = int(h.group(2))
            if ms >= LONG_MS:
                frames.append((t - ms, t, int(h.group(1)), ms))
            continue
        if "memory pressure on" in text:
            if on is None:
                on = t
            continue
        if "memory pressure off" in text:
            if on is not None:
                pressure.append((on, t))
                on = None
            continue
        if "images given back draining a slab" in text:
            drains.append(t)
            continue
        r = ROUTE.match(text)
        if r:
            windows.append((t, r.group(1)))
    if on is not None:
        pressure.append((on, last))
    frames.sort()
    drains.sort()
    paced.sort()
    span = (first_tick, tick[1]) if tick else None
    return faults, frames, pressure, drains, windows, paced, span


def frame_of(frames, t0, t1):
    """The long frame overlapping [t0, t1], or None (frames sorted by start)."""
    i = bisect.bisect_right(frames, (t1, float("inf")))
    for k in range(i - 1, max(-1, i - 8), -1):
        a, b = frames[k][0], frames[k][1]
        if a <= t1 and b >= t0:
            return frames[k]
    return None


def in_pressure(pressure, drains, frame):
    """'pressure' if the frame lies in a pressure window, 'drain' if it ends within
    DRAIN_NEAR_MS after a drain round (outside a window), else ''."""
    a, b = frame[0], frame[1]
    if any(p0 <= b and p1 >= a for p0, p1 in pressure):
        return "pressure"
    i = bisect.bisect_right(drains, b)
    if i > 0 and b - drains[i - 1] <= DRAIN_NEAR_MS:
        return "drain"
    return ""


def cross(faults, frames, pressure, drains):
    """Per thread: [faults, in a long frame, of those in pressure or after a drain, waited ms in
    all, the longest wait], and the rows (fault, frame or None, mark)."""
    by = defaultdict(lambda: [0, 0, 0, 0.0, 0.0])
    rows = []
    for fl in faults:
        t, thread, _, w = fl
        fr = frame_of(frames, t, t + w)
        mark = in_pressure(pressure, drains, fr) if fr else ""
        s = by[thread]
        s[0] += 1
        s[1] += fr is not None
        s[2] += bool(fr) and bool(mark)
        s[3] += w
        s[4] = max(s[4], w)
        rows.append((fl, fr, mark))
    return dict(by), rows


def rule(stats, thread):
    """Task 6's rule: at least half of the thread's faults in a long frame (none: False)."""
    s = stats.get(thread)
    return bool(s) and s[0] > 0 and 2 * s[1] >= s[0]


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    thread = "native-walk"
    if "--thread" in argv:
        thread = argv[argv.index("--thread") + 1]
        args = [a for a in args if a != thread]
    if not args:
        print(__doc__)
        return 2
    p = Path(args[0])
    if p.is_dir():
        p = p / "dsport.log"
    if not p.is_file():
        p = Path(__file__).resolve().parent.parent / "local-data" / "runs" / args[0] / "dsport.log"
    lines = p.read_text(encoding="utf-8", errors="replace").splitlines()
    faults, frames, pressure, drains, windows, paced, span = parse(lines)
    stats, rows = cross(faults, frames, pressure, drains)
    print(f"{p.parent.name}: {len(faults)} faults, {len(frames)} frames of {LONG_MS} ms or more, "
          f"pressure {sum(b - a for a, b in pressure) / 1000:.0f} s in {len(pressure)} windows, {len(drains)} drain rounds")
    if windows:
        print(f"  route windows: the first ends at {windows[0][0] / 1000:.1f} s ({windows[0][1]}), the last at {windows[-1][0] / 1000:.1f} s")
    print("  thread: faults, in a long frame (of those in pressure or after a drain), waited ms in all, the longest")
    for th, s in sorted(stats.items(), key=lambda x: -x[1][0]):
        print(f"  {th}: {s[0]}, {s[1]} ({s[2]}), {s[3]:.1f}, {s[4]:.2f}")
    mine = [r for r in rows if r[0][1] == thread]
    if mine:
        ts = [r[0][0] / 1000 for r in mine]
        print(f"  {thread}: faults from {min(ts):.1f} to {max(ts):.1f} s")
    s = stats.get(thread, [0, 0])
    print(f"  rule (at least half of {thread}'s faults in a frame of {LONG_MS} ms or more): "
          f"{s[1]} of {s[0]} -> {'prototype' if rule(stats, thread) else 'no prototype'}")
    if "--all" in argv:
        for (t, th, page, w), fr, mark in mine:
            where = f"frame flip {fr[2]} {fr[3]} ms ending {fr[1] / 1000:.3f} s {mark}" if fr else "-"
            print(f"    {t / 1000:9.3f} s page {page:#x} waited {w:6.2f} ms  {where}")
    if span:
        # (Only the faults inside the paced span: the `pace:` lines start at the route's first window.)
        lo, hi = span
        inside = [f for f in faults if lo <= f[0] <= hi]
        ps, prow = cross(inside, paced, pressure, drains)
        print(f"  every frame (pace lines, {lo / 1000:.1f}-{hi / 1000:.1f} s): {len(paced)} frames of {LONG_MS} ms or more")
        for th, s in sorted(ps.items(), key=lambda x: -x[1][0]):
            print(f"  {th}: {s[0]}, {s[1]} ({s[2]})")
        s = ps.get(thread, [0, 0])
        print(f"  rule with every frame: {s[1]} of {s[0]} -> {'prototype' if rule(ps, thread) else 'no prototype'}")
        if "--all" in argv:
            for (t, th, page, w), fr, mark in prow:
                if th == thread:
                    where = f"frame flip {fr[2]} {fr[3]:.1f} ms ending {fr[1] / 1000:.3f} s {mark}" if fr else "-"
                    print(f"    {t / 1000:9.3f} s page {page:#x} waited {w:6.2f} ms  {where}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
