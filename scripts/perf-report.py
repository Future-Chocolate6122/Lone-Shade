#!/usr/bin/env python3
"""Summarise a game session's log (local-data/runs/<time>), or compare two sessions.

    python scripts/perf-report.py <run>            one session
    python scripts/perf-report.py <before> <after> two sessions side by side
    python scripts/perf-report.py --last           the newest session
    add --json for the figures as JSON
    add --from <s> and --to <s> to keep only that part of the session (log seconds)

<run> is a run folder or its name (20261215-222029, looked up in local-data/runs).

What it reads from dsport.log (the times are the log's, ms since the start):
- frame rate: `native present: N pictures of the executor's shown` (every 600 pictures) gives
  the mean rate per window; `frame times at flip N: ...` (perf-run.ps1's `frametimes` requests)
  gives each window's p50/p90/p99/max and the frames by vblanks, from which the session's
  1% and 0.1% lows are taken. Without those lines the lows are only bounded from the hitches.
- hitches: the `hitch:` lines (gpu/hitch.rs: a frame at least 1.5x the median of the last 60
  and a vblank over it), each counted under the cause its `longest:` part names first.
- memory: `native exec: memory:` lines (about every 10 s): free RAM, free commit, the process's
  commit and page faults, its video memory against Vulkan's budget, the image slabs' free space.
- upscalers: the choices, render sizes, `slEvaluateFeature` failures, and sl.log's warnings.
- shaders: pipelines made on the executor's thread, the waits for the prebuild workers'.
- warnings and errors: the W:/E: lines, grouped with their numbers blanked.
"""

import json
import math
import re
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUNS = ROOT / "local-data" / "runs"

LINE = re.compile(r"^\[\s*([\d.]+)\]\[([^\]]+)\] ([A-Z]): (.*)$")
PICTURES = re.compile(r"native present: (\d+) pictures of the executor's shown")
FRAMETIMES = re.compile(
    r"(?:frame times at flip (\d+)|frames at (.+?)): (\d+) intervals, ([\d.]+) flips/s; ms mean ([\d.]+), p50 ([\d.]+), p90 ([\d.]+), p99 ([\d.]+), max ([\d.]+); by vblanks ([^;]*); .*?worst ([^;]*); over ms: ([^;]*)"
)
HITCH = re.compile(r"^hitch: flip (\d+) took (\d+) ms \(median (\d+)\): ([^;]*);(.*)$")
LONGEST = re.compile(r"longest: (.+?) \d+ ms on ([\w#-]+)")
HITCH_NATIVE = re.compile(
    r"compute pipelines (\d+) made on its thread \(([\d.]+) ms\), (\d+) waited for \(([\d.]+) ms\); graphics (\d+) made on its thread \(([\d.]+) ms\), (\d+) waited for \(([\d.]+) ms\)"
)
MEMORY = re.compile(
    r"native exec: memory: (\d+) MiB of memory and (\d+) MiB of commit available; this process (\d+) MiB committed, (\d+) MiB resident \((\d+) page faults a second\); video memory \(the process\) (\d+) of budget (\d+) MiB"
)
CENSUS = re.compile(r"memory: private commit ([\d.]+) GiB, working set ([\d.]+) GiB \(Windows\); committed: guest range ([\d.]+) GiB, below it ([\d.]+), above it ([\d.]+) \(write-combined ([\d.]+) of those two\), mapped sections ([\d.]+), modules ([\d.]+)")
# The chain's latency by named window (native exec's window lines): the flips from the title's
# hand-over to the GPU's pass, and its parts' medians.
CHAIN = re.compile(r'window "(.+?)": the flips from the title\'s hand-over to the GPU\'s pass .*? over (\d+) flips: median ([\d.]+) ms \(90th percentile ([\d.]+).*?the walk ([\d.]+) \([\d.]+\), the executor ([\d.]+) \([\d.]+\), the GPU ([\d.]+)')
CHAIN_GPU = re.compile(r'window "(.+?)": the chain\'s GPU part, medians \(90th\): to the flip\'s submission ([\d.]+) .*?the GPU to the guest thread\'s sight of its pass ([\d.]+)')
SLABS = re.compile(r"the slabs' (\d+) MiB given out, (\d+) MiB free")
NO_RANGE = re.compile(r"free bytes enough but no range (\d+)")
PIPE_MADE = re.compile(r"native exec: a pipeline for \w+ made in ([\d.]+) ms")
PIPE_AHEAD = re.compile(r"pipeline taken built ahead .*?\(waited ([\d.]+) ms for it")
UPSCALER = re.compile(r"(upscaler: \w+ chosen|slEvaluateFeature\(\w+\) failed[^:]*|render size \d+x\d+ set|DLSS \w+ at \d+x\d+|native framegen: Frame Generation \w+|Texture Detail's Automatic: [\w ]+)")
SL_WARN = re.compile(r"\]\[streamline\]\[(warn|error)\]\[[^\]]*\]\[([^\]]*)\]\S*\s+(.*)$")


