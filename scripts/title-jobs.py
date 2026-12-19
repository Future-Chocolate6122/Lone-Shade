#!/usr/bin/env python3
"""The title's jobs while it makes the frame's second part (after its long stop, timeline-stats.py):
from a submit timeline (`native timeline <n>`) and the jobs' trace (`jobtrace on`, `jobtrace off`).

    python scripts/title-jobs.py <run folder> [--show <frames>]

For the part of each frame from the title going on to its last hand-over: its length, how many
workers run jobs at a time, each function's jobs, time and longest, and the time when it alone
runs (the chain the others wait for); the time in which no job runs.
"""
import argparse
import bisect
import collections
import re
import statistics
from pathlib import Path

LINE = re.compile(r"^\[\s*([\d.]+)\]")
HAND = re.compile(r"submit timeline: the title hands over queue (0x[0-9a-f]+) \((\d+) dwords\)")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("run")
    p.add_argument("--show", type=int, default=0)
    a = p.parse_args()
    run = Path(a.run)
    hands = []
    for line in open(run / "dsport.log", encoding="utf-8", errors="replace"):
        m = HAND.search(line)
        if m:
            hands.append((float(LINE.match(line)[1]), int(m[1], 16), int(m[2])))
    starts = [i for i, h in enumerate(hands) if h[1] == 0x20 and h[2] == 84]
    last, jobs = {}, []
    for line in open(run / "jobtrace.txt", encoding="utf-8"):
        t, tid, f, job = line.rstrip("\n").split("\t")
        t = float(t) / 1000
        if tid in last:
            t0, f0, j0 = last.pop(tid)
            jobs.append((t0, t, f0, tid, j0))
        if f != "-":
            last[tid] = (t, f + ("*" if int(job, 16) & 1 else ""), int(job, 16) & ~1)
    jobs.sort()
    jt = [j[0] for j in jobs]
    parts = []
    for x, y in zip(starts, starts[1:]):
        f = [h[0] for h in hands[x:y]]
        if len(f) > 2 and f[0] > jobs[0][0] and f[-1] < jobs[-1][0]:
            g, i = max((f[i + 1] - f[i], i) for i in range(len(f) - 1))
            parts.append((f[i + 1], f[-1], g, hands[y][0] - f[0], f))
    n = len(parts)
    print(f"{n} frames: frame {statistics.median(q[3] for q in parts):.2f} ms, stop {statistics.median(q[2] for q in parts):.2f}, part 2 {statistics.median(q[1] - q[0] for q in parts):.2f}")
    width, total, count, longest, alone = (collections.Counter() for _ in range(5))
    for k, (t0, t1, _, _, hs) in enumerate(parts):
        mine = [j for j in jobs[max(0, bisect.bisect_left(jt, t0 - 60)):bisect.bisect_left(jt, t1)] if j[1] > t0]
        edges = sorted({t0, t1, *(min(max(x, t0), t1) for j in mine for x in j[:2])})
        for u, v in zip(edges, edges[1:]):
            on = [j for j in mine if j[0] <= u and j[1] >= v]
            width[len(on)] += v - u
            if len(on) == 1:
                alone[on[0][2]] += v - u
        for j in mine:
            d = min(j[1], t1) - max(j[0], t0)
            total[j[2]] += d
            count[j[2]] += 1
            longest[j[2]] = max(longest[j[2]], d)
        if k < a.show:
            print(f"part 2 at {t0:.2f}, {t1 - t0:.2f} ms; hand-overs at " + " ".join(f"{h - t0:.1f}" for h in hs if h >= t0))
            for j in mine:
                if j[1] - j[0] > 0.15:
                    print(f"  {j[0] - t0:7.2f} - {j[1] - t0:7.2f} ({j[1] - j[0]:6.2f})  {j[3]:>6}  {j[2]}")
    print("workers running jobs, ms a frame: " + ", ".join(f"{k}: {v / n:.2f}" for k, v in sorted(width.items())))
    print(f"{'function (*: going on after a wait)':38} {'jobs':>7} {'ms':>7} {'longest':>8} {'alone ms':>9}  (a frame)")
    for f, v in sorted(total.items(), key=lambda x: -(alone[x[0]] + x[1] / 10))[:26]:
        print(f"{f:38} {count[f] / n:7.1f} {v / n:7.2f} {longest[f]:8.2f} {alone[f] / n:9.2f}")


if __name__ == "__main__":
    main()
