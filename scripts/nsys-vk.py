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

    python scripts/nsys-vk.py <run folder, .nsys-rep or .sqlite> [--gap-us 20] [--cpu]

--cpu (a trace taken as administrator: CPU samples and thread switches): the port's threads
running while the GPU waited for a submission, and their busiest functions, named through
Windows' dbghelp and the build's PDB (the build must be the one traced).
"""
import argparse
import ctypes
import ctypes.wintypes
import random
import re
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


class Symbols:
    """dsport.exe's functions by address, through Windows' dbghelp and the build's PDB (nsys leaves
    the samples of a Rust build unnamed). Its load address is found as the one that puts nearly all
    sampled addresses inside a function."""

    def __init__(self, exe):
        wt = ctypes.wintypes
        self.dbg = d = ctypes.WinDLL("dbghelp.dll")

        class SymbolInfo(ctypes.Structure):
            _fields_ = [("SizeOfStruct", wt.ULONG), ("TypeIndex", wt.ULONG), ("Reserved", ctypes.c_uint64 * 2), ("Index", wt.ULONG),
                        ("Size", wt.ULONG), ("ModBase", ctypes.c_uint64), ("Flags", wt.ULONG), ("Value", ctypes.c_uint64),
                        ("Address", ctypes.c_uint64), ("Register", wt.ULONG), ("Scope", wt.ULONG), ("Tag", wt.ULONG),
                        ("NameLen", wt.ULONG), ("MaxNameLen", wt.ULONG), ("Name", ctypes.c_char * 2000)]
        self.SymbolInfo = SymbolInfo
        d.SymInitialize.argtypes = [wt.HANDLE, ctypes.c_char_p, wt.BOOL]
        d.SymLoadModuleEx.restype = ctypes.c_uint64
        d.SymLoadModuleEx.argtypes = [wt.HANDLE, wt.HANDLE, ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint64, wt.DWORD, ctypes.c_void_p, wt.DWORD]
        d.SymFromAddr.argtypes = [wt.HANDLE, ctypes.c_uint64, ctypes.POINTER(ctypes.c_uint64), ctypes.POINTER(SymbolInfo)]
        self.h = wt.HANDLE(0x5D5)
        self.pref = 0x140000000
        self.cache = {}
        d.SymSetOptions(0x2 | 0x10)  # undecorated names, line numbers
        if not d.SymInitialize(self.h, os.path.dirname(exe).encode(), False) or not d.SymLoadModuleEx(self.h, None, exe.encode(), None, self.pref, 0, None, 0):
            raise OSError(f"dbghelp could not load {exe}")

    def at(self, rva):
        """(name, offset in it, its size), or (None, None, 0)."""
        if rva not in self.cache:
            si = self.SymbolInfo()
            si.SizeOfStruct, si.MaxNameLen = 88, 1999
            off = ctypes.c_uint64()
            ok = self.dbg.SymFromAddr(self.h, self.pref + rva, ctypes.byref(off), ctypes.byref(si))
            self.cache[rva] = (si.Name.decode("utf-8", "replace"), off.value, si.Size) if ok else (None, None, 0)
        return self.cache[rva]

    def line(self, rva):
        """(file, line) of an address, or None."""
        class Line64(ctypes.Structure):
            _fields_ = [("SizeOfStruct", ctypes.c_ulong), ("Key", ctypes.c_void_p), ("LineNumber", ctypes.c_ulong),
                        ("FileName", ctypes.c_char_p), ("Address", ctypes.c_uint64)]
        ln, disp = Line64(), ctypes.c_ulong()
        ln.SizeOfStruct = ctypes.sizeof(Line64)
        if not self.dbg.SymGetLineFromAddr64(self.h, ctypes.c_uint64(self.pref + rva), ctypes.byref(disp), ctypes.byref(ln)):
            return None
        return os.path.basename(ln.FileName.decode("utf-8", "replace")), ln.LineNumber

    def base_for(self, ips):
        random.seed(1)
        smp = random.sample(ips, min(300, len(ips)))
        lo = min(ips)
        inside = lambda r: bool(r[0]) and r[2] > 0 and r[1] < r[2]
        return max((sum(inside(self.at(ip - b)) for ip in smp), b) for b in range((lo - 0x800000) & ~0xFFFF, lo, 0x10000))[1]


def short(name):
    """A Rust function's name without its generic arguments and closure tails."""
    for _ in range(3):
        name = re.sub(r"<[^<>]*>", "", name)
    return re.sub(r"::closure\$\d+.*", "::closure", name)


