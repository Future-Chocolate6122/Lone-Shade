#!/usr/bin/env python3
"""Each level's load in route sessions run with DS_IO_LOG=1: its reads, what the reading thread did,
the files slow to open and the waits for shaders (a load with many of these is not a fair measure).

    python scripts/load-times.py <run folder>...
"""
import pathlib
import re
import sys

for run in sys.argv[1:]:
    marks, io, waits = [], [], []
    for line in (pathlib.Path(run) / "dsport.log").open(encoding="utf-8", errors="replace"):
        m = re.match(r"^\[\s*([\d.]+)\]", line)
        if not m:
            continue
        t = float(m[1]) / 1000
        x = re.search(r"dsport-route: level (\S+)", line)
        if x:
            marks.append([t, x[1], None])
        elif re.search(r"dsport-frames: \S+ load", line) and marks and marks[-1][2] is None:
            marks[-1][2] = t
        x = re.search(r"hitch: flip.*?pipeline wait (\d+) ms", line)
        if x and int(x[1]) >= 100:
            waits.append((t, int(x[1])))
        x = re.search(r"io: \d+ submissions, (\d+) reads, ([\d.]+) MiB in .*busy .*?(\d+)%; waiting .*?\](?:; opening (\d+) ms, (\d+) over)?", line)
        if x:
            io.append((t, *(float(v or 0) for v in x.groups())))
    print(f"== {pathlib.Path(run).name}")
    for a, name, b in marks:
        if b is None:
            print(f"   {name}: not loaded")
            continue
        w = [v for v in io if a <= v[0] <= b + 1]
        s = [sum(v[i] for v in w) for i in range(1, 6)]
        print(f"   {name}: {b - a:5.1f} s | {s[0]:.0f} reads, {s[1]:.0f} MiB | reader busy {s[2] / 100:.1f} s, {s[3] / 1000:.1f} of them opening ({s[4]:.0f} files over 1 ms) | shader waits {sum(v for t, v in waits if a <= t <= b) / 1000:.1f} s")
