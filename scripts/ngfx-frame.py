#!/usr/bin/env python3
"""A session's Nsight Graphics GPU Trace (`perf-run.ps1 -Ngfx`, the `ngfx` folder of the run) by
range and by metric: the plan 2 task 5 catalogue (docs/perf/resultados.md).

- The frame: the trace's own export (`ngfx\\BASE\\GPUTRACE_FRAME.xls`, one metric a line), the
  throughputs of the units (`sm__throughput`, `dram__throughput`, `lts__throughput`,
  `l1tex__throughput`), the warps active (`sm__warps_active`), the bytes the GPU wrote over PCIe
  (`pcie__write_bytes`) and why the warps did not issue (the warp state sampler's stall reasons).
  `GPUTRACE_REGIMES.xls`, when it has rows, is listed the same way.
- The ranges: the trace itself (`*.ngfx-gputrace`), read through Nsight's own query server
  (`ngfx-mcp.exe`, next to `ngfx.exe`): every pipeline's draws and dispatches and every other
  command (copies, clears) on each queue. Ranges that overlap on the GPU share their time
  (attributed ms: each moment split evenly among the ranges running then); each group's metrics
  are its ranges' time-weighted means of the trace's metric samples (~5 us each), and its stall
  reasons the shader profiler's samples of its pipeline's shaders. With `DS_NATIVE_LABELS=all` the
  port's label ranges (`cs <hash>`) name a compute pipeline by the port's program hash.
- The shaders: the shader profiler's costliest shaders (by samples), each with its stall reasons
  and its hottest lines of SPIR-V.

The trace and its tables stay in local-data (game-derived): only figures, hashes and stall
reasons leave it.

    python scripts/ngfx-frame.py <run> [--top 10] [--shaders 5] [--lines 6] [--json <file>]
    python scripts/ngfx-frame.py <run> --no-trace      (the export's tables only)
"""
import argparse, base64, bisect, collections, glob, hashlib, json, os, queue, re, subprocess, sys, threading

# The plan's six metrics in the export's names, the first one present taken. The export has no
# `dram__throughput` or `sm__warps_active` on this GPU (GB206, "Top-Level Triage" set): VRAM's
# throughput is `dram__sectors`' share of its peak, and the warps active are the four warp
# counters' shares of the SM's warp slots summed (vertex/geometry, pixel, both compute queues).
FRAME_METRICS = [
    ("sm__throughput", ["GPUTrace.sm__throughput.avg.pct_of_peak_sustained_elapsed"]),
    ("dram__throughput", ["GPUTrace.dram__throughput.avg.pct_of_peak_sustained_elapsed",
                          "dram__throughput.avg.pct_of_peak_sustained_elapsed",
                          "dram__sectors.avg.pct_of_peak_sustained_elapsed"]),
    ("lts__throughput", ["GPUTrace.lts__throughput.avg.pct_of_peak_sustained_elapsed"]),
    ("l1tex__throughput", ["GPUTrace.l1tex__throughput.avg.pct_of_peak_sustained_elapsed"]),
    ("pcie__throughput", ["GPUTrace.pcie__throughput.avg.pct_of_peak_sustained_elapsed"]),
]
WARPS = ["tpc__warps_active_shader_vtg_realtime", "tpc__warps_active_shader_ps_realtime",
         "tpc__warps_active_shader_cs_queue_sync_realtime", "tpc__warps_active_shader_cs_queue_async_realtime"]
