#!/usr/bin/env python3
"""Checks of scripts/ngfx-frame.py's own arithmetic on small made-up tables (no trace, no game
data): the export's tables read, the overlap split of the ranges' time, the samples' means and
sums over a range.

    python scripts/test_ngfx_frame.py
"""
import importlib.util, os, tempfile, unittest

_spec = importlib.util.spec_from_file_location("ngfx_frame", os.path.join(os.path.dirname(os.path.abspath(__file__)), "ngfx-frame.py"))
nf = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(nf)


def _write(text):
    f = tempfile.NamedTemporaryFile("w", suffix=".xls", delete=False, encoding="utf-8")
    f.write(text)
    f.close()
    return f.name


class FrameTable(unittest.TestCase):
    def test_plan_metrics_and_stalls(self):
        path = _write("\n".join([
            "GPUTrace.sm__throughput.avg.pct_of_peak_sustained_elapsed\t12.5",
            "dram__sectors.avg.pct_of_peak_sustained_elapsed\t6",
            "GPUTrace.lts__throughput.avg.pct_of_peak_sustained_elapsed\t4",
            "GPUTrace.l1tex__throughput.avg.pct_of_peak_sustained_elapsed\t8",
            "tpc__warps_active_shader_ps_realtime.avg.pct_of_peak_sustained_elapsed\t3",
            # (A traced frame a column: three frames, their mean.)
            "tpc__warps_active_shader_cs_queue_sync_realtime.avg.pct_of_peak_sustained_elapsed\t8\t9\t10",
            "pcie__write_bytes.sum\t2097152",
            "GPUTrace.PCSampler.tpc__warps_issue_stalled_long_scoreboard_pipe_l1tex.avg.per_cycle_elapsed\t3",
            "GPUTrace.PCSampler.tpc__warps_issue_stalled_selected.avg.per_cycle_elapsed\t1",
            "event_text\ttime_ms",
        ]) + "\n")
        try:
            s = nf.frame_summary(nf.read_kv_table(path))
        finally:
            os.unlink(path)
        self.assertEqual(s["sm__throughput"], 12.5)
        # (No dram__throughput in the export: VRAM's sectors stand for it.)
        self.assertEqual(s["dram__throughput"], 6)
        self.assertEqual(s["sm__warps_active"], 12)
        self.assertEqual(s["pcie__write_bytes"], 2097152)
        self.assertEqual(list(s["stalls_pct"]), ["long_scoreboard_pipe_l1tex", "selected"])
        self.assertAlmostEqual(s["stalls_pct"]["long_scoreboard_pipe_l1tex"], 75.0)

    def test_regimes_header_only_and_rows(self):
        head = "flattened_event_name\tGPUTrace.sm__throughput.avg.pct_of_peak_sustained_elapsed\n"
        p1, p2 = _write(head + "\n"), _write(head + "cs 1234\t40\n")
        try:
            self.assertEqual(nf.read_regimes(p1), [])
            r = nf.read_regimes(p2)
        finally:
            os.unlink(p1)
            os.unlink(p2)
        self.assertEqual(r[0]["name"], "cs 1234")
        self.assertEqual(r[0]["GPUTrace.sm__throughput.avg.pct_of_peak_sustained_elapsed"], 40.0)


class Ranges(unittest.TestCase):
    def test_overlap_split_evenly(self):
        # A alone 0-10, A and B 10-20, B alone 20-30, C later alone 40-50 (a gap 30-40).
        share, busy = nf.attribute([(0, 20, "A"), (10, 30, "B"), (40, 50, "C")])
        self.assertEqual(share, [15.0, 15.0, 10.0])
        self.assertEqual(busy, 40)

    def test_empty_range_takes_nothing(self):
        share, busy = nf.attribute([(5, 5, "A"), (0, 10, "B")])
        self.assertEqual(share, [0.0, 10.0])
        self.assertEqual(busy, 10)

    def test_sample_means_and_sums(self):
        samples = [(0, 10, 10.0), (10, 20, 30.0), (20, 30, 0.0)]
        means = nf.range_means([(5, 15), (10, 20), (25, 26), (40, 50)], samples)
        self.assertEqual(means[:3], [20.0, 30.0, 0.0])
        self.assertIsNone(means[3])
        # A count spread over its sample's time: half of 10 plus half of 30.
        self.assertEqual(nf.range_sums([(5, 15)], samples), [20.0])

    def test_command_names_without_their_index(self):
        self.assertEqual(nf.short_name("vkCmdCopyBuffer (12)"), "vkCmdCopyBuffer")
        self.assertEqual(nf.short_name("vkCmdCopyBuffer (37-41)"), "vkCmdCopyBuffer")
        self.assertEqual(nf.short_name("vkCmdFillBuffer"), "vkCmdFillBuffer")



