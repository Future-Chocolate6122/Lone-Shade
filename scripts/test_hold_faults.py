#!/usr/bin/env python3
"""Checks of scripts/hold-faults.py on a small made-up log (no game data): the fault and hitch
lines read, a fault's stop overlapping a long frame, the pressure and drain marks, the rule.

    python scripts/test_hold_faults.py
"""
import importlib.util, os, unittest

_spec = importlib.util.spec_from_file_location("hold_faults", os.path.join(os.path.dirname(os.path.abspath(__file__)), "hold-faults.py"))
hf = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(hf)

LOG = [
    "[  1000.000][native-exec] I: held page fault: t 950.0 thread native-walk page 0x1000 waited 2.00",
    # A 50 ms frame from 960 to 1010: the first fault's stop (950-952) misses it.
    "[  1010.000][vblank] I: hitch: flip 10 took 50 ms (median 17): x; y",
    "[  1020.000][native-exec] I: held page fault: t 1005.0 thread native-walk page 0x2000 waited 1.00",
    # A 34 ms hitch: not a long frame.
    "[  1100.000][vblank] I: hitch: flip 12 took 34 ms (median 17): x; y",
    "[  1100.500][native-exec] I: held page fault: t 1080.0 thread native-walk page 0x3000 waited 1.00",
    "[  2000.000][native-exec-memory] I: native exec: memory pressure on: textures unused",
    "[  2100.000][vblank] I: hitch: flip 20 took 67 ms (median 17): x; y",
    "[  2101.000][native-exec] I: held page fault: t 2050.0 thread native-records page 0x4000 waited 1.50",
    "[  2200.000][native-exec-memory] I: native exec: memory pressure off (1 MiB free",
    "[  3000.000][native-exec] I: native exec: 8 images given back draining a slab at flip 300",
    "[  3100.000][vblank] I: hitch: flip 30 took 45 ms (median 17): x; y",
    "[  3101.000][native-exec] I: held page fault: t 3070.0 thread native-walk page 0x5000 waited 3.00",
    "[  3200.000][BPE] I: frames at 1-1 01: 600 intervals, 40.00 flips/s",
]


class Cross(unittest.TestCase):
    def setUp(self):
        self.faults, self.frames, self.pressure, self.drains, self.windows, self.paced, self.span = hf.parse(LOG)

    def test_parse(self):
        self.assertEqual(len(self.faults), 5)
        self.assertEqual(self.faults[0], (950.0, "native-walk", 0x1000, 2.0))
        self.assertEqual([f[2] for f in self.frames], [10, 20, 30])  # the 34 ms one left out
        self.assertEqual(self.frames[0][:2], (960.0, 1010.0))
        self.assertEqual(self.pressure, [(2000.0, 2200.0)])
        self.assertEqual(self.drains, [3000.0])
        self.assertEqual(self.windows, [(3200.0, "1-1 01")])
        self.assertEqual((self.paced, self.span), ([], None))

    def test_paced(self):
        lines = [
            "[  100.000][vblank] I: pace: flip 1 hand 1 queued 1 ready 1 tick 100.00 (vblank 1) presenter",
            "[  117.000][vblank] I: pace: flip 2 hand 1 queued 1 ready 1 tick 116.70 (vblank 2) presenter",
            # 45 ms from flip 2 to 3: a long frame although no hitch line names it.
            "[  162.000][vblank] I: pace: flip 3 hand 1 queued 1 ready 1 tick 161.70 (vblank 5) presenter",
            # Flip 5 after flip 3 (a gap in the lines): no frame taken across it.
            "[  300.000][vblank] I: pace: flip 5 hand 1 queued 1 ready 1 tick 300.00 (vblank 9) presenter",
            "[  301.000][native-exec] I: held page fault: t 150.0 thread native-walk page 0x1000 waited 0.50",
        ]
        faults, frames, _, _, _, paced, span = hf.parse(lines)
        self.assertEqual(frames, [])
        self.assertEqual(len(paced), 1)
        self.assertAlmostEqual(paced[0][3], 45.0)
        self.assertEqual(span, (100.0, 300.0))
        stats, _ = hf.cross(faults, paced, [], [])
        self.assertEqual(stats["native-walk"][:2], [1, 1])

    def test_cross(self):
        stats, rows = hf.cross(self.faults, self.frames, self.pressure, self.drains)
        # native-walk: 4 faults; in a long frame the one at 1005 (frame 10) and at 3070 (frame 30,
        # 100 ms after a drain); the one at 950 ends before frame 10, the one at 1080 is in a
        # 34 ms frame.
        self.assertEqual(stats["native-walk"][:3], [4, 2, 1])
        self.assertAlmostEqual(stats["native-walk"][3], 7.0)
        self.assertEqual(stats["native-walk"][4], 3.0)
        self.assertEqual(stats["native-records"][:3], [1, 1, 1])
        marks = {r[0][2]: r[2] for r in rows if r[1]}
        self.assertEqual(marks, {0x2000: "", 0x4000: "pressure", 0x5000: "drain"})

    def test_rule(self):
        stats, _ = hf.cross(self.faults, self.frames, self.pressure, self.drains)
        self.assertTrue(hf.rule(stats, "native-walk"))  # 2 of 4: half counts
        stats["native-walk"][1] = 1
        self.assertFalse(hf.rule(stats, "native-walk"))
        self.assertFalse(hf.rule(stats, "native-list"))  # no faults


if __name__ == "__main__":
    unittest.main()