STALL_PREFIX = "GPUTrace.PCSampler.tpc__warps_issue_stalled_"
# The same metrics in the trace's catalogue (base ids), for the ranges: (name, base id, sub-metric
# full id suffix).
RANGE_METRICS = [
    ("sm", "GPUTrace.sm__throughput", "pct_of_peak_sustained_elapsed"),
    ("dram", "dram__sectors", "avg.pct_of_peak_sustained_elapsed"),
    ("lts", "GPUTrace.lts__throughput", "pct_of_peak_sustained_elapsed"),
    ("l1tex", "GPUTrace.l1tex__throughput", "pct_of_peak_sustained_elapsed"),
    ("warps", "tpc__warps_active_shader_vtg_realtime", "avg.pct_of_peak_sustained_elapsed"),
    ("warps", "tpc__warps_active_shader_ps_realtime", "avg.pct_of_peak_sustained_elapsed"),
    ("warps", "tpc__warps_active_shader_cs_queue_sync_realtime", "avg.pct_of_peak_sustained_elapsed"),
    ("warps", "tpc__warps_active_shader_cs_queue_async_realtime", "avg.pct_of_peak_sustained_elapsed"),
    ("pcie_w", "pcie__write_bytes", ".sum"),
    ("pcie_r", "pcie__read_bytes", ".sum"),
]
NGFX_DIR = r"C:\Program Files\NVIDIA Corporation"
# The longest wait for one answer of ngfx-mcp (opening a 144 MB trace took a few seconds,
# 2026-12-17; the longest query, the metric samples, ~1 s).
MCP_TIMEOUT_S = 300


def read_kv_table(path):
    """The export's per-frame tables (`GPUTRACE_FRAME.xls`, `FRAME.xls`): `<metric>\\t<value>...`
    a line, a value a traced frame; the frames' mean (a sum's mean is its amount a frame)."""
    out = {}
    with open(path, encoding="utf-8", errors="replace") as f:
        lines = f.readlines()
    for line in lines:
        k, *vs = line.rstrip("\r\n").split("\t")
        try:
            nums = [float(v) for v in vs if v != ""]
            out[k] = sum(nums) / len(nums) if nums else None
        except ValueError:
            if k:
                out[k] = "\t".join(vs)
    return out


def read_regimes(path):
    """The export's regime table: a header of metric names, a row per regime (named first)."""
    with open(path, encoding="utf-8", errors="replace") as f:
        rows = [l.rstrip("\r\n").split("\t") for l in f if l.strip()]
    if len(rows) < 2:
        return []
    head = rows[0]
    out = []
    for r in rows[1:]:
        d = {"name": r[0]}
        for k, v in zip(head[1:], r[1:]):
            try:
                d[k] = float(v)
            except ValueError:
                pass
        out.append(d)
    return out


def first(table, names):
    for n in names:
        if n in table:
            return n, table[n]
    return None, None


def frame_summary(table):
    """The plan's metrics and the stall reasons from the frame table."""
    s = {}
    for name, keys in FRAME_METRICS:
        s[name] = first(table, keys)[1]
    warps = [table.get(w + ".avg.pct_of_peak_sustained_elapsed") for w in WARPS]
    s["sm__warps_active"] = sum(w for w in warps if w is not None) if any(w is not None for w in warps) else None
    s["pcie__write_bytes"] = table.get("pcie__write_bytes.sum")
    s["pcie__read_bytes"] = table.get("pcie__read_bytes.sum")
    s["gpu_frame_ms"] = None
    stalls = {k[len(STALL_PREFIX):-len(".avg.per_cycle_elapsed")]: v for k, v in table.items()
              if k.startswith(STALL_PREFIX) and k.endswith(".avg.per_cycle_elapsed") and isinstance(v, float)}
    tot = sum(stalls.values())
    s["stalls_pct"] = {k: 100 * v / tot for k, v in sorted(stalls.items(), key=lambda kv: -kv[1])} if tot else {}
    s["warps_unallocated_pct"] = table.get("GPUTrace.PCSampler.tpc__warps_inactive_sm_active.avg.pct_of_peak_sustained_elapsed")
    s["issue_pct"] = table.get("sm__inst_executed_realtime.avg.pct_of_peak_sustained_elapsed")
    return s


def attribute(ranges):
    """Each range's attributed time: every moment split evenly among the ranges running then.
    `ranges`: [(start, end, ...)]; returns ([attributed ns per range], busy ns (their union))."""
    ev = []
    for i, r in enumerate(ranges):
        if r[1] > r[0]:
            ev.append((r[0], 1, i))
            ev.append((r[1], -1, i))
    ev.sort(key=lambda e: (e[0], e[1]))
    share = [0.0] * len(ranges)
    active = set()
    busy = 0
    last = None
    for t, kind, i in ev:
        if active and last is not None and t > last:
            d = (t - last) / len(active)
            for j in active:
                share[j] += d
            busy += t - last
        last = t
        if kind == 1:
            active.add(i)
        else:
            active.discard(i)
    return share, busy