class FakeTrace:
    """A stand-in for ngfx-mcp's answers on a made-up trace: one queue with two compute
    pipelines (A 0-100 us, B 100-150 us) and a copy (150-200 us), metric samples of 50 us.
    `profiler=False`: the shader profiler's queries go unanswered, as `Mcp.records` does with a
    reply without records (a trace taken without the profiler). `metrics`: the catalogue's
    metrics by base id."""

    def __init__(self, profiler=True, metrics=("GPUTrace.sm__throughput", "dram__sectors", "pcie__read_bytes")):
        self.profiler = profiler
        self.metrics = metrics

    def tool(self, name, args):
        if name == "gpu_trace.open_trace":
            return {"trace_id": "t", "trace_info": {"trace_time_range": {"duration_ns": 200000}}}
        if name == "gpu_trace.get_shader_profile":
            if not self.profiler:
                return {"error_code": "gpu_trace_shader_profile_unavailable", "message": "no samples"}
            return {"records": []}
        return {}

    def records(self, name, args):
        q, kind = args.get("query"), args.get("kind")
        span = lambda a, b: {"start_ns": a, "end_ns": b, "duration_ns": b - a}
        if q == "frames":
            return [{"index": 0}]
        if q == "queues":
            return [{"queue_index": 0, "type": "graphics", "action_count": 3}]
        if q == "queue_ranges" and kind == "pipelines":
            return [{"name": "0xa | VkPipeline", "time_range": span(0, 100000)}, {"name": "0xb | VkPipeline", "time_range": span(100000, 150000)}]
        if q == "queue_ranges" and kind == "actions":
            return [{"type": "dispatch", "name": "vkCmdDispatch (0)", "time_range": span(0, 100000)},
                    {"type": "dispatch", "name": "vkCmdDispatch (1)", "time_range": span(100000, 150000)},
                    {"type": "copy", "name": "vkCmdCopyBuffer (2)", "time_range": span(150000, 200000)}]
        if q == "markers":
            raise RuntimeError("no markers")
        if q == "pipelines":
            return [{"name": "0xa", "shader_indices": [0]}, {"name": "0xb", "shader_indices": [1]}]
        if q == "shaders":
            return [{"shader_index": 0, "type": "compute", "shader_module_hash": "0xaa"},
                    {"shader_index": 1, "type": "compute", "shader_module_hash": "0xbb"}]
        if q in ("stall_reason_types", "function_scope_tree"):
            if not self.profiler:
                raise RuntimeError(f"gpu_trace.get_shader_profile {q}: no samples")
            if q == "stall_reason_types":
                return [{"type_index": 13, "short_name": "LGSB"}]
            return [{"shader_index": 0, "display_name": "a", "performance": {"total": {"sample_count": 10, "stall_reasons": [{"type_index": 13, "sample_count": 10, "percent_of_scope": 100.0}]}}},
                    {"shader_index": 1, "display_name": "b"}]
        if q == "metrics":
            subs = {"GPUTrace.sm__throughput": "GPUTrace.sm__throughput.avg.pct_of_peak_sustained_elapsed",
                    "dram__sectors": "dram__sectors.avg.pct_of_peak_sustained_elapsed", "pcie__read_bytes": "pcie__read_bytes.sum"}
            return [{"base_id": b, "metric_index": i, "sub_metrics": [{"full_id": subs[b], "sub_metric_index": 0}]} for i, b in enumerate(self.metrics)]
        if q == "samples":
            value = {0: 40.0, 1: 10.0, 2: 1048576.0}[args["metric_index"]]
            return [{"time_range": span(t, t + 50000), "value": value} for t in range(0, 200000, 50000)]
        raise AssertionError(f"unexpected query {name} {args}")


class TraceSummary(unittest.TestCase):
    def test_without_profiler_the_ranges_still_come(self):
        t = nf.trace_summary(FakeTrace(profiler=False), "x.ngfx-gputrace", 10, 5, 4)
        g = {x["key"]: x for x in t["groups"]}
        self.assertAlmostEqual(g["pipe 0xaa"]["ms_per_frame"], 0.1)
        self.assertAlmostEqual(g["op vkCmdCopyBuffer"]["ms_per_frame"], 0.05)
        self.assertEqual(g["pipe 0xaa"]["sm"], 40.0)
        self.assertEqual(g["pipe 0xaa"]["stalls"], [])
        self.assertIsNone(g["pipe 0xaa"]["samples_pct"])
        self.assertEqual(t["total_samples"], 0)
        self.assertEqual(t["shaders"], [])
        self.assertTrue(any("shader profiler" in q for q in t["queries_unanswered"]))

    def test_with_profiler_stalls_and_hot_shaders(self):
        t = nf.trace_summary(FakeTrace(), "x.ngfx-gputrace", 10, 5, 4)
        g = {x["key"]: x for x in t["groups"]}
        self.assertEqual(g["pipe 0xaa"]["stalls"], [("LGSB", 100.0)])
        # (A tree node without performance data counts nothing and does not fail.)
        self.assertEqual([s["shader_index"] for s in t["shaders"]], [0, 1])
        self.assertEqual(t["shaders"][1]["samples_pct"], 0.0)

    def test_a_missing_metric_is_none_not_zero(self):
        t = nf.trace_summary(FakeTrace(metrics=("GPUTrace.sm__throughput",)), "x.ngfx-gputrace", 10, 5, 4)
        g = {x["key"]: x for x in t["groups"]}["pipe 0xaa"]
        self.assertEqual(g["sm"], 40.0)
        self.assertIsNone(g["dram"])
        self.assertIsNone(g["warps"])
        self.assertIsNone(g["pcie_read_mib_per_frame"])
        self.assertIsNone(g["pcie_write_mib_per_frame"])
        self.assertIn("dram", t["metrics_missing"])
        # With the metric there, a measured value (1 MiB over each 50 us sample: 2 MiB in 0-100 us).
        g = {x["key"]: x for x in nf.trace_summary(FakeTrace(), "x.ngfx-gputrace", 10, 5, 4)["groups"]}["pipe 0xaa"]
        self.assertEqual(g["dram"], 10.0)
        self.assertAlmostEqual(g["pcie_read_mib_per_frame"], 2.0)


if __name__ == "__main__":
    unittest.main()
