#!/usr/bin/env python3
"""The title's frames from a submit timeline (`native timeline <n>`, `DS_NATIVE_SUBMIT_TIMELINE`),
in numbers over all of them (docs/perf/metodologia-rediseno.md, step 1).

For each frame (from one hand-over of queue 0x20 of 84 dwords, the frame's first, to the next):
the title's longest stop between two hand-overs, and what it waited for: the GPU's last
"submission N of queue Q done" before it went on (the queue, and how long before), that
submission's hand-over, the executor's recording of it ("submission recorded") and its end on
the GPU. Its parts: the hand-over to the recording (the port: walk, executor), the recording to
its end on the GPU (the GPU, behind what was queued before), the end to the title going on.

    python scripts/timeline-stats.py <run folder or dsport.log> [--rows]
"""
import re
import statistics
import sys
from pathlib import Path

LINE = re.compile(r"^\[\s*([\d.]+)\]\[([^\]]+)\] \w: (.*)$")
HAND = re.compile(r"submit timeline: the title hands over queue (0x[0-9a-f]+) \((\d+) dwords\)")
REC = re.compile(r"timeline: queue (0x[0-9a-f]+) submission recorded")
DONE = re.compile(r"submission (\d+) of queue (0x[0-9a-f]+) done")


def q(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(p * (len(v) - 1) + 0.5))] if v else float("nan")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    rows_out = "--rows" in sys.argv
    path = Path(args[0])
    log = path / "dsport.log" if path.is_dir() else path
    ev = []  # (ms, kind, queue, extra)
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        m = LINE.match(line)
        if not m:
            continue
        t, text = float(m.group(1)), m.group(3)
        h = HAND.search(text)
        if h:
            ev.append((t, "hand", h.group(1), int(h.group(2))))
            continue
        r = REC.search(text)
        if r:
            ev.append((t, "rec", r.group(1), 0))
            continue
        if "the GPU passed" in text:
            for d in DONE.finditer(text):
                ev.append((t, "done", d.group(2), int(d.group(1))))
    ev.sort(key=lambda e: e[0])
    starts = [i for i, e in enumerate(ev) if e[1] == "hand" and e[2] == "0x20" and e[3] == 84]
    rows = []
    for a, b in zip(starts, starts[1:]):
        fr = ev[a:b]
        hands = [e for e in fr if e[1] == "hand"]
        if len(hands) < 3 or fr[-1][0] - fr[0][0] > 200:
            continue
        gaps = [(hands[i + 1][0] - hands[i][0], i) for i in range(len(hands) - 1)]
        g, gi = max(gaps)
        g0, resume = hands[gi][0], hands[gi + 1][0]
        done = [e for e in fr if e[1] == "done" and e[0] <= resume]
        last = done[-1] if done else None
        row = {"frame_ms": ev[b][0] - fr[0][0], "stop_ms": g, "stop_at_ms": g0 - fr[0][0], "part1_hands": gi + 1}
        if last:
            qq = last[2]
            # (That queue's last hand-over before the stop, and its recording after it.)
            hq = [e for e in hands[: gi + 1] if e[2] == qq]
            rq = [e for e in fr if e[1] == "rec" and e[2] == qq and e[0] <= last[0]]
            row.update({"queue": qq, "done_to_resume_ms": resume - last[0]})
            if hq and rq:
                row.update({"hand_to_rec_ms": rq[-1][0] - hq[-1][0], "rec_to_done_ms": last[0] - rq[-1][0]})
        rows.append(row)
    if not rows:
        sys.exit("no frames in the timeline (native timeline <n>)")
    if rows_out:
        for r in rows:
            print({k: (round(v, 2) if isinstance(v, float) else v) for k, v in r.items()})
    print(f"{len(rows)} frames")
    for k in ("frame_ms", "stop_ms", "stop_at_ms", "hand_to_rec_ms", "rec_to_done_ms", "done_to_resume_ms"):
        v = [r[k] for r in rows if k in r]
        if v:
            print(f"  {k:18} median {statistics.median(v):6.2f}  p10 {q(v, .1):6.2f}  p90 {q(v, .9):6.2f}  ({len(v)})")
    qs = {}
    for r in rows:
        if "queue" in r:
            qs[r["queue"]] = qs.get(r["queue"], 0) + 1
    print("  the title went on after the GPU's end of queue: " + ", ".join(f"{k} {v}" for k, v in sorted(qs.items(), key=lambda x: -x[1])))


if __name__ == "__main__":
    main()
