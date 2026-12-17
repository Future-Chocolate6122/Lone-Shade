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
import bisect
import re
import statistics
import sys
from pathlib import Path

LINE = re.compile(r"^\[\s*([\d.]+)\]\[([^\]]+)\] \w: (.*)$")
SPANS_REF = re.compile(r"the GPU's spans by submission, \d+ of them .*the executor's clock (\d+) ns at the log's ([\d.]+) ms")
SPAN = re.compile(r"the GPU ran value (\d+) from (\d+) to (\d+), submitted at (\d+)(?:; its first command buffer from (\d+), (\d+) command buffers, the ring's (\d+) bytes)?")
CAL = re.compile(r"submit timeline: the GPU's clock (\d+) ns at the executor's clock (\d+) ns")
HAND = re.compile(r"submit timeline: the title hands over queue (0x[0-9a-f]+) \((\d+) dwords\)")
REC = re.compile(r"timeline: queue (0x[0-9a-f]+) submission recorded")
DONE = re.compile(r"submission (\d+) of queue (0x[0-9a-f]+) done")
WALKED = re.compile(r"submit timeline: flip \d+: at [\d.]+ ms .*?walked ([\d.]+) ms.*; queue (0x[0-9a-f]+), \d+ buffers")


def submitted_split(cspans, hand_t, f0, f1):
    """`idle_submitted_ms` again on the paired clocks (`sub_cal_ms`), split by the stamp at the
    top of each submission's first command buffer: the GPU on the submission's leading command
    buffers before the executor's (`sub_lead_ms`: the stamp's, the records' ring's copy, the
    zeroing of pages just bound), and the GPU with nothing of it started (`sub_wait_ms`), that
    part as the submission came before the GPU ran out of work (`sub_wait_queued_ms`: the queue's
    turn from one submission to the next) or after (`sub_wait_wake_ms`: the GPU woken by it)."""
    out = {"sub_cal_ms": 0.0, "sub_lead_ms": 0.0, "sub_wait_ms": 0.0, "sub_wait_queued_ms": 0.0, "sub_wait_wake_ms": 0.0, "sub_gaps": 0, "sub_queued_gaps": 0, "sub_wake_gaps": 0, "sub_ring_kib": 0.0}
    c = f0
    for a, e, sub, pre, ring in cspans:
        if e <= f0 or a >= f1:
            continue
        if a > c and sub is not None:
            h = max((x for x in hand_t if x <= sub), default=c)
            t_end = min(max(h, c), a)
            p_end = min(max(sub, t_end), a)
            if a > p_end:
                out["sub_cal_ms"] += a - p_end
                out["sub_gaps"] += 1
                out["sub_ring_kib"] += ring / 1024
                x = a if pre is None else min(max(pre, p_end), a)
                out["sub_lead_ms"] += a - x
                out["sub_wait_ms"] += x - p_end
                k = "queued" if sub <= c else "wake"
                out["sub_wait_" + k + "_ms"] += x - p_end
                out["sub_" + k + "_gaps"] += 1
        c = max(c, e)
    return out


