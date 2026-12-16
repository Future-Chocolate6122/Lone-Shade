#!/usr/bin/env python3
"""Reads a Nsight Systems trace of the game (perf-run.ps1 -Nsys) and says where a frame's time goes.

The GPU's busy time is the union of its workloads (one per command buffer, timed on the GPU).
Each gap between workloads is put down to what the next workload waited for:

- submission: its vkQueueSubmit came after the gap began (the GPU waited for the port to record
  and submit; the time from the gap's start to the submit call's end);
- after submission: it was submitted before or during the gap but began later (a semaphore it
  waited on, another queue's work, or the driver's latency).

Frames are the presents (vkQueuePresentKHR). Also each thread's time in the Vulkan calls that
block (waits, submits, presents).

    python scripts/nsys-vk.py <run folder, .nsys-rep or .sqlite> [--gap-us 20]
"""
import argparse
import bisect
import collections
import os
import sqlite3
import statistics
import subprocess
import sys


def find_nsys():
    if os.environ.get('NSYS_EXE'):
        return os.environ['NSYS_EXE']
    base = os.path.join(os.environ.get('ProgramFiles', r'C:\Program Files'), 'NVIDIA Corporation')
    dirs = sorted(d for d in os.listdir(base) if d.startswith('Nsight Systems')) if os.path.isdir(base) else []
    if not dirs:
        sys.exit('nsys.exe not found (set NSYS_EXE)')
    return os.path.join(base, dirs[-1], 'target-windows-x64', 'nsys.exe')


def sqlite_of(path):
    if os.path.isdir(path):
        reps = sorted(f for f in os.listdir(path) if f.endswith('.nsys-rep'))
        if not reps:
            sys.exit(f'no .nsys-rep in {path}')
        path = os.path.join(path, reps[-1])
    if path.endswith('.sqlite'):
        return path
    out = path[:-len('.nsys-rep')] + '.sqlite'
    if not os.path.exists(out):
        subprocess.run([find_nsys(), 'export', '--type', 'sqlite', '--output', out, path], check=True, stdout=subprocess.DEVNULL)
    return out


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(p / 100 * len(v)))] if v else 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('path')
    ap.add_argument('--gap-us', type=float, default=20, help='gaps shorter than this count as busy')
    a = ap.parse_args()
    db = sqlite3.connect(sqlite_of(a.path))
    s = dict(db.execute('select id, value from StringIds'))
    names = {}
    try:
        for tid, nid in db.execute('select globalTid, nameId from ThreadNames'):
            names[tid] = s.get(nid, str(tid))
    except sqlite3.Error:
        pass

    api = db.execute('select start, end, correlationId, nameId, globalTid from VULKAN_API').fetchall()
    submit_by_corr = {}
    presents = []
    blocking = collections.defaultdict(lambda: collections.Counter())
    for st, en, corr, nid, tid in api:
        nm = s.get(nid, '?')
        if nm.startswith('vkQueueSubmit') and corr is not None:
            submit_by_corr[corr] = (st, en, tid)
        if nm == 'vkQueuePresentKHR':
            presents.append(st)
        if any(k in nm for k in ('Wait', 'Submit', 'Present', 'Acquire')):
            blocking[names.get(tid, tid)][nm] += en - st
    wl = db.execute('select start, end, correlationId from VULKAN_WORKLOAD order by start').fetchall()
    if not wl:
        sys.exit('no GPU workloads in the trace')
    t0, t1 = wl[0][0], max(w[1] for w in wl)
    span = t1 - t0
    gap_min = a.gap_us * 1e3

    # The GPU's busy intervals, and each gap's cause.
    busy = 0
    gaps = []  # (start, end, cause, wait_ns)
    cur_s, cur_e = wl[0][0], wl[0][1]
    for st, en, corr in wl[1:]:
        if st <= cur_e + gap_min:
            cur_e = max(cur_e, en)
            continue
        busy += cur_e - cur_s
        sub = submit_by_corr.get(corr)
        if sub and sub[1] > cur_e:
            cause = 'submission'
        elif sub:
            cause = 'after submission'
        else:
            cause = 'unmatched'
        gaps.append((cur_e, st, cause))
        cur_s, cur_e = st, en
    busy += cur_e - cur_s

    print(f'traced {span / 1e9:.2f} s, {len(wl)} GPU workloads, {len(submit_by_corr)} submissions matched')
    print(f'GPU busy {100 * busy / span:.1f} %, idle {100 * (1 - busy / span):.1f} % (gaps under {a.gap_us:g} us count as busy)')
    by = collections.Counter()
    for g0, g1, c in gaps:
        by[c] += g1 - g0
    for c, ns in by.most_common():
        print(f'  idle waiting for {c}: {100 * ns / span:.1f} % ({sum(1 for g in gaps if g[2] == c)} gaps)')

    presents = sorted(p for p in presents if t0 <= p <= t1)
    if len(presents) > 2:
        frames = []
        starts = [g[0] for g in gaps]
        for f0, f1 in zip(presents, presents[1:]):
            d = f1 - f0
            idle = collections.Counter()
            i = bisect.bisect_left(starts, f0)
            while i < len(gaps) and gaps[i][0] < f1:
                g0, g1, c = gaps[i]
                idle[c] += min(g1, f1) - max(g0, f0)
                i += 1
            frames.append((d, idle))
        ds = [f[0] / 1e6 for f in frames]
        print(f'\nframes (presents): {len(frames)}, ms median {statistics.median(ds):.1f}, p90 {pct(ds, 90):.1f}; '
              f'{1e3 / statistics.mean(ds):.1f} fps')
        for c in ('submission', 'after submission', 'unmatched'):
            v = [f[1][c] / 1e6 for f in frames]
            if any(v):
                print(f'  GPU idle a frame waiting for {c}: median {statistics.median(v):.1f} ms, mean {statistics.mean(v):.1f}')
        bz = [(f[0] - sum(f[1].values())) / 1e6 for f in frames]
        print(f'  GPU busy a frame: median {statistics.median(bz):.1f} ms, mean {statistics.mean(bz):.1f}')

    print('\nblocking Vulkan calls by thread (ms a second):')
    rows = []
    for th, c in blocking.items():
        for nm, ns in c.items():
            rows.append((ns, th, nm))
    for ns, th, nm in sorted(rows, reverse=True)[:15]:
        print(f'  {ns / span * 1e3:8.1f}  {th}  {nm}')


if __name__ == '__main__':
    main()
