#!/usr/bin/env python3
"""The glitch check: a session's pictures of the same views in the control's form and in others
(`perf-run.ps1 -Route 1-1 -RouteViews -RouteAbShots 1,2`, ab_<view>_i<turn>f<form>_<picture>),
each form's measured against the control's taken just before and after it in the same session.

Each picture of a form is compared with the same picture of the control's turns before and after
it; what the scene changes on its own (water, flames, fog, clouds before the sun, the camera's
timing) is the most any two of the view's controls differ. For every view, the alarms:
- black / bright: dots unlike their surroundings (NaN, fireflies) the controls have not;
- colour: strong green, cyan or magenta the controls have not;
- blotch: a 32-pixel block whose mean differs from both controls far more than they from each other;
- exposure: the picture's mean brightness away from both controls';
- flicker: consecutive stills that differ more than the controls' do.
And, not alarms: the share of pixels that change (more than 8 of 255) over the controls' own.

Writes a map of the differences (control, form, difference x8) for the worst picture of each form
to the run folder (glitch-<form>-<view>.png). Exit code 1 when there is an alarm.

    python scripts/glitch-check.py <run> [--names a,b,...]     (names by form number, from 1)
"""
import argparse
import re
import statistics
import sys
from collections import defaultdict
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops, ImageFilter, ImageStat

RUNS = Path(__file__).resolve().parent.parent / "local-data" / "runs"
NAME = re.compile(r"ab_(\d+_\d+_\d+)_i(\d+)f(\d+)_([sm]\d+)")
SIZE = (1280, 720)
BLOCK = 32


def share(im, over):
    """The share of a grey image's pixels over `over`."""
    h = im.histogram()
    return sum(h[over + 1:]) / sum(h)


def biggest(*ims):
    out = ims[0]
    for x in ims[1:]:
        out = ImageChops.lighter(out, x)
    return out


