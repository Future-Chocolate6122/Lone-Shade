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
            "tpc__warps_active_shader_cs_queue_sync_realtime.avg.pct_of_peak_sustained_elapsed\t9",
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


if __name__ == "__main__":
    unittest.main()
