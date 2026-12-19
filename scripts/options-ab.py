#!/usr/bin/env python3
"""The game's own options against its values, from one session (`perf-run.ps1 -RouteViews
-RouteOptions '<name>=<value>,...'`): for each option and view the frame time with it less that of
the windows with the game's values right before and after it, and their spread.

    python scripts/options-ab.py <run> [<run> ...]
"""
import json
import re
import statistics as st
import sys
from pathlib import Path

RUNS = Path(__file__).resolve().parent.parent / "local-data" / "runs"
WINDOW = re.compile(r"frames at opt (v\d+) (\d+) (\d+): (\d+) intervals, [\d.]+ flips/s; ms mean ([\d.]+), p50 ([\d.]+)")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    diffs, base, names = {}, {}, {}
    for run in sys.argv[1:]:
        d = RUNS / run
        route = json.loads((d / "perf-run.json").read_text(encoding="utf-8-sig"))["route"]
        options = [o for o in (route.get("options") or "").split(",") if o.strip()]
        views = {}
        for m in WINDOW.finditer((d / "dsport.log").read_text(encoding="utf-8", errors="replace")):
            views.setdefault(m[1], []).append((int(m[2]), float(m[5])))
        for v, w in views.items():
            base.setdefault(v, []).extend(ms for k, ms in w if k == 0)
            for i in range(1, len(w) - 1):
                k, ms = w[i]
                if k and w[i - 1][0] == 0 and w[i + 1][0] == 0:
                    diffs.setdefault((options[k - 1], v), []).append(ms - (w[i - 1][1] + w[i + 1][1]) / 2)
    views = sorted(base)
    print("the game's values, ms a frame: " + ", ".join(f"{v} {st.mean(base[v]):.2f} (sd {st.pstdev(base[v]):.2f})" for v in views))
    rows = []
    for o in dict.fromkeys(o for o, _ in diffs):
        per = [st.mean(diffs[o, v]) for v in views if (o, v) in diffs]
        rows.append((st.mean(per), o))
    print(f"{'option':58} {'mean':>6}  " + "  ".join(f"{v:>14}" for v in views))
    for mean, o in sorted(rows):
        cells = []
        for v in views:
            x = diffs.get((o, v))
            cells.append(f"{st.mean(x):+6.2f} ({min(x):+.1f},{max(x):+.1f})"[:18] if x else "-")
        print(f"{o:58} {mean:+6.2f}  " + "  ".join(f"{c:>14}" for c in cells))


if __name__ == "__main__":
    main()