class Pic:
    """A picture's measures."""

    def __init__(self, path):
        full = Image.open(path).convert("RGB")
        self.rgb = full.resize(SIZE, Image.BOX)
        self.grey = self.rgb.convert("L")
        self.mean = ImageStat.Stat(self.grey).mean[0]
        g = full.convert("L")
        # (Dots: against the median of their 5x5 surroundings, at the picture's own resolution.)
        med = g.filter(ImageFilter.MedianFilter(5))
        self.bright = sum(ImageChops.subtract(g, med).histogram()[97:])
        self.black = sum(ImageChops.subtract(med, g).histogram()[65:])
        h, s, v = self.rgb.convert("HSV").split()
        odd = h.point(lambda x: 255 if 60 <= x <= 140 or 205 <= x <= 235 else 0)
        strong = ImageChops.darker(s.point(lambda x: 255 if x > 150 else 0), v.point(lambda x: 255 if x > 90 else 0))
        self.colour = share(ImageChops.darker(odd, strong), 0)
        self.blocks = self.rgb.resize((SIZE[0] // BLOCK, SIZE[1] // BLOCK), Image.BOX)


def diff(a, b):
    return biggest(*ImageChops.difference(a, b).split())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--names", default="")
    a = ap.parse_args()
    run = Path(a.run) if Path(a.run).is_dir() else RUNS / a.run
    names = [""] + a.names.split(",") if a.names else []
    title = lambda f: names[f] if f < len(names) else f"form {f}"
    # view -> turn -> (form, {picture: Pic})
    views = defaultdict(dict)
    files = [(m, p) for p in sorted(run.glob("ab_*.png")) if (m := NAME.match(p.stem))]
    with ProcessPoolExecutor(8) as pool:
        for (m, _), pic in zip(files, pool.map(Pic, [p for _, p in files], chunksize=4)):
            views[m[1]].setdefault(int(m[2]), (int(m[3]), {}))[1][m[4]] = pic
    if not views:
        sys.exit(f"{run}: no ab_*.png")
    alarms, worst = [], {}
    changed = defaultdict(list)
    for view, turns in sorted(views.items()):
        ctl = [t for t in sorted(turns) if turns[t][0] == 0]
        if len(ctl) < 2:
            print(f"{view}: one control's pictures only, left out")
            continue
        ctls = [turns[t][1] for t in ctl]
        keys = sorted(set.intersection(*(set(c) for c in ctls)))
        pairs = [(a, b) for i, a in enumerate(ctls) for b in ctls[i + 1:]]
        flick = lambda d: max([share(diff(d[x].rgb, d[y].rgb), 24) for x, y in zip(st, st[1:])], default=0)
        st = [k for k in keys if k[0] == "s"]
        cf = max(flick(c) for c in ctls)
        # (The scene's own changes of light and place, over the whole view: one pair of pictures
        # may fall on the same moment of a fire and the next pair not.)
        ce = max(abs(a[k].mean - b[k].mean) for a, b in pairs for k in keys)
        cb = max(max(diff(a[k].blocks, b[k].blocks).getextrema()) for a, b in pairs for k in keys)
        for t in sorted(turns):
            f, pics = turns[t]
            if f == 0:
                continue
            c0 = turns[max((c for c in ctl if c < t), default=ctl[0])][1]
            c1 = turns[min((c for c in ctl if c > t), default=ctl[-1])][1]
            said = []
            for k in keys:
                if k not in pics:
                    said.append(f"{k} missing")
                    continue
                p, x, y = pics[k], c0[k], c1[k]
                own = share(diff(x.rgb, y.rgb), 8)
                # (Away from both controls: what one of them shows too is the scene's.)
                d = min((diff(p.rgb, x.rgb), diff(p.rgb, y.rgb)), key=lambda i: share(i, 8))
                changed[f].append((share(d, 8) - own, share(d, 8), own, view, k))
                if p.bright > 3 * max(x.bright, y.bright) + 200:
                    said.append(f"{k} bright dots {p.bright} (controls {x.bright}, {y.bright})")
                if p.black > 3 * max(x.black, y.black) + 200:
                    said.append(f"{k} black dots {p.black} (controls {x.black}, {y.black})")
                if p.colour > 2 * max(x.colour, y.colour) + 0.002:
                    said.append(f"{k} odd colour {100 * p.colour:.2f} % (controls {100 * x.colour:.2f}, {100 * y.colour:.2f})")
                pb = max(ImageChops.darker(diff(p.blocks, x.blocks), diff(p.blocks, y.blocks)).getextrema())
                if pb > 1.5 * cb + 12:
                    said.append(f"{k} blotch {pb} (controls {cb})")
                pe = min(abs(p.mean - x.mean), abs(p.mean - y.mean))
                if pe > 1.25 * ce + 1.5:
                    said.append(f"{k} exposure {pe:.1f} of 255 (controls {ce:.1f})")
                score = (pb - cb, share(d, 8) - own)
                if f not in worst or score > worst[f][0]:
                    worst[f] = (score, view, k, min((x, y), key=lambda c: share(diff(p.rgb, c.rgb), 8)), p)
            pf = flick(pics)
            if pf > 2 * cf + 0.01:
                said.append(f"flicker {100 * pf:.1f} % of the pixels (controls {100 * cf:.1f})")
            if said:
                alarms.append((f, view, said))
    for f in sorted(changed):
        v = changed[f]
        top = max(v)
        print(f"{title(f)}: {len(v)} pictures; pixels changed {100 * statistics.fmean(x[1] for x in v):.1f} % (the controls between them {100 * statistics.fmean(x[2] for x in v):.1f} %); most over the controls {100 * top[0]:+.1f} points ({top[3]} {top[4]}); alarms in {sum(1 for x in alarms if x[0] == f)} of {len(views)} views")
        for ff, view, said in alarms:
            if ff == f:
                print(f"   {view}: " + "; ".join(said))
        _, view, k, c, p = worst[f]
        out = Image.new("RGB", (SIZE[0], 3 * SIZE[1]))
        out.paste(c.rgb, (0, 0))
        out.paste(p.rgb, (0, SIZE[1]))
        out.paste(ImageChops.difference(c.rgb, p.rgb).point(lambda x: min(255, 8 * x)), (0, 2 * SIZE[1]))
        name = run / f"glitch-{f}-{view}-{k}.png"
        out.save(name)
        print(f"   worst picture: {name}")
    sys.exit(1 if alarms else 0)


if __name__ == "__main__":
    main()
