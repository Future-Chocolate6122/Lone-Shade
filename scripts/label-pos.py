#!/usr/bin/env python3
"""Where a watched label's write falls in the executor's work (`DS_NATIVE_LABEL_WATCH=<addr>`
with a submit timeline, `native timeline <n>`): for each flip, the graphics draws and dispatches
run after the label's last write and before the flip ends, and the work the waits on that value
pass after (docs/perf/metodologia-rediseno.md, step 1c).

    python scripts/label-pos.py <run folder or dsport.log>
"""
import re
import statistics
import sys
from pathlib import Path

WORK = re.compile(r"work so far: gfx draws (\d+), gfx dispatches (\d+), compute dispatches (\d+)")
WRITE = re.compile(r"label (0x[0-9a-f]+) at flip (\d+): a CP write by queue (0x[0-9a-f]+): \[([0-9a-f]+)")
END = re.compile(r"label watch: flip (\d+) ends")
WAIT = re.compile(r"label (0x[0-9a-f]+) at flip (\d+): queue (0x[0-9a-f]+) passes its wait \(function \d+, reference (0x[0-9a-f]+)")


def main():
    path = Path(sys.argv[1])
    log = path / "dsport.log" if path.is_dir() else path
    writes = {}  # flip -> (value, work) of its last write
    ends = {}  # flip -> work
    waits = {}  # value -> [(queue, flip, work)]
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        w = WORK.search(line)
        if not w:
            continue
        work = tuple(int(x) for x in w.groups())
        m = WRITE.search(line)
        if m:
            writes[int(m.group(2))] = (int(m.group(4), 16), work)
            continue
        m = END.search(line)
        if m:
            ends[int(m.group(1))] = work
            continue
        m = WAIT.search(line)
        if m:
            waits.setdefault(int(m.group(4), 16), []).append((m.group(3), int(m.group(2)), work))
    after, frame, first_compute = [], [], []
    for f, (val, work) in sorted(writes.items()):
        if f not in ends or f - 1 not in ends:
            continue
        e, b = ends[f], ends[f - 1]
        after.append((e[0] - work[0], e[1] - work[1]))
        frame.append((e[0] - b[0], e[1] - b[1], e[2] - b[2]))
        # (The compute queues' first waits on this value: in which flip, after how much graphics.)
        cw = [x for x in waits.get(val, []) if x[0] != "0xffffffff"]
        if cw:
            q, wf, ww = cw[0]
            first_compute.append((wf - f, ww[0] - work[0], ww[1] - work[1]))
    if not after:
        sys.exit("no flips with the label's write and both flip ends (DS_NATIVE_LABEL_WATCH and native timeline)")
    med = lambda v: statistics.median(v)
    print(f"{len(after)} flips with the label written")
    print(f"  graphics work in the flip: draws {med([x[0] for x in frame]):.0f}, dispatches {med([x[1] for x in frame]):.0f}; compute dispatches {med([x[2] for x in frame]):.0f}")
    print(f"  after the label's last write until the flip: draws median {med([x[0] for x in after]):.0f} (max {max(x[0] for x in after)}), dispatches median {med([x[1] for x in after]):.0f} (max {max(x[1] for x in after)})")
    print(f"  flips with no graphics work after it: {sum(1 for x in after if x == (0, 0))} of {len(after)}")
    if first_compute:
        print(f"  the compute queues' first wait on its value: flips later {sorted(set(x[0] for x in first_compute))}, graphics run between: draws median {med([x[1] for x in first_compute]):.0f}, dispatches {med([x[2] for x in first_compute]):.0f}")


if __name__ == "__main__":
    main()