def find_run(arg):
    if arg == "--last":
        runs = sorted(p for p in RUNS.iterdir() if p.is_dir() and re.match(r"\d{8}-\d{6}", p.name))
        if not runs:
            sys.exit(f"no runs in {RUNS}")
        return runs[-1]
    p = Path(arg)
    if not p.is_dir():
        p = RUNS / arg
    if not (p / "dsport.log").is_file():
        sys.exit(f"{arg}: no dsport.log there")
    return p


def blank_numbers(text):
    text = re.sub(r"0x[0-9a-fA-F]+", "0x#", text)
    text = re.sub(r"\b[0-9a-f]{16}\b", "<hash>", text)
    return re.sub(r"\d+(\.\d+)?", "#", text)[:160]


def pct(sorted_vals, p):
    if not sorted_vals:
        return None
    # (As gpu/pacing.rs takes them: the value at rank ceil(p% of n).)
    i = max(1, min(len(sorted_vals), math.ceil(p / 100 * len(sorted_vals))))
    return sorted_vals[i - 1]


def parse(run, t_from=0.0, t_to=float("inf")):
    log = (run / "dsport.log").read_text(encoding="utf-8", errors="replace").splitlines()
    r = {
        "run": run.name,
        "dir": run,
        "range": (t_from, t_to),
        "meta": None,
        "duration_s": 0.0,
        "pictures": [],
        "frametimes": [],
        "hitches": [],
        "hitch_native": {"compute_waited": 0, "compute_waited_ms": 0.0, "graphics_waited": 0, "graphics_waited_ms": 0.0, "frames_with_waits": 0},
        "memory": [],
        "census": [],
        "upscaler": [],
        "sl_warnings": [],
        "pipelines_on_thread": [],
        "pipeline_ahead_waits": [],
        "warnings": Counter(),
        "errors": Counter(),
        "first_seen": {},
        "chain": {},
    }
    meta = run / "perf-run.json"
    if meta.is_file():
        r["meta"] = json.loads(meta.read_text(encoding="utf-8-sig"))
    for line in log:
        m = LINE.match(line)
        if not m:
            continue
        t = float(m.group(1)) / 1000.0
        level, text = m.group(3), m.group(4)
        r["duration_s"] = max(r["duration_s"], t)
        if not t_from <= t <= t_to:
            continue
        if level in ("W", "E"):
            key = blank_numbers(text)
            (r["warnings"] if level == "W" else r["errors"])[key] += 1
            r["first_seen"].setdefault(key, t)
        if text.startswith("hitch"):
            h = HITCH.match(text)
            if h:
                causes = {}
                for part in h.group(4).split(", "):
                    c = re.match(r"(.+) (\d+) ms$", part.strip())
                    if c:
                        causes[c.group(1)] = int(c.group(2))
                lg = LONGEST.search(h.group(5))
                r["hitches"].append({"t": t, "flip": int(h.group(1)), "ms": int(h.group(2)), "median": int(h.group(3)), "causes": causes, "longest": lg.group(1) if lg else None, "thread": lg.group(2) if lg else None})
            elif text.startswith("hitch native:"):
                n = HITCH_NATIVE.search(text)
                if n:
                    hn = r["hitch_native"]
                    cw, gw = int(n.group(3)), int(n.group(7))
                    hn["compute_waited"] += cw
                    hn["compute_waited_ms"] += float(n.group(4))
                    hn["graphics_waited"] += gw
                    hn["graphics_waited_ms"] += float(n.group(8))
                    hn["frames_with_waits"] += 1 if cw or gw else 0
            continue
        if text.startswith("native exec: window "):
            ch = CHAIN.search(text)
            if ch:
                r["chain"].setdefault(ch.group(1), {}).update({"flips": int(ch.group(2)), "median": float(ch.group(3)), "p90": float(ch.group(4)), "walk": float(ch.group(5)), "executor": float(ch.group(6)), "gpu": float(ch.group(7))})
                continue
            cg = CHAIN_GPU.search(text)
            if cg:
                r["chain"].setdefault(cg.group(1), {}).update({"to_submission": float(cg.group(2)), "gpu_to_guest": float(cg.group(3))})
                continue
        p = PICTURES.search(text)
        if p:
            r["pictures"].append((t, int(p.group(1))))
            continue
        f = FRAMETIMES.search(text)
        if f:
            by = {}
            g = f.groups()[1:]
            for item in g[8].split():
                k, v = item.split(":")
                by[int(k.rstrip("+"))] = int(v)
            worst = [float(w.split()[0]) for w in g[9].split(", ") if w]
            over = {int(a.split()[0]): int(a.split()[1]) for a in g[10].split(", ") if a}
            # (A route's windows are named, `dsport-frames: <name>`; perf-run's are numbered by flip.)
            r["frametimes"].append({"t": t, "name": g[0], "n": int(g[1]), "fps": float(g[2]), "mean": float(g[3]), "p50": float(g[4]), "p90": float(g[5]), "p99": float(g[6]), "max": float(g[7]), "by_vblanks": by, "worst": worst, "over": over})
            on = re.search(r"; on time (\d+);", line)
            r["frametimes"][-1]["on_time"] = int(on[1]) if on else None
            continue
        c = CENSUS.search(text) if m.group(2) == "mem-census" else None
        if c:
            v = [float(x) for x in c.groups()]
            r["census"].append({"t": t, "commit": v[0], "ws": v[1], "guest": v[2], "below": v[3], "above": v[4], "wc": v[5], "mapped": v[6], "modules": v[7]})
            continue
        mm = MEMORY.search(text)
        if mm:
            v = [int(x) for x in mm.groups()]
            s = SLABS.search(text)
            nr = NO_RANGE.search(text)
            r["memory"].append({"t": t, "ram_free": v[0], "commit_free": v[1], "proc_commit": v[2], "proc_resident": v[3], "faults_s": v[4], "vram": v[5], "vram_budget": v[6], "slabs_given": int(s.group(1)) if s else None, "slabs_free": int(s.group(2)) if s else None, "slabs_no_range": int(nr.group(1)) if nr else None})
            continue
        if "Streamline says" in text:
            continue
        u = UPSCALER.search(text)
        if u:
            r["upscaler"].append((t, u.group(1)))
            continue
        pm = PIPE_MADE.search(text)
        if pm:
            r["pipelines_on_thread"].append((t, float(pm.group(1))))
            continue
        pa = PIPE_AHEAD.search(text)
        if pa and float(pa.group(1)) > 0:
            r["pipeline_ahead_waits"].append((t, float(pa.group(1))))
    route = run / "perf-route.txt"
    r["route"] = route.read_text(encoding="utf-8").splitlines() if route.is_file() else []
    sl = run / "sl.log"
    if sl.is_file():
        for line in sl.read_text(encoding="utf-8", errors="replace").splitlines():
            w = SL_WARN.search(line)
            if w:
                r["sl_warnings"].append((w.group(2), w.group(1), w.group(3)[:160]))
    return r