def q(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(p * (len(v) - 1) + 0.5))] if v else float("nan")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    rows_out = "--rows" in sys.argv
    path = Path(args[0])
    log = path / "dsport.log" if path.is_dir() else path
    ev = []  # (ms, kind, queue, extra)
    # (The GPU's spans in the log's ms: the executor's clock to the log's by the reference line, the
    # GPU's clock to the executor's by the smallest start-minus-submission, as a submission never
    # starts before it is submitted.)
    spans, subs, raw, off_ms, cal = [], [], [], None, {}
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        m = LINE.match(line)
        if not m:
            continue
        t, text = float(m.group(1)), m.group(3)
        s = SPANS_REF.search(text)
        if s:
            off_ms = float(s.group(2)) - int(s.group(1)) / 1e6
            continue
        s = SPAN.search(text)
        if s:
            g = [int(x) if x is not None else None for x in s.groups()]
            raw.append((off_ms, g[1], g[2], g[3], g[4], g[6]))
            continue
        s = CAL.search(text)
        if s:
            cal.setdefault(off_ms, []).append((int(s.group(1)), int(s.group(2))))
            continue
        h = HAND.search(text)
        if h:
            ev.append((t, "hand", h.group(1), int(h.group(2))))
            continue
        r = REC.search(text)
        if r:
            ev.append((t, "rec", r.group(1), 0))
            continue
        w = WALKED.search(text)
        if w:
            ev.append((t, "walk", w.group(2), float(w.group(1))))
            continue
        if "the GPU passed" in text:
            for d in DONE.finditer(text):
                ev.append((t, "done", d.group(2), int(d.group(1))))
    ev.sort(key=lambda e: e[0])
    # (Each dump aligned on its own: the two clocks drift apart by a few ms a minute.)
    # (The same on the clocks paired by the executor (`Gpu::gpu_now_ns`) where the log has them,
    # for the split of `idle_submitted_ms` below: (start, end, submission, first command buffer's
    # start, the ring's bytes), in the log's ms.)
    cspans = []
    for o in {r[0] for r in raw if r[0] is not None}:
        part = [r for r in raw if r[0] == o]
        lag = min(a - sub for _, a, _, sub, _, _ in part)
        spans += [(o + (a - lag) / 1e6, o + (b - lag) / 1e6) for _, a, b, _, _, _ in part]
        subs += [(o + (a - lag) / 1e6, o + sub / 1e6) for _, a, _, sub, _, _ in part]
        pairs = sorted(cal.get(o, []))
        if len(pairs) >= 2:
            gs = [g for g, _ in pairs]

            def conv(t, pairs=pairs, gs=gs):
                # (The clocks' offset at t, linear between the pairs around it.)
                i = min(max(bisect.bisect_right(gs, t) - 1, 0), len(pairs) - 2)
                (g0, c0), (g1, c1) = pairs[i], pairs[i + 1]
                d = (c0 - g0) + ((c1 - g1) - (c0 - g0)) * (t - g0) / max(1, g1 - g0)
                return o + (t + d) / 1e6
            cspans += [(conv(a), conv(b), o + sub / 1e6 if sub else None, conv(pre) if pre else None, ring or 0) for _, a, b, sub, pre, ring in part]
    spans.sort()
    subs.sort()
    cspans.sort()
    hand_t = [e[0] for e in ev if e[1] == "hand"]
    walk_t = [e[0] for e in ev if e[1] == "walk"]
    rec_t = [e[0] for e in ev if e[1] == "rec"]
    sub_t_all = sorted(s for _, s in subs)

    def stage_at(x):
        # (Where the title's handed-over work waits at time x, by the counts of each step done:
        # not walked yet, walked and not recorded, recorded and not submitted.)
        n = lambda v: bisect.bisect_right(v, x)
        h, w, r = n(hand_t), n(walk_t), n(rec_t)
        if h > w:
            return "walk"
        if w > r:
            return "exec"
        return "record_submit"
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
        # (The second part: the title's hand-overs from going on to its last, the walk's end of that
        # last one after it, and the GPU's end of the frame after the walk's: the next frame's
        # going on, `gpu_tail_ms` below.)
        k = bisect.bisect_right(hand_t, hands[-1][0]) - 1
        row["_resume"] = resume
        row["part2_title_ms"] = hands[-1][0] - resume
        if 0 <= k < len(walk_t):
            row["_last_walk"] = walk_t[k]
            row["walk_tail_ms"] = walk_t[k] - hands[-1][0]
        if last:
            qq = last[2]
            # (That queue's last hand-over before the stop, and its recording after it.)
            hq = [e for e in hands[: gi + 1] if e[2] == qq]
            rq = [e for e in fr if e[1] == "rec" and e[2] == qq and e[0] <= last[0]]
            row.update({"queue": qq, "done_to_resume_ms": resume - last[0]})
            if hq and rq:
                row.update({"hand_to_rec_ms": rq[-1][0] - hq[-1][0], "rec_to_done_ms": last[0] - rq[-1][0]})
        # (The GPU over the frame: its busy time, and how long it stays idle from the title going
        # on until the GPU starts work again.)
        f0, f1 = fr[0][0], ev[b][0]
        inside = [(max(a, f0), min(e, f1)) for a, e in spans if e > f0 and a < f1]
        if spans and inside and spans[0][0] < f0 and spans[-1][1] > f1:
            busy, cur = 0.0, None
            for a, e in inside:
                if cur and a <= cur[1]:
                    cur = (cur[0], max(cur[1], e))
                else:
                    if cur:
                        busy += cur[1] - cur[0]
                    cur = (a, e)
            busy += cur[1] - cur[0]
            # (Each idle gap's cause: until the title's last hand-over before the next start's
            # submission, the title; from then to that submission, the port; from the submission
            # to the start, the GPU's own wait. The hand-over is a proxy: it need not be the one
            # whose work the next submission carries.)
            cause = {"title": 0.0, "port": 0.0, "submitted": 0.0}
            c = f0
            for a, e in [(a, e) for a, e in spans if e > f0 and a < f1]:
                if a > c:
                    sub_t = next((s for st, s in subs if st >= a), a)
                    h = max((x for x in hand_t if x <= sub_t), default=c)
                    t_end = min(max(h, c), a)
                    p_end = min(max(sub_t, t_end), a)
                    cause["title"] += t_end - c
                    cause["port"] += p_end - t_end
                    # (The port's part by step, sampled every 0.05 ms.)
                    x = t_end
                    while x < p_end:
                        k = "port_" + stage_at(x)
                        cause[k] = cause.get(k, 0.0) + min(0.05, p_end - x)
                        x += 0.05
                    cause["submitted"] += a - p_end
                c = max(c, e)
            row.update({"idle_title_ms": cause["title"], "idle_port_ms": cause["port"], "idle_submitted_ms": cause["submitted"]})
            if cspans:
                row.update(submitted_split(cspans, hand_t, f0, f1))
                # (`gpu_busy_ms` runs from the executor's start stamp of each submission to its
                # end: the leading command buffers before it, the records' ring's copy above all
                # (~2.3-2.5 ms a frame, runs 20261217-131427 to -140215), count there as idle.
                # With the paired clocks, the busy time with them: `gpu_busy_cal_ms`.)
                row["gpu_busy_cal_ms"] = busy + row["sub_lead_ms"]
            for k in ("walk", "exec", "record_submit"):
                row["idle_port_" + k + "_ms"] = cause.get("port_" + k, 0.0)
            prior_end = max((e for a, e in spans if a < resume), default=resume)
            nxt = [a for a, e in spans if a >= resume]
            def idle_in(x0, x1):
                got, c = 0.0, x0
                for a, e in sorted((max(a, x0), min(e, x1)) for a, e in spans if e > x0 and a < x1):
                    got += max(0.0, a - c)
                    c = max(c, e)
                return got + max(0.0, x1 - c)
            row.update({"gpu_busy_ms": busy, "gpu_idle_ms": (f1 - f0) - busy, "gpu_idle_in_stop_ms": idle_in(g0, resume), "gpu_idle_after_ms": idle_in(resume, f1), "gpu_idle_before_ms": idle_in(f0, g0)})
            # (The walk's part 2, step 1 of the action plan: its time on the submissions handed over
            # after the stop, and the GPU idle while it was on them.)
            p2 = [e for e in fr if e[1] == "walk"][gi + 1:]
            row["p2_walk_ms"] = sum(e[3] for e in p2)
            row["p2_idle_in_walk_ms"] = sum(idle_in(e[0] - e[3], e[0]) for e in p2)
            if nxt:
                row["gpu_idle_after_resume_ms"] = max(0.0, nxt[0] - max(resume, prior_end))
        rows.append(row)
    if not rows:
        sys.exit("no frames in the timeline (native timeline <n>)")
    def idle_between(x0, x1):
        got, c = 0.0, x0
        for a, e in sorted((max(a, x0), min(e, x1)) for a, e in spans if e > x0 and a < x1):
            got += max(0.0, a - c)
            c = max(c, e)
        return got + max(0.0, x1 - c)

    for r0, r1 in zip(rows, rows[1:]):
        if "_last_walk" in r0 and 0 < r1["_resume"] - r0["_last_walk"] < 100:
            r0["gpu_tail_ms"] = r1["_resume"] - r0["_last_walk"]
            # (The GPU's idle time in the second part: its first 3 ms, until the walk's last, and
            # from then to the next frame's going on.)
            if spans:
                s, w, n = r0["_resume"], r0["_last_walk"], r1["_resume"]
                r0["idle_p2_first3_ms"] = idle_between(s, min(s + 3, w))
                r0["idle_p2_to_walk_end_ms"] = idle_between(min(s + 3, w), w)
                r0["idle_after_walk_end_ms"] = idle_between(w, n)
    for r in rows:
        r.pop("_resume", None)
        r.pop("_last_walk", None)
    if rows_out:
        for r in rows:
            print({k: (round(v, 2) if isinstance(v, float) else v) for k, v in r.items()})
    print(f"{len(rows)} frames")
    for k in ("frame_ms", "stop_ms", "stop_at_ms", "part2_title_ms", "walk_tail_ms", "gpu_tail_ms", "idle_p2_first3_ms", "idle_p2_to_walk_end_ms", "idle_after_walk_end_ms", "hand_to_rec_ms", "rec_to_done_ms", "done_to_resume_ms", "gpu_busy_ms", "gpu_busy_cal_ms", "gpu_idle_ms", "gpu_idle_before_ms", "gpu_idle_in_stop_ms", "gpu_idle_after_ms", "gpu_idle_after_resume_ms", "p2_walk_ms", "p2_idle_in_walk_ms", "idle_title_ms", "idle_port_ms", "idle_port_walk_ms", "idle_port_exec_ms", "idle_port_record_submit_ms", "idle_submitted_ms", "sub_cal_ms", "sub_lead_ms", "sub_wait_ms", "sub_wait_queued_ms", "sub_wait_wake_ms", "sub_gaps", "sub_queued_gaps", "sub_wake_gaps", "sub_ring_kib"):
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
