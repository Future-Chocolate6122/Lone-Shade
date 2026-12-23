#!/usr/bin/env python3
"""Flicker, darkening and jumps in a `burst` of the frames shown (a loading screen's fog).

    python scripts/burst-flicker.py <run folder> [<burst name>...] [--cells 32]

Every picture is averaged into cells. A frame's "there and back" is the most a cell departs from the
mean of the frames before and after it (a flicker, or a generated frame that does not lie between its
neighbours); its "jump" the most a cell changes from the frame before; its brightness the mean of
all. The frames that stand out are listed, with their place between the title's frames (`sub`: 0 the
first shown for a title's frame).
"""
import argparse
import csv
import pathlib
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor

from PIL import Image


def cells(path, n):
    im = Image.open(path).convert("L")
    return im.resize((n, max(1, n * im.height // im.width)), Image.BOX).tobytes()


def pct(v, p):
    s = sorted(v)
    return s[min(len(s) - 1, int(len(s) * p / 100))] if s else 0.0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run", type=pathlib.Path)
    ap.add_argument("names", nargs="*")
    ap.add_argument("--cells", type=int, default=32)
    a = ap.parse_args()
    for table in sorted(a.run.glob("*.csv")):
        if a.names and table.stem not in a.names:
            continue
        rows = [r for r in csv.DictReader(table.open(encoding="utf-8")) if (a.run / r["file"]).exists()]
        if len(rows) < 3 or "sub" not in rows[0]:
            continue
        with ThreadPoolExecutor(8) as pool:
            c = list(pool.map(lambda r: cells(a.run / r["file"], a.cells), rows))
        us = [int(r["us"]) for r in rows]
        light = [sum(x) / len(x) for x in c]
        jump = [0.0] + [max(abs(p - q) for p, q in zip(c[i], c[i - 1])) for i in range(1, len(c))]
        back = [0.0] + [max(abs(q - (p + r) / 2) for p, q, r in zip(c[i - 1], c[i], c[i + 1])) for i in range(1, len(c) - 1)] + [0.0]
        print(f"\n== {table.stem}: {len(rows)} pictures over {(us[-1] - us[0]) / 1e6:.1f} s")
        print("   brightness a second:", " ".join(f"{v:.0f}" for v in (lambda d: [sum(d[k]) / len(d[k]) for k in sorted(d)])(
            (lambda d: [d[(u - us[0]) // 1000000].append(l) for u, l in zip(us, light)] and d)(defaultdict(list)))))
        for name, v in (("jump", jump), ("there and back", back)):
            print(f"   {name}: p50 {pct(v, 50):.1f}, p95 {pct(v, 95):.1f}, p99 {pct(v, 99):.1f}, max {max(v):.1f}")
        by = defaultdict(list)
        for r, b in zip(rows, back):
            by[r["sub"]].append(b)
        print("   there and back by place:", ", ".join(f"{k}: {pct(v, 95):.1f} (p95 of {len(v)})" for k, v in sorted(by.items())))
        print("   the most:", ", ".join(f"{rows[i]['file']} +{(us[i] - us[0]) / 1e6:.2f} s back {back[i]:.0f} jump {jump[i]:.0f} sub {rows[i]['sub']}"
                                         for i in sorted(range(len(rows)), key=lambda i: -back[i])[:8]))


if __name__ == "__main__":
    main()