def fps_windows(r):
    """(start s, end s, frames, fps) between consecutive `pictures shown` lines."""
    p = r["pictures"]
    return [(a[0], b[0], b[1] - a[1], (b[1] - a[1]) / (b[0] - a[0])) for a, b in zip(p, p[1:]) if b[0] > a[0]]


def color_fault(png):
    """The share of a screenshot's pixels in strong green, cyan or yellow (hue ~55-200 degrees,
    saturated, not dark): the fog fault paints the distance so; clean pictures of 1-1 measure
    0.1-0.5 %, the fault's 5-26 % (runs of 2026-12-16)."""
    from PIL import Image
    im = Image.open(png).convert("HSV").resize((384, 216))
    px = im.get_flattened_data() if hasattr(im, "get_flattened_data") else im.getdata()
    return sum(1 for h, sat, v in px if 38 <= h <= 140 and sat > 110 and v > 90) / (384 * 216)


def picture_diff(a, b):
    """Two screenshots of the same view compared: the share of pixels whose brightness differs by
    more than 32 of 255 (downscaled to 480x270: animation, particles and TAA's jitter stay small)."""
    from PIL import Image, ImageChops
    x, y = (Image.open(p).convert("L").resize((480, 270)) for p in (a, b))
    d = ImageChops.difference(x, y)
    px = d.get_flattened_data() if hasattr(d, "get_flattened_data") else d.getdata()
    return sum(1 for v in px if v > 32) / (480 * 270)


# A screenshot past this share is reported as a visual fault.
COLOR_FAULT = 0.03