def cpu_report(db, s, names, gaps, exe, top=8, lines_of=None, inclusive=()):
    """Each port thread's time running during the GPU's gaps for a submission (from the thread
    switches), and its busiest functions (from the CPU samples)."""
    group = lambda tid: re.sub(r"(CPU)?\d*#*$", "", names.get(tid, str(tid))).strip()
    span0, span1 = gaps[0][0], gaps[-1][1]
    run, opened = collections.defaultdict(list), {}
    for st, inn, tid in db.execute("select start, isSchedIn, globalTid from SCHED_EVENTS where start between ? and ? order by start", (span0, span1)):
        if inn:
            opened[tid] = st
        elif tid in opened:
            run[tid].append((opened.pop(tid), st))
    starts = [g[0] for g in gaps]
    G = sum(b - a for a, b in gaps)
    in_gap, total = collections.Counter(), collections.Counter()
    for tid, iv in run.items():
        g = group(tid)
        for a, b in iv:
            total[g] += b - a
            i = max(0, bisect.bisect_right(starts, a) - 1)
            while i < len(gaps) and gaps[i][0] < b:
                o = min(b, gaps[i][1]) - max(a, gaps[i][0])
                if o > 0:
                    in_gap[g] += o
                i += 1
    print(f"\nthreads running while the GPU waited for a submission ({G / 1e6:.0f} ms), % of that time (overall % of a core):")
    for g, v in in_gap.most_common(14):
        print(f"  {100 * v / G:6.1f} %  ({100 * total[g] / (span1 - span0):5.1f} %)  {g}")

    mods = {v: k for k, v in s.items()}
    dsp = next((k for k, v in s.items() if v.lower().endswith("dsport.exe")), None)
    if dsp is None:
        return
    tid_of = dict(db.execute("select id, globalTid from COMPOSITE_EVENTS"))
    rows = db.execute("select id, module, originalIP from SAMPLING_CALLCHAINS where stackDepth = 0").fetchall()
    sy = Symbols(exe)
    base = sy.base_for([ip for _, m, ip in rows if m == dsp])
    per, alln = collections.defaultdict(collections.Counter), collections.Counter()
    for i, m, ip in rows:
        th = group(tid_of.get(i))
        alln[th] += 1
        per[th][short(sy.at(ip - base)[0] or "?") if m == dsp else os.path.basename(s.get(m, "?"))] += 1
    print(f"\nbusiest functions by port thread (CPU samples; dsport.exe loaded at {base:#x}):")
    for th in [g for g, _ in in_gap.most_common(10) if g.startswith("native")]:
        print(f"  {th} ({alln[th]} samples):")
        for k, v in per[th].most_common(top):
            print(f"    {100 * v / alln[th]:5.1f} %  {k[:110]}")
    for want in inclusive:
        # (A trace with call stacks, -NsysBacktrace fp on a release-fp build: each function's share
        # of the thread's samples with it anywhere on the stack.)
        # (Only samples taken in dsport.exe itself: with call stacks the trace also holds a sample at each thread switch, in the kernel.)
        ids = {i for i, m, _ in rows if group(tid_of.get(i)) == want and m == dsp}
        incl, stacks = collections.Counter(), collections.defaultdict(set)
        for i, m, ip in db.execute("select id, module, originalIP from SAMPLING_CALLCHAINS order by id, stackDepth"):
            if i in ids and m == dsp:
                stacks[i].add(short(sy.at(ip - base)[0] or "?"))
        for st in stacks.values():
            incl.update(st)
        n = max(len(ids), 1)
        print(f"\n{want}: functions on the stack, % of its {len(ids)} samples ({len(stacks)} with frames in dsport.exe):")
        for k, v in incl.most_common(top):
            print(f"    {100 * v / n:5.1f} %  {k[:110]}")
    if lines_of:
        # (The samples inside the functions named so, by source line: where in them the time goes.)
        by_line, n = collections.Counter(), 0
        for i, m, ip in rows:
            if m != dsp:
                continue
            nm = short(sy.at(ip - base)[0] or "?")
            if nm.endswith(lines_of):
                n += 1
                by_line[sy.line(ip - base)] += 1
        print(f"\nsamples in *{lines_of} by source line ({n}):")
        for k, v in by_line.most_common(top):
            print(f"    {100 * v / max(n, 1):5.1f} %  {k}")


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(p / 100 * len(v)))] if v else 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('path')
    ap.add_argument('--gap-us', type=float, default=20, help='gaps shorter than this count as busy')
    ap.add_argument('--cpu', action='store_true', help='threads and functions in the gaps (a trace taken as administrator)')
    ap.add_argument('--top', type=int, default=8, help='functions listed for each port thread (--cpu)')
    ap.add_argument('--inclusive', action='append', default=[], help='with --cpu on a trace with call stacks: that thread group\'s functions by inclusive share')
    ap.add_argument('--lines', help='with --cpu: the samples in functions whose names end so, by source line')
    ap.add_argument('--exe', default=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'target', 'release', 'dsport.exe'))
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

    if a.cpu:
        sub_gaps = [(g0, g1) for g0, g1, c in gaps if c == 'submission']
        cpu_report(db, s, names, sub_gaps, a.exe, a.top, a.lines, a.inclusive)

    print('\nblocking Vulkan calls by thread (ms a second):')
    rows = []
    for th, c in blocking.items():
        for nm, ns in c.items():
            rows.append((ns, th, nm))
    for ns, th, nm in sorted(rows, reverse=True)[:15]:
        print(f'  {ns / span * 1e3:8.1f}  {th}  {nm}')


if __name__ == '__main__':
    main()