def range_means(ranges, samples):
    """Each range's time-weighted mean of a metric's samples [(start, end, value)], sorted and
    contiguous as the trace gives them; None where no sample overlaps."""
    starts = [s[0] for s in samples]
    out = []
    for r in ranges:
        a, b = r[0], r[1]
        k = max(bisect.bisect_right(starts, a) - 1, 0)
        num = den = 0.0
        while k < len(samples) and samples[k][0] < b:
            o = min(b, samples[k][1]) - max(a, samples[k][0])
            if o > 0:
                num += samples[k][2] * o
                den += o
            k += 1
        out.append(num / den if den else None)
    return out


def range_sums(ranges, samples):
    """Each range's share of a counted metric's samples (bytes): each sample's count spread
    evenly over its time."""
    starts = [s[0] for s in samples]
    out = []
    for r in ranges:
        a, b = r[0], r[1]
        k = max(bisect.bisect_right(starts, a) - 1, 0)
        tot = 0.0
        while k < len(samples) and samples[k][0] < b:
            o = min(b, samples[k][1]) - max(a, samples[k][0])
            if o > 0 and samples[k][1] > samples[k][0]:
                tot += samples[k][2] * o / (samples[k][1] - samples[k][0])
            k += 1
        out.append(tot)
    return out


class Mcp:
    """Nsight Graphics' query server over stdio (protocol 2026-07-28, `server/discover`)."""
    META = {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": {"name": "ngfx-frame", "version": "1"}}

    def __init__(self, exe):
        self.p = subprocess.Popen([exe, "--transport", "stdio", "--log-level", "error", "--profile", "native",
                                   "--tool-discovery", "flat-compact"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, cwd=os.path.dirname(exe))
        threading.Thread(target=lambda: [None for _ in self.p.stderr], daemon=True).start()
        # (Replies through a reader thread, so that a server that stops answering ends the run
        # with an error after MCP_TIMEOUT_S instead of hanging it.)
        self.lines = queue.Queue()
        threading.Thread(target=lambda: [self.lines.put(l) for l in iter(self.p.stdout.readline, b"")] + [self.lines.put(b"")], daemon=True).start()
        self.n = 0
        self.rpc("server/discover", {"protocolVersion": "2026-07-28", "capabilities": {}, "clientInfo": self.META["io.modelcontextprotocol/clientInfo"]})

    def rpc(self, method, params):
        self.n += 1
        params = dict(params, _meta=self.META)
        self.p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n").encode())
        self.p.stdin.flush()
        while True:
            try:
                line = self.lines.get(timeout=MCP_TIMEOUT_S)
            except queue.Empty:
                raise RuntimeError(f"ngfx-mcp gave no answer to {method} in {MCP_TIMEOUT_S} s") from None
            if not line:
                raise RuntimeError("ngfx-mcp ended")
            r = json.loads(line)
            if r.get("id") == self.n:
                return r

    def tool(self, name, args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})
        if "error" in r:
            raise RuntimeError(f"{name}: {r['error']}")
        res = r["result"]
        if res.get("structuredContent") is not None:
            return res["structuredContent"]
        for c in res.get("content", []):
            if c.get("type") == "text":
                return json.loads(c["text"])
        return {}

    def records(self, name, args, page=10000):
        """Every record of a paged query."""
        out, off = [], 0
        while True:
            r = self.tool(name, dict(args, limit=page, offset=off))
            if "records" not in r:
                raise RuntimeError(f"{name} {args.get('query')}: {r.get('message', r)}")
            out += r["records"]
            off += len(r["records"])
            if not r.get("records_truncated") or not r["records"]:
                return out

    def close(self):
        try:
            self.p.stdin.close()
            self.p.wait(10)
        except Exception:
            self.p.kill()


def find_mcp():
    for d in sorted(glob.glob(os.path.join(NGFX_DIR, "Nsight Graphics*")), reverse=True):
        p = os.path.join(d, "host", "windows-desktop-nomad-x64", "ngfx-mcp.exe")
        if os.path.exists(p):
            return p
    return None


def short_name(op):
    """A command's name without its index or index span: `vkCmdCopyBuffer (37-41)`."""
    return re.sub(r"\s*\([\d\s,-]+\)$", "", op)


def spv_index(spv_dir):
    """The port's module dump (`DS_NATIVE_SPV_DUMP=<dir>`): each module's bytes' SHA-1 to the
    program hash its `.prog` names (`program <hash>: ...`)."""
    out = {}
    for f in glob.glob(os.path.join(spv_dir, "*.spv")):
        prog = f[:-4] + ".prog"
        try:
            with open(prog, encoding="utf-8", errors="replace") as p:
                m = re.match(r"program ([0-9a-f]+)", p.readline())
            if m:
                with open(f, "rb") as b:
                    out[hashlib.sha1(b.read()).hexdigest()] = m.group(1)
        except OSError:
            continue
    return out


def read_trace(path, top, nshaders, nlines, spv=None):
    exe = find_mcp()
    if not exe:
        raise RuntimeError("ngfx-mcp.exe not found under " + NGFX_DIR)
    m = Mcp(exe)
    try:
        return trace_summary(m, path, top, nshaders, nlines, spv)
    finally:
        m.close()


def trace_summary(m, path, top, nshaders, nlines, spv=None):
    """The trace by range through a query client `m` (`Mcp`, or a stand-in with its `tool` and
    `records`). The shader profiler's queries are optional: a trace without its samples (taken
    without the profiler, or with the shader pipelines left out) gives its ranges and metrics
    without stall reasons. A metric missing from the trace's catalogue is None, not 0."""
    o = m.tool("gpu_trace.open_trace", {"path": os.path.abspath(path)})
    if "trace_id" not in o:
        raise RuntimeError(f"open_trace: {o.get('message', o)}")
    tid = o["trace_id"]
    info = o["trace_info"]
    T = lambda name, **a: m.tool("gpu_trace." + name, dict(a, trace_id=tid))
    R = lambda name, **a: m.records("gpu_trace." + name, dict(a, trace_id=tid))
    missing = []

    def optional(what, fn, empty):
        """A query the trace may not answer (no profiler samples): its empty value, noted."""
        try:
            return fn()
        except RuntimeError as e:
            missing.append(f"{what}: {str(e)[:120]}")
            return empty

    frames = R("get_timeline_structure", query="frames")
    queues = R("get_timeline_structure", query="queues", device_index=0)
    # (A queue range's pipeline_index is not the catalogue's: both name the VkPipeline handle.)
    pipes = collections.defaultdict(set)
    for p in optional("pipelines", lambda: R("get_shader_catalog", query="pipelines", device_index=0), []):
        pipes[p["name"]].update(p.get("shader_indices", []))
    shaders = {s["shader_index"]: s for s in optional("shaders", lambda: R("get_shader_catalog", query="shaders", device_index=0), [])}
    # A range group is a set of shaders (their modules' hashes): the pipelines of one program
    # made for different states (a draw program's ~1,650 draws in many pipelines) are one.
    by_mods = collections.defaultdict(set)

    def group_of(handle):
        sidx = pipes.get(handle, set())
        mods = sorted(shaders[i].get("shader_module_hash", "?") for i in sidx if i in shaders)
        key = "+".join(mods) if mods else handle
        by_mods[key].update(sidx)
        return key
    stall_names = {s["type_index"]: s["short_name"] for s in
                   optional("stall reasons", lambda: R("get_shader_catalog", query="stall_reason_types", device_index=0), [])}
    # Each shader's profiler samples and stall reasons (bottom-up tree merged by shader).
    tree = optional("shader profiler", lambda: R("get_shader_profile", query="function_scope_tree", device_index=0,
                                                   merge_type="shader", tree_type="bottom_up"), [])
    perf = {}
    total_samples = 0
    for node in tree:
        p = (node.get("performance") or {}).get("total") or {}
        total_samples += p.get("sample_count", 0)
        perf[node.get("shader_index")] = p
    # The ranges: pipeline bindings (draws, dispatches) and the other commands.
    ranges = []  # (start, end, key, queue)
    actions_in = collections.Counter()
    markers = []
    for q in queues:
        qi = q["queue_index"]
        pr = R("get_timeline_events", query="queue_ranges", device_index=0, queue_index=qi, kind="pipelines")
        prs = sorted(((r["time_range"]["start_ns"], r["time_range"]["end_ns"], ("pipe", group_of(r["name"].split(" |")[0])), qi) for r in pr))
        ranges += prs
        starts = [r[0] for r in prs]
        for a in R("get_timeline_events", query="queue_ranges", device_index=0, queue_index=qi, kind="actions"):
            t = a["time_range"]
            if a.get("type") in ("draw", "dispatch"):
                k = bisect.bisect_right(starts, t["start_ns"]) - 1
                if k >= 0 and prs[k][1] >= t["start_ns"]:
                    actions_in[prs[k][2]] += 1
            else:
                key = ("op", short_name(a["name"]))
                ranges.append((t["start_ns"], t["end_ns"], key, qi))
                actions_in[key] += 1
        try:
            for mk in R("get_timeline_events", query="markers", device_index=0, queue_index=qi):
                t = mk.get("time_range", {})
                if str(mk.get("name", "")).startswith("cs "):
                    markers.append((t.get("start_ns", 0), t.get("end_ns", 0), mk["name"][3:].strip()))
        except RuntimeError:
            pass  # (no label ranges in this trace)
    markers.sort()
    mstarts = [x[0] for x in markers]
    share, busy = attribute(ranges)
    # Metric samples over the whole trace, then each range's mean.
    cat = optional("metric catalogue", lambda: R("get_metric_catalog", query="metrics"), [])
    idx = {}
    for c in cat:
        for sm in c["sub_metrics"]:
            idx[(c["base_id"], sm["full_id"])] = (c["metric_index"], sm["sub_metric_index"])
    per_range = collections.defaultdict(lambda: [0.0] * len(ranges))
    found = set()
    for name, base, suffix in RANGE_METRICS:
        hit = [v for (b, f), v in idx.items() if b == base and f.endswith(suffix)]
        if not hit:
            continue
        found.add(name)
        mi, si = hit[0]
        smp = [(s["time_range"]["start_ns"], s["time_range"]["end_ns"], s["value"] or 0.0)
               for s in R("get_metric_data", query="samples", metric_index=mi, sub_metric_index=si)]
        vals = range_sums(ranges, smp) if name.startswith("pcie") else range_means(ranges, smp)
        acc = per_range[name]
        for i, v in enumerate(vals):
            acc[i] += v or 0.0
    groups = {}
    for i, r in enumerate(ranges):
        key = r[2]
        g = groups.setdefault(key, {"ns": 0.0, "raw_ns": 0, "ranges": 0, "w": collections.Counter(), "wt": 0.0,
                                    "pcie_w": 0.0, "pcie_r": 0.0, "programs": collections.Counter()})
        d = r[1] - r[0]
        g["ns"] += share[i]
        g["raw_ns"] += d
        g["ranges"] += 1
        g["pcie_w"] += per_range["pcie_w"][i]
        g["pcie_r"] += per_range["pcie_r"][i]
        for name in ("sm", "dram", "lts", "l1tex", "warps"):
            g["w"][name] += per_range[name][i] * d
        g["wt"] += d
        if key[0] == "pipe" and markers:
            # (The label ranges inside the pipeline's range: a pipeline is bound before the
            # label of its first dispatch begins.)
            k = bisect.bisect_left(mstarts, r[0])
            while k < len(markers) and markers[k][0] < r[1]:
                g["programs"][markers[k][2]] += 1
                k += 1
    nframes = max(len(frames), 1)
    out_groups = []
    for key, g in groups.items():
        item = {"key": f"{key[0]} {key[1][:18]}", "group": key[1], "ms_per_frame": g["ns"] / 1e6 / nframes, "raw_ms_per_frame": g["raw_ns"] / 1e6 / nframes,
                "ranges": g["ranges"], "actions": actions_in.get(key, 0),
                "pcie_write_mib_per_frame": g["pcie_w"] / 2**20 / nframes if "pcie_w" in found else None,
                "pcie_read_mib_per_frame": g["pcie_r"] / 2**20 / nframes if "pcie_r" in found else None}
        for name in ("sm", "dram", "lts", "l1tex", "warps"):
            item[name] = g["w"][name] / g["wt"] if g["wt"] and name in found else None
        if key[0] == "pipe":
            sidx = sorted(by_mods.get(key[1], ()))
            sh = [shaders[s] for s in sidx if s in shaders]
            # (No shaders known when the trace left the shader pipelines out.)
            item["kind"] = "dispatch" if any(s["type"] == "compute" for s in sh) else "draw" if sh else "pipeline"
            item["shaders"] = [f"{s['type'][:4]} {s.get('shader_module_hash', '?')}" for s in sh]
            item["shader_indices"] = sidx
            item["programs"] = [h for h, _ in g["programs"].most_common(3)]
            st = collections.Counter()
            n = 0
            for s in sidx:
                pf = perf.get(s, {})
                n += pf.get("sample_count", 0)
                for x in pf.get("stall_reasons", []):
                    st[stall_names.get(x["type_index"], str(x["type_index"]))] += x["sample_count"]
            item["samples_pct"] = 100 * n / total_samples if total_samples else None
            item["stalls"] = [(k, 100 * v / n) for k, v in st.most_common(4)] if n else []
        else:
            item["kind"] = "op"
        out_groups.append(item)
    out_groups.sort(key=lambda x: -x["ms_per_frame"])
    # The port's program hashes by the modules' bytes (`--spv`, the module dump), for the
    # listed ranges and shaders only (a query a shader).
    prog_of = {}

    def program(si):
        if spv is None:
            return None
        if si not in prog_of:
            r = optional(f"shader {si}'s bytecode", lambda: T("get_shader_code", query="binary", device_index=0, kind="bytecode",
                                                              shader_index=si, file_index=0), {})
            data = (r.get("payload") or {}).get("data")
            prog_of[si] = spv.get(hashlib.sha1(base64.b64decode(data)).hexdigest()) if data else None
        return prog_of[si]

    for item in out_groups[:top]:
        if item["kind"] != "op" and not item.get("programs"):
            item["programs"] = [p for p in (program(si) for si in item["shader_indices"]) if p]
    # The costliest shaders by samples, with their hottest lines.
    hot = []
    for node in tree:
        si = node.get("shader_index")
        if si is None or len(hot) >= nshaders:
            continue
        p = (node.get("performance") or {}).get("total") or {}
        s = shaders.get(si, {})
        item = {"shader_index": si, "type": s.get("type"), "module": s.get("shader_module_hash"), "name": node.get("display_name"),
                "samples_pct": 100 * p.get("sample_count", 0) / total_samples if total_samples else None,
                "stalls": [(stall_names.get(x["type_index"]), x["percent_of_scope"]) for x in p.get("stall_reasons", [])[:4]],
                "pipelines": [n for n, ss in pipes.items() if si in ss][:4], "program": program(si), "lines": []}
        hs = optional(f"shader {si}'s hot lines", lambda: T("get_shader_profile", query="hotspots_shader", device_index=0, shader_index=si,
                                                             source_type="intermediate", include_source_line_text=True, limit=nlines), {})
        for h in hs.get("records", []):
            loc = h.get("source_location", {})
            hp = h.get("performance", {})
            item["lines"].append({"line": loc.get("line_number"), "text": (loc.get("source_line") or {}).get("text", "").strip(),
                                  "samples_pct_of_shader": 100 * hp.get("sample_count", 0) / p["sample_count"] if p.get("sample_count") else None,
                                  "stalls": [(stall_names.get(x["type_index"]), x["percent_of_scope"]) for x in hp.get("stall_reasons", [])[:2]]})
        hot.append(item)
    unattr = perf.get(None, {})
    optional("close", lambda: T("close_trace"), None)
    return {"trace": path, "frames": nframes, "trace_ms": info["trace_time_range"]["duration_ns"] / 1e6,
            "busy_ms_per_frame": busy / 1e6 / nframes, "queues": [(q["queue_index"], q["type"], q["action_count"]) for q in queues],
            "label_ranges": len(markers), "groups": out_groups, "shaders": hot, "total_samples": total_samples,
            "unattributed_pct": 100 * unattr.get("sample_count", 0) / total_samples if total_samples else None,
            "unattributed_stalls": [(stall_names.get(x["type_index"]), x["percent_of_scope"]) for x in unattr.get("stall_reasons", [])[:3]],
            "metrics_missing": [n for n in dict.fromkeys(x[0] for x in RANGE_METRICS) if n not in found], "queries_unanswered": missing}


def fmt(v, f="{:.1f}"):
    return "-" if v is None else f.format(v)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("run")
    ap.add_argument("--top", type=int, default=10, help="ranges (pipelines and commands) listed")
    ap.add_argument("--shaders", type=int, default=5, help="costliest shaders with their hot lines")
    ap.add_argument("--lines", type=int, default=6, help="hot lines a shader")
    ap.add_argument("--draws", type=int, default=5, help="costliest draw pipelines listed apart")
    ap.add_argument("--no-trace", action="store_true", help="the export's tables only")
    ap.add_argument("--spv", help="the port's module dump (DS_NATIVE_SPV_DUMP) to name compute shaders by program hash")
    ap.add_argument("--json", help="everything also as JSON here (keep it in local-data)")
    a = ap.parse_args()
    base = os.path.join(a.run, "ngfx", "BASE")
    out = {"run": a.run}
    fpath = os.path.join(base, "GPUTRACE_FRAME.xls")
    if os.path.exists(fpath):
        fs = frame_summary(read_kv_table(fpath))
        fr = os.path.join(base, "FRAME.xls")
        if os.path.exists(fr):
            fs["gpu_frame_ms"] = read_kv_table(fr).get("GPU frame time")
        out["frame"] = fs
        print(f"frame (the export, {fpath}):")
        print(f"  {'gpu_frame_ms':22s} {fmt(fs.get('gpu_frame_ms'), '{:.2f}')} ms (the traced frames' mean)")
        for k in ("sm__throughput", "dram__throughput", "lts__throughput", "l1tex__throughput", "pcie__throughput", "sm__warps_active", "issue_pct", "warps_unallocated_pct"):
            print(f"  {k:22s} {fmt(fs.get(k))} %")
        print(f"  {'pcie__write_bytes':22s} {fmt(fs['pcie__write_bytes'] and fs['pcie__write_bytes'] / 2**20)} MiB   (read {fmt(fs['pcie__read_bytes'] and fs['pcie__read_bytes'] / 2**20)} MiB)")
        print("  why warps did not issue (share of the sampled warps): " + ", ".join(f"{k} {v:.0f}%" for k, v in list(fs["stalls_pct"].items())[:8]))
    rpath = os.path.join(base, "GPUTRACE_REGIMES.xls")
    if os.path.exists(rpath):
        regs = read_regimes(rpath)
        out["regimes"] = regs
        if regs:
            # (With DS_NATIVE_LABELS=all, a row a label range: ~4,000-4,400 in a 3-frame trace of
            # view 15, 2026-12-18. Only counted here: the rows carry no duration.)
            names = collections.Counter(r["name"] for r in regs)
            print(f"regimes: {len(regs)} rows, {len(names)} names (the label ranges; their time is in the trace section)")
    traces = sorted(glob.glob(os.path.join(a.run, "ngfx", "*.ngfx-gputrace")))
    if traces and not a.no_trace:
        t = read_trace(traces[-1], a.top, a.shaders, a.lines, spv_index(a.spv) if a.spv else None)
        out["trace_data"] = t
        print(f"\ntrace {os.path.basename(t['trace'])}: {t['frames']} frame(s) in {t['trace_ms']:.1f} ms; GPU busy {t['busy_ms_per_frame']:.2f} ms a frame; "
              f"queues {t['queues']}; label ranges {t['label_ranges']}")
        print(f"\nthe {a.top} costliest ranges (ms a frame attributed, raw; % means over their time; stall reasons of their shaders' samples):")
        print(f"  {'range':24s} {'kind':8s} {'ms':>6s} {'raw':>6s} {'n':>5s} {'SM':>5s} {'VRAM':>5s} {'L2':>5s} {'L1':>5s} {'warps':>5s} {'TX MiB':>6s} {'RX MiB':>6s}  program / shaders; stalls")
        for g in t["groups"][:a.top]:
            names = " ".join(g.get("programs") or []) or " ".join(g.get("shaders", [])) or ""
            st = ", ".join(f"{k} {v:.0f}%" for k, v in g.get("stalls", []))
            print(f"  {g['key'][:24]:24s} {g['kind']:8s} {g['ms_per_frame']:6.2f} {g['raw_ms_per_frame']:6.2f} {g['actions'] or g['ranges']:5d} "
                  f"{fmt(g['sm']):>5s} {fmt(g['dram']):>5s} {fmt(g['lts']):>5s} {fmt(g['l1tex']):>5s} {fmt(g['warps']):>5s} {fmt(g['pcie_write_mib_per_frame'], '{:.2f}'):>6s} {fmt(g['pcie_read_mib_per_frame'], '{:.2f}'):>6s}  {names}; {st}")
        draws = [g for g in t["groups"] if g["kind"] == "draw"][:a.draws]
        if draws:
            print(f"  the {len(draws)} costliest draw pipelines:")
            for g in draws:
                st = ", ".join(f"{k} {v:.0f}%" for k, v in g.get("stalls", []))
                print(f"  {g['key'][:24]:24s} {g['kind']:8s} {g['ms_per_frame']:6.2f} {g['raw_ms_per_frame']:6.2f} {g['actions'] or g['ranges']:5d} "
                      f"{fmt(g['sm']):>5s} {fmt(g['dram']):>5s} {fmt(g['lts']):>5s} {fmt(g['l1tex']):>5s} {fmt(g['warps']):>5s} {fmt(g['pcie_write_mib_per_frame'], '{:.2f}'):>6s} {fmt(g['pcie_read_mib_per_frame'], '{:.2f}'):>6s}  {' '.join(g.get('shaders', []))}; {st}")
        tot = sum(g["ms_per_frame"] for g in t["groups"])
        kinds = collections.defaultdict(float)
        for g in t["groups"]:
            kinds[g["kind"]] += g["ms_per_frame"]
        print("  by kind: " + ", ".join(f"{k} {v:.2f} ms" for k, v in sorted(kinds.items(), key=lambda kv: -kv[1])) + f" (all {tot:.2f})")
        if t["metrics_missing"]:
            print("  not in this trace's metrics (shown as -): " + ", ".join(t["metrics_missing"]))
        for q in t["queries_unanswered"]:
            print(f"  not answered: {q}")
        print(f"\nshader profiler: {t['total_samples']} samples; unattributed {fmt(t['unattributed_pct'])} % (" +
              ", ".join(f"{k} {v:.0f}%" for k, v in t["unattributed_stalls"]) + ")")
        for s in t["shaders"]:
            print(f"  shader {s['shader_index']} {s['type']} {s['module']} (program {s['program'] or '?'}): {fmt(s['samples_pct'])} % of samples; pipelines {s['pipelines']}; "
                  + ", ".join(f"{k} {v:.0f}%" for k, v in s["stalls"]))
            for ln in s["lines"]:
                print(f"      line {ln['line']}: {fmt(ln['samples_pct_of_shader'])} %  " + ", ".join(f"{k} {v:.0f}%" for k, v in ln["stalls"]) + f"   {ln['text'][:90]}")
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump(out, f, indent=1)


if __name__ == "__main__":
    main()