def summary(r):
    s = {"run": r["run"], "duration_s": round(r["duration_s"], 1)}
    if r["range"] != (0.0, float("inf")):
        s["range"] = r["range"]
    if r["meta"]:
        m = r["meta"]
        s["label"] = m.get("label")
        s["env"] = m.get("env")
        s["commit"] = (m.get("build") or {}).get("commit")
    # (perf-run.json's first sessions wrote PowerShell's line objects: their text is "value".)
    s["settings"] = [x.get("value", "") if isinstance(x, dict) else x for x in (r["meta"] or {}).get("pcsettings") or []]

    # Frame rate.
    win = fps_windows(r)
    hitch_frames = [h["ms"] for h in r["hitches"]]
    last_flip = max([h["flip"] for h in r["hitches"]] + [0])
    fr = {}
    if win:
        frames = sum(w[2] for w in win)
        secs = sum(w[1] - w[0] for w in win)
        fr["mean_fps"] = round(frames / secs, 1)
        fr["window_fps_min"] = round(min(w[3] for w in win), 1)
        fr["windows"] = [(round(a), round(b), round(f, 1)) for a, b, _, f in win]
        fr["span_s"] = (round(win[0][0]), round(win[-1][1]))
    # After the last `pictures` line: the flips the hitch lines number.
    if r["pictures"] and r["hitches"] and last_flip > r["pictures"][-1][1]:
        t0, n0 = r["pictures"][-1]
        t1 = max(h["t"] for h in r["hitches"])
        if t1 > t0:
            fr["tail"] = {"from_s": round(t0), "to_s": round(t1), "fps": round((last_flip - n0) / (t1 - t0), 1)}
    ft = r["frametimes"]
    if ft:
        n = sum(w["n"] for w in ft)
        total_ms = sum(w["n"] * w["mean"] for w in ft)
        fr["frametimes_windows"] = len(ft)
        fr["frames"] = n
        fr["mean_fps_frametimes"] = round(n * 1000 / total_ms, 1)
        # Session lows from the windows' vblank histograms (frames shown at 60 Hz's steps).
        by = Counter()
        for w in ft:
            by.update(w["by_vblanks"])
        # (An interval counts as round(ms / 16.7) vblanks, so the step holds +-half a vblank;
        # 9 is "9 or more".)
        # The goal's indicator: the share of frames within 18.75 ms (half a refresh at 240 Hz over
        # one vblank). `one_vblank_pct`, all there is in logs before 2026-12-20, takes up to 25 ms
        # as one vblank: frames shown at 48 fps count in it.
        if all(w.get("on_time") is not None for w in ft):
            fr["on_time_pct"] = round(100 * sum(w["on_time"] for w in ft) / max(1, n), 1)
        fr["one_vblank_pct"] = round(100 * by.get(1, 0) / max(1, sum(by.values())), 1)
        steps = sorted(k for k, c in by.items() for _ in range(c))
        k99 = pct(steps, 99.0)
        if k99:
            fr["low_1pct_vblanks"] = k99
            fr["low_1pct_fps_range"] = (round(60 / (k99 + 0.5), 1), None if k99 >= 9 else round(60 / max(k99 - 0.5, 0.5), 1))
        # 0.1%: the session's k worst frames, from each window's five worst (exact while no
        # window holds more than five of them).
        worst = sorted((x for w in ft for x in w["worst"]), reverse=True)
        k = max(1, n // 1000)
        if len(worst) >= k:
            fr["low_0_1pct_fps"] = round(1000 / worst[k - 1], 1)
        p99s = sorted(w["p99"] for w in ft)
        fr["window_p99_ms_median"] = p99s[len(p99s) // 2]
        fr["low_1pct_fps_median_window"] = round(1000 / p99s[len(p99s) // 2], 1)
        fr["window_p99_ms_worst"] = p99s[-1]
        fr["low_1pct_fps_worst_window"] = round(1000 / p99s[-1], 1)
        named = [w for w in ft if w["name"]]
        if named:
            fr["named_windows"] = [(w["name"], round(w["t"]), w["n"], w["fps"], w["p99"], w["max"]) for w in named]
    elif win and hitch_frames:
        frames = max(last_flip, r["pictures"][-1][1])
        k1 = max(1, round(frames / 100))
        k01 = max(1, round(frames / 1000))
        hs = sorted(hitch_frames, reverse=True)
        fr["lows_note"] = "sin líneas frametimes: cotas desde los tirones (el 1%/0,1% real es igual o peor)"
        if len(hs) >= k1:
            fr["low_1pct_fps_at_most"] = round(1000 / hs[k1 - 1], 1)
        if len(hs) >= k01:
            fr["low_0_1pct_fps_at_most"] = round(1000 / hs[k01 - 1], 1)
    s["frame_rate"] = fr

    # Hitches.
    hs = r["hitches"]
    by_longest = Counter(h["longest"] or "sin causa larga" for h in hs)
    by_sum = Counter(max(h["causes"], key=h["causes"].get) if h["causes"] else "ninguna" for h in hs)
    s["hitches"] = {
        "count": len(hs),
        "ms_total": sum(h["ms"] for h in hs),
        "ms_over_median": sum(h["ms"] - h["median"] for h in hs),
        "by_longest_cause": dict(by_longest.most_common()),
        "by_largest_sum": dict(by_sum.most_common()),
        "worst": [(round(h["t"]), h["flip"], h["ms"], h["longest"]) for h in sorted(hs, key=lambda h: -h["ms"])[:5]],
        "over_250ms": sum(1 for h in hs if h["ms"] > 250),
    }

    # Memory.
    mem = r["memory"]
    if mem:
        pf = max(mem, key=lambda x: x["faults_s"])
        lo = min(mem, key=lambda x: x["ram_free"])
        lc = min(mem, key=lambda x: x["commit_free"])
        vr = max(mem, key=lambda x: x["vram"])
        over = [x for x in mem if x["vram"] > x["vram_budget"]]
        s["memory"] = {
            "samples": len(mem),
            "peak_faults": {k: pf[k] for k in ("t", "faults_s", "ram_free", "commit_free", "proc_commit")},
            "min_ram_free": {k: lo[k] for k in ("t", "ram_free", "commit_free", "faults_s", "proc_commit")},
            "min_commit_free": {k: lc[k] for k in ("t", "commit_free", "ram_free")},
            "proc_commit_peak_mib": max(x["proc_commit"] for x in mem),
            "vram_peak": {k: vr[k] for k in ("t", "vram", "vram_budget", "slabs_given", "slabs_free", "slabs_no_range")},
            "vram_over_budget_from_s": round(over[0]["t"]) if over else None,
            "slabs_free_peak_mib": max((x["slabs_free"] or 0) for x in mem),
            "timeline": [(round(x["t"]), x["ram_free"], x["commit_free"], x["faults_s"], x["vram"], x["vram_budget"], x["slabs_free"]) for x in mem],
        }
        s["memory"]["census"] = [(round(c["t"]), c["commit"], c["guest"], round(c["below"] + c["above"] - c["wc"], 2), c["wc"]) for c in r["census"]]
        if r["census"]:
            s["memory"]["wc_peak_gib"] = max(c["wc"] for c in r["census"])
        for k in ("peak_faults", "min_ram_free", "min_commit_free", "vram_peak"):
            s["memory"][k]["t"] = round(s["memory"][k]["t"], 1)

    # Upscalers.
    s["upscaler"] = {
        "events": [(round(t, 1), e) for t, e in r["upscaler"]],
        "failures": [(round(t, 1), e) for t, e in r["upscaler"] if "failed" in e],
        "sl_warnings": Counter(blank_numbers(w[2]) for w in r["sl_warnings"]).most_common(8),
    }

    # Shaders.
    po = [ms for _, ms in r["pipelines_on_thread"]]
    pw = [ms for _, ms in r["pipeline_ahead_waits"]]
    hn = r["hitch_native"]
    s["shaders"] = {
        "made_on_executor": len(po),
        "made_on_executor_ms": round(sum(po), 1),
        "waited_for_workers": len(pw),
        "waited_for_workers_ms": round(sum(pw), 1),
        "hitch_frames_with_pipeline_waits": hn["frames_with_waits"],
        "hitch_waits": {"compute": hn["compute_waited"], "compute_ms": round(hn["compute_waited_ms"]), "graphics": hn["graphics_waited"], "graphics_ms": round(hn["graphics_waited_ms"])},
        "hitches_led_by_shaders": sum(c for k, c in by_longest.items() if k in ("pipeline wait", "pipeline", "translation")),
    }

    # The chain's latency: each field's median over the named windows (each window's own medians).
    ch = [c for c in r["chain"].values() if "median" in c]
    if ch:
        med = lambda k: round(statistics.median(c[k] for c in ch if k in c), 1) if any(k in c for c in ch) else None
        s["chain"] = {"windows": len(ch), **{k: med(k) for k in ("median", "p90", "walk", "executor", "gpu", "to_submission", "gpu_to_guest")}}

    # The screenshots' visual check (the fog fault's colours), where Pillow is installed.
    shots = sorted(r["dir"].glob("*.png"))
    if shots:
        try:
            v = [(p.stem.replace("-native", ""), round(100 * color_fault(p), 1)) for p in shots]
            bad = [(n, x) for n, x in v if x >= 100 * COLOR_FAULT]
            s["shots"] = {"count": len(v), "faults": bad, "fault_count": len(bad)}
        except ImportError:
            s["shots"] = {"count": len(shots), "faults": None}

    s["route"] = r["route"][-1].split("  ", 1)[-1] if r["route"] else None
    s["warnings"] = [(c, round(r["first_seen"][k], 1), k) for k, c in r["warnings"].most_common(15)]
    s["errors"] = [(c, round(r["first_seen"][k], 1), k) for k, c in r["errors"].most_common(15)]
    return s


def show(s):
    out = []
    w = out.append
    w(f"== {s['run']}" + (f"  [{s['label']}]" if s.get("label") else "") + f"  ({s['duration_s']:.0f} s de log)")
    if s.get("range"):
        w(f"   solo de {s['range'][0]} a {s['range'][1]} s")
    if s.get("commit"):
        w(f"   build {s['commit']}; variables: " + " ".join(f"{k}={v}" for k, v in (s.get("env") or {}).items()))
    if s.get("settings"):
        w("   ajustes: " + "; ".join(s["settings"]))
    if s.get("route"):
        w(f"   recorrido automático: {s['route']}")
    fr = s["frame_rate"]
    w("-- fps")
    if "mean_fps" in fr:
        w(f"   media {fr['mean_fps']} fps entre {fr['span_s'][0]} y {fr['span_s'][1]} s; peor ventana de 600 imágenes {fr['window_fps_min']} fps")
        w("   por ventana (s: fps): " + ", ".join(f"{a}-{b}: {f}" for a, b, f in fr["windows"]))
    if "tail" in fr:
        t = fr["tail"]
        w(f"   después de la última ventana ({t['from_s']}-{t['to_s']} s): {t['fps']} fps")
    if "frametimes_windows" in fr:
        w(f"   frametimes: {fr['frametimes_windows']} ventanas, {fr['frames']} fotogramas, media {fr['mean_fps_frametimes']} fps")
        lo, hi = fr.get("low_1pct_fps_range", (None, None))
        w(f"   1% bajo de la sesión: entre {lo} y {hi if hi else '-'} fps (histograma por vblanks de 60 Hz); 0,1% bajo {fr.get('low_0_1pct_fps')} fps")
        w(f"   p99 por ventana: mediana {fr['window_p99_ms_median']} ms ({fr['low_1pct_fps_median_window']} fps), peor {fr['window_p99_ms_worst']} ms ({fr['low_1pct_fps_worst_window']} fps)")
        if fr.get("named_windows"):
            w("   tramos del recorrido (nombre, s, fotogramas, fps, p99 ms, máx ms):")
            for name, t, n, f, p99, mx in fr["named_windows"]:
                w(f"     {name:<14} {t:>5} {n:>6} {f:>7.2f} {p99:>7.1f} {mx:>7.1f}")
    elif "lows_note" in fr:
        w(f"   {fr['lows_note']}: 1% <= {fr.get('low_1pct_fps_at_most')} fps, 0,1% <= {fr.get('low_0_1pct_fps_at_most')} fps")
    w("-- indicadores")
    if "on_time_pct" in fr:
        w(f"   fotogramas a 60 fps (<= 18,75 ms, el objetivo): {fr['on_time_pct']} %")
    if "one_vblank_pct" in fr:
        w(f"   fotogramas de menos de 25 ms (\"en un vblank\" en los informes antiguos): {fr['one_vblank_pct']} %")
    c = s.get("chain")
    if c:
        w(f"   cadena (entrega del juego -> paso de la GPU), mediana de {c['windows']} tramos: {c['median']} ms (p90 {c['p90']}); "
          f"recorrido {c['walk']}, ejecutor {c['executor']}, GPU {c['gpu']} (hasta el envío {c['to_submission']}, GPU hasta que lo ve el juego {c['gpu_to_guest']})")
    h = s["hitches"]
    w("-- tirones")
    w(f"   {h['count']} tirones, {h['ms_total']} ms en total ({h['ms_over_median']} ms sobre la mediana); {h['over_250ms']} de más de 250 ms")
    w("   por causa más larga: " + ", ".join(f"{k} {v}" for k, v in h["by_longest_cause"].items()))
    w("   por mayor suma: " + ", ".join(f"{k} {v}" for k, v in h["by_largest_sum"].items()))
    w("   peores (s, flip, ms, causa): " + "; ".join(f"{t} s #{f} {ms} ms {c or 'sin causa'}" for t, f, ms, c in h["worst"]))
    m = s.get("memory")
    if m:
        w("-- memoria")
        pf, lo, vr = m["peak_faults"], m["min_ram_free"], m["vram_peak"]
        w(f"   pico de fallos de página: {pf['faults_s']}/s a t={pf['t']} s (RAM libre {pf['ram_free']} MiB, commit libre {pf['commit_free']} MiB, proceso {pf['proc_commit']} MiB comprometidos)")
        w(f"   RAM libre mínima: {lo['ram_free']} MiB a t={lo['t']} s (commit libre {lo['commit_free']} MiB, {lo['faults_s']} fallos/s); commit libre mínimo {m['min_commit_free']['commit_free']} MiB a t={m['min_commit_free']['t']} s")
        w(f"   proceso: pico de {m['proc_commit_peak_mib']} MiB comprometidos")
        w(f"   VRAM pico: {vr['vram']} de {vr['vram_budget']} MiB de presupuesto a t={vr['t']} s; slabs {vr['slabs_given']} MiB dados, {vr['slabs_free']} MiB libres; slabs nuevos por 'free bytes enough but no range': {vr['slabs_no_range']}")
        if m["vram_over_budget_from_s"] is not None:
            w(f"   VRAM por encima del presupuesto desde t={m['vram_over_budget_from_s']} s")
        if m.get("census"):
            w("   censo del proceso (s: commit / rango del juego / resto del host / write-combined del driver, GiB):")
            for t, com, g, rest, wc in m["census"]:
                w(f"     {t:>5}: {com:>6.2f} / {g:>6.2f} / {rest:>6.2f} / {wc:>6.2f}")
        w("   evolución (s: RAM libre / commit libre / fallos/s / VRAM / presupuesto / slabs libres):")
        for t, ram, com, f, v, b, sf in m["timeline"]:
            w(f"     {t:>5}: {ram:>6} / {com:>6} / {f:>6} / {v:>5} / {b:>5} / {sf if sf is not None else '-':>5}")
    u = s["upscaler"]
    w("-- reescaladores")
    w("   eventos: " + ("; ".join(f"{t} s {e}" for t, e in u["events"]) or "ninguno"))
    w("   fallos: " + ("; ".join(f"{t} s {e}" for t, e in u["failures"]) or "ninguno"))
    if u["sl_warnings"]:
        w("   sl.log avisos: " + "; ".join(f"{c}x {k}" for k, c in u["sl_warnings"]))
    sh = s["shaders"]
    cap = s.get("shots")
    if cap:
        w("-- capturas")
        if cap["faults"] is None:
            w(f"   {cap['count']} capturas; sin comprobar (falta Pillow)")
        else:
            w(f"   {cap['count']} capturas, {cap['fault_count']} con manchas de color (fallo de la niebla, >= {100 * COLOR_FAULT:g} % de píxeles)"
              + (": " + ", ".join(f"{n} {x} %" for n, x in cap["faults"]) if cap["faults"] else ""))
    w("-- shaders")
    w(f"   {sh['made_on_executor']} pipelines hechos en el hilo del ejecutor ({sh['made_on_executor_ms']} ms); {sh['waited_for_workers']} esperas a los hechos de antemano ({sh['waited_for_workers_ms']} ms)")
    w(f"   tirones encabezados por shaders: {sh['hitches_led_by_shaders']}; tirones con esperas de pipelines: {sh['hitch_frames_with_pipeline_waits']} (compute {sh['hitch_waits']['compute']} / {sh['hitch_waits']['compute_ms']} ms, gráficos {sh['hitch_waits']['graphics']} / {sh['hitch_waits']['graphics_ms']} ms)")
    w("-- errores y avisos")
    for label, rows in (("E", s["errors"]), ("W", s["warnings"])):
        for c, t, k in rows:
            w(f"   {label} {c:>4}x desde {t} s: {k}")
    if not s["errors"] and not s["warnings"]:
        w("   ninguno")
    return "\n".join(out)


def compare_shots(ra, rb):
    """The screenshots two runs share by name, each pair's differing share (`picture_diff`)."""
    try:
        import PIL  # noqa: F401
    except ImportError:
        return []
    names = sorted(set(p.name for p in ra.glob("*.png")) & set(p.name for p in rb.glob("*.png")))
    return [(n.replace("-native.png", ""), round(100 * picture_diff(ra / n, rb / n), 1)) for n in names]


def compare(a, b):
    def g(s, *path):
        for p in path:
            if s is None:
                return None
            s = s.get(p) if isinstance(s, dict) else None
        return s

    rows = [
        ("fps media", ("frame_rate", "mean_fps"), 1),
        ("fps media (frametimes)", ("frame_rate", "mean_fps_frametimes"), 1),
        ("fps peor ventana", ("frame_rate", "window_fps_min"), 1),
        ("fotogramas a 60 fps (%)", ("frame_rate", "on_time_pct"), 1),
        ("fotogramas de menos de 25 ms (%)", ("frame_rate", "one_vblank_pct"), 1),
        ("cadena, mediana (ms)", ("chain", "median"), -1),
        ("cadena: hasta el envío (ms)", ("chain", "to_submission"), -1),
        ("cadena: GPU hasta el juego (ms)", ("chain", "gpu_to_guest"), -1),
        ("1% bajo, ventana mediana (fps)", ("frame_rate", "low_1pct_fps_median_window"), 1),
        ("1% bajo, peor ventana (fps)", ("frame_rate", "low_1pct_fps_worst_window"), 1),
        ("1% bajo de la sesión (vblanks)", ("frame_rate", "low_1pct_vblanks"), -1),
        ("0,1% bajo (fps)", ("frame_rate", "low_0_1pct_fps"), 1),
        ("tirones", ("hitches", "count"), -1),
        ("ms de tirones", ("hitches", "ms_total"), -1),
        ("tirones > 250 ms", ("hitches", "over_250ms"), -1),
        ("tirones por shaders", ("shaders", "hitches_led_by_shaders"), -1),
        ("RAM libre mínima (MiB)", ("memory", "min_ram_free", "ram_free"), 1),
        ("commit libre mínimo (MiB)", ("memory", "min_commit_free", "commit_free"), 1),
        ("pico fallos de página/s", ("memory", "peak_faults", "faults_s"), -1),
        ("commit del proceso (MiB)", ("memory", "proc_commit_peak_mib"), -1),
        ("VRAM pico (MiB)", ("memory", "vram_peak", "vram"), -1),
        ("write-combined pico (GiB)", ("memory", "wc_peak_gib"), -1),
        ("presupuesto VRAM (MiB)", ("memory", "vram_peak", "vram_budget"), 0),
        ("slabs libres pico (MiB)", ("memory", "slabs_free_peak_mib"), -1),
        ("pipelines en el ejecutor", ("shaders", "made_on_executor"), -1),
        ("fallos de reescalador", None, -1),
        ("capturas con manchas de color", ("shots", "fault_count"), -1),
        ("duración (s)", ("duration_s",), 0),
    ]
    out = [f"{'':28} {a['run'] + (' ' + a['label'] if a.get('label') else ''):>24} {b['run'] + (' ' + b['label'] if b.get('label') else ''):>24}   cambio"]
    for name, path, better in rows:
        va = len(a["upscaler"]["failures"]) if path is None else g(a, *path)
        vb = len(b["upscaler"]["failures"]) if path is None else g(b, *path)
        delta = ""
        if isinstance(va, (int, float)) and isinstance(vb, (int, float)):
            d = vb - va
            mark = ""
            if better and d:
                mark = "  mejor" if (d > 0) == (better > 0) else "  peor"
            delta = f"{d:+.1f}{mark}" if isinstance(d, float) else f"{d:+d}{mark}"
        out.append(f"{name:28} {str(va):>24} {str(vb):>24}   {delta}")
    ea = {k for _, _, k in a["errors"] + a["warnings"]}
    eb = {k for _, _, k in b["errors"] + b["warnings"]}
    for k in sorted(eb - ea):
        out.append(f"aviso nuevo en {b['run']}: {k}")
    for k in sorted(ea - eb):
        out.append(f"aviso que ya no sale: {k}")
    return "\n".join(out)


def main(argv):
    as_json = "--json" in argv
    args, t_from, t_to = [], 0.0, float("inf")
    it = iter(a for a in argv if a != "--json")
    for a in it:
        if a == "--from":
            t_from = float(next(it))
        elif a == "--to":
            t_to = float(next(it))
        else:
            args.append(a)
    if not args or len(args) > 2:
        sys.exit(__doc__)
    sums = [summary(parse(find_run(a), t_from, t_to)) for a in args]
    if as_json:
        print(json.dumps(sums if len(sums) > 1 else sums[0], ensure_ascii=False, indent=1))
    elif len(sums) == 1:
        print(show(sums[0]))
    else:
        print(compare(*sums))
        pairs = compare_shots(find_run(args[0]), find_run(args[1]))
        if pairs:
            print("capturas de la misma vista, % de píxeles que difieren: " + ", ".join(f"{n} {x}" for n, x in pairs))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main(sys.argv[1:])
