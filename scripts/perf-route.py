#!/usr/bin/env python3
"""A measured route the game plays by itself (scripts/perf-run.ps1 -Route).

    perf-route.py prepare --root <checkout> --levels 1-1 --minutes 8 [--shots]
    perf-route.py drive   --root <checkout> --log <run>/dsport.log --control <file> --timeout <s>
    perf-route.py restore --root <checkout>

prepare writes the title's developer command line (local-data/runtime/devlog/commandlineargs.txt:
the logos skipped, the automation file perfroute.txt run) and the route's automation script,
keeping any command line there before as commandlineargs.txt.perf-keep. restore puts it back.

drive plays the way in, as the shader preparation's self-play does (prepplay.rs): Cross through
the title screens and the main menu (the game's texts come into the log with DS_TEXT_HOOK, which
perf-run.ps1 sets), the save continued offline, then the control command `automation inplay`,
which ends the script's opening wait once the HUD is up. The script then loads each level, the
player made unkillable, walks and turns the camera in a fixed pattern, and marks a frame window
(`dsport-frames: <level> <n>`) every segment; perf-report.py reads them. At `dsport-route: done`
drive asks the game to quit. Its steps go to <run>/perf-route.txt.
"""

import argparse
import shutil
import sys
import time
from pathlib import Path

ARGS_NAME = "commandlineargs.txt"
SCRIPT_NAME = "perfroute.txt"
KEEP_SUFFIX = ".perf-keep"
# The text-database lookup of PPSA01341 01.007.000 (prepplay.rs TEXT_HOOK).
TEXT_HOOK = "86d2ee:r13+8*:r13+10*"
# The screens' texts the way in waits for, in the game's languages seen so far (the log has
# them in the language the game runs in), matched without case.
PRESS_ANY = ["PRESS ANY BUTTON", "PULSA CUALQUIER BOTÓN"]
OFFLINE = ["Continue Offline", "Continuar offline"]
# One segment: (seconds, control line or None) pairs, 10 s in all, then the window's mark.
SEGMENT = [
    (4.0, "stick l 0 -127 4000"),
    (1.5, "stick r 127 0 1500"),
    (3.0, "stick l 0 -127 3000"),
    (1.5, "stick r -127 0 1500"),
]


# A view's frame window: its seconds after the camera settles (`--views`).
VIEW_DWELL_S = 10.0
# The views `--views` takes by default, by their number in the game's list for the level (all when
# a level has none here): 1-1's heaviest (01, 06), middling (02, 10), light (08) and those the fog
# fault was seen in (06, 13, 15); a session of ~6 minutes. Sessions of all 18 views apart differed
# by 0.4 fps (runs 20261216-163201 and -164111).
VIEWS_PICK = {(1, 1): [1, 2, 6, 8, 10, 13, 15]}


def game_views(root, level):
    """The game's own screenshot positions for `level` (misc/automation/demonssoulsscreenshots.txt
    in the game folder that local-data/game.txt names): the six camera words of each, in order."""
    game = Path((Path(root) / "local-data" / "game.txt").read_text(encoding="utf-8").strip())
    text = (game / "misc" / "automation" / "demonssoulsscreenshots.txt").read_text(encoding="utf-8", errors="replace")
    views = []
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("*callmacro doArea"):
            continue
        tail = line.split('"')[-1].split()
        if len(tail) >= 8 and (tail[0], tail[1]) == tuple(str(x) for x in level):
            words = [w for w in tail[2:] if "=" in w]
            if len(words) == 6:
                views.append(" ".join(words))
    return views


def devlog(root):
    return Path(root) / "local-data" / "runtime" / "devlog"


# The glitch check's shots of a view (`--ab-shots`, scripts/glitch-check.py): for each form its
# still pictures, these seconds apart, after the seconds the picture takes to settle in it (the
# exposure and the temporal histories adapt), and a camera turn of so many steps of degrees, a
# picture every few steps (the same steps in every form).
AB_SETTLE_S, AB_STILLS, AB_STILL_S = 4.0, 3, 0.4
AB_TURN_STEPS, AB_TURN_DEG, AB_TURN_STEP_S, AB_TURN_SHOT = 24, 1.0, 0.05, 8


def ab_shots_script(cam, tag, forms, ctl):
    """The glitch check at view `cam`: form 0's shots first, last and between each two of `forms`
    (controls: what differs between them is the scene's own, clouds before the sun among it).
    A form is a number, or `<switch>=<value>/<control's value>`, a switch of `native set`."""
    words = dict(w.split("=") for w in cam.split())
    # (A session may time the forms in turns besides, `DS_NATIVE_FORM_ALT`: held here.)
    out = [ctl("native set formalt 0")]
    def to(f, back):
        if "=" in f:
            n, v = f.split("=", 1)
            return ctl(f"native set {n} {v.split('/')[1 if back else 0]}")
        return ctl(f"native set form {0 if back else f}")
    for i, (f, w) in enumerate([(0, forms[0]), *(x for k, f in enumerate(forms, 1) for x in ((k, f), (0, f)))]):
        out += [to(w, f == 0), f"+SetCameraPos {cam}", f"wait {AB_SETTLE_S:.1f}"]
        name = f"ab_{tag}_i{i}f{f}"
        for k in range(AB_STILLS):
            out += [f'print "dsport-shot: {name}_s{k}"', f"wait {AB_STILL_S:.1f}"]
        for k in range(1, AB_TURN_STEPS + 1):
            w = dict(words, eulerY=f"{float(words['eulerY']) + k * AB_TURN_DEG:.4f}")
            out.append("+SetCameraPos " + " ".join(f"{a}={b}" for a, b in w.items()))
            if k % AB_TURN_SHOT == 0:
                out.append(f'print "dsport-shot: {name}_m{k:02d}"')
            out.append(f"wait {AB_TURN_STEP_S}")
    out += [ctl("native set form 0"), ctl("native set formalt 1"), f"+SetCameraPos {cam}"]
    return out


# The game's own options compared at a view (`--options`, scripts/options-ab.py): for each, windows
# of these seconds with it and, before, between and after, with the game's value, each after the
# seconds the frame takes to settle in it.
OPT_ROUNDS, OPT_SETTLE_S, OPT_WINDOW_S = 2, 1.5, 3.0


def options_script(tag, options, shots, ctl):
    """The options' comparison at a view: `options` a list of `name=value[+name=value]`. The
    windows are named `opt <view> <option's number> <round>`, the game's own values number 0.
    (`tune:<switch>=<value>/<default>` and `native:<switch>=<value>/<default>`: a switch of the
    port's, `tune` or `native set`, in the same way.)"""
    def line(n, v, back):
        for kind, command in (("tune:", "tune"), ("native:", "native set")):
            if n.startswith(kind):
                return ctl(f"{command} {n[len(kind):]} {v.split('/')[1 if back else 0]}")
        return ctl(f"convar {n} {'title' if back else v}")
    def window(k, r):
        return [f"wait {OPT_SETTLE_S:.1f}", 'print "dsport-frames: reset"', f"wait {OPT_WINDOW_S:.1f}", f'print "dsport-frames: opt {tag} {k} {r}"']
    out = window(0, 0)
    if shots:
        out += [f'print "dsport-shot: opt_{tag}_0"', "wait 0.5"]
    r0 = 0
    for k, o in enumerate(options, 1):
        sets = [x.split("=", 1) for x in o.split("+")]
        for r in range(OPT_ROUNDS):
            out += [line(n, v, False) for n, v in sets] + window(k, r)
            if shots and r == OPT_ROUNDS - 1:
                out += [f'print "dsport-shot: opt_{tag}_{k}"', "wait 0.5"]
            r0 += 1
            out += [line(n, v, True) for n, v in sets] + window(0, r0)
    return out


def views_script(root, levels, shots, gpuprofile=False, every=False, controls=(), only=(), dwell=VIEW_DWELL_S, ab_shots=(), options=()):
    """The deterministic route: each level loaded, the free camera put at each of the game's own
    screenshot positions in turn (`SetCameraPos`), a window of VIEW_DWELL_S seconds there once the
    area has streamed in, and a screenshot of each view: the same pictures every session, no
    walking into enemies."""
    ctl = lambda c: f'print "dsport-control: {c}"'
    out = [
        "// A measured route of fixed views (written by scripts/perf-route.py for this session only)",
        "wait 1800.0",
        "waitForLevelLoading",
        "waitForResourceLoading",
        'print "dsport-route: start"',
        "+cp11_characters_playerNoDead 1",
        "+cp11_characters_playerNoDamage 1",
        "+cp11_characters_playerNoHit 1",
    ]
    total = 0
    for w, l in levels:
        tag = f"{w}-{l}"
        views = list(enumerate(game_views(root, (w, l)), 1))
        if only:
            n_all = len(views)
            views = [v for v in views if v[0] in only]
            if len(views) != len(set(only)):
                raise SystemExit(f"perf-route: --view {','.join(map(str, only))}: level {tag} has views 1-{n_all}")
        elif not every and (w, l) in VIEWS_PICK:
            views = [v for v in views if v[0] in VIEWS_PICK[(w, l)]]
        out += [
            f'print "dsport-route: level {tag}"',
            'print "dsport-frames: reset"',
            f"+cp11_loadLevel {w} {l}",
            "wait 5.0",
            "waitForLevelLoading",
            "waitForResourceLoading",
            "wait 2.0",
            # (The title's console variables in the log: their values in this session.)
            ctl("convars"),
        ]
        for k, (n, cam) in enumerate(views, 1):
            out += [
                f"+SetCameraPos {cam}",
                "wait 1.0",
                "waitForResourceLoading",
                "wait 3.0",
                'print "dsport-frames: reset"',
                # (`--ctl <view>:<command>`: a control command as the view's window begins.)
                *[ctl(c) for v, c in controls if v == n],
                f"wait {dwell:.1f}",
                f'print "dsport-frames: {tag} v{n:02d}"',
                # (`--ctl <view>e:<command>`: as it ends.)
                *[ctl(c) for v, c in controls if v == f"{n}e"],
            ]
            if gpuprofile and k == (len(views) + 1) // 2:
                out.append(ctl("native gpuprofile"))
            if shots:
                out += [f'print "dsport-shot: view_{w}_{l}_{n:02d}"', "wait 0.5"]
            if ab_shots:
                out += ab_shots_script(cam, f"{w}_{l}_{n:02d}", ab_shots, ctl)
            if options:
                out += options_script(f"v{n:02d}", options, shots, ctl)
        # (The gameplay camera back: the debug camera stays on through level loads.)
        out += ["+ToggleDebugCamera", "wait 0.5"]
        total += len(views)
    out.append('print "dsport-route: done"')
    return "\n".join(out) + "\n", total


def route_script(levels, minutes, shots, gpuprofile=False, controls=()):
    ctl = lambda c: f'print "dsport-control: {c}"'
    out = [
        "// A measured route (written by scripts/perf-route.py for this session only)",
        # Ended by `automation inplay` once the game is in play (the title ignores level loads
        # before that).
        "wait 1800.0",
        "waitForLevelLoading",
        "waitForResourceLoading",
        'print "dsport-route: start"',
        "+cp11_characters_playerNoDead 1",
        "+cp11_characters_playerNoDamage 1",
        "+cp11_characters_playerNoHit 1",
    ]
    seg_s = sum(s for s, _ in SEGMENT)
    per_level = max(1, round(minutes * 60 / seg_s / len(levels)))
    for n_visit, (w, l) in enumerate(levels, 1):
        tag = f"{w}-{l}"
        out += [
            f'print "dsport-route: level {tag}"',
            'print "dsport-frames: reset"',
            f"+cp11_loadLevel {w} {l}",
            # (`--ctl 0:<command>`: as each level's load begins, e.g. `burst load{n} 3600 320` for its
            # loading screen; {n}: the visit and level, 2_3_1.)
            *[ctl(c.replace("{n}", f"{n_visit}_{w}_{l}")) for k, c in controls if k == 0],
            "wait 5.0",
            "waitForLevelLoading",
            "waitForResourceLoading",
            "wait 2.0",
            f'print "dsport-frames: {tag} load"',
        ]
        for n in range(1, per_level + 1):
            for secs, line in SEGMENT:
                out += [ctl(line), f"wait {secs:.1f}"]
            out.append(f'print "dsport-frames: {tag} {n:02d}"')
            # (A GPU profile of a flip at each level's middle: `native gpuprofile`, every command
            # timed on the GPU, logged by kind and program.)
            if gpuprofile and n == per_level // 2:
                out.append(ctl("native gpuprofile"))
            # (`--ctl <segment>:<command>`: a control command after that segment of each level.)
            out += [ctl(c) for k, c in controls if k == n]
            if shots and n % 6 == 1:
                out += [f'print "dsport-shot: route_{w}_{l}_{n:02d}"', "wait 0.5", 'print "dsport-frames: reset"']
    out.append('print "dsport-route: done"')
    return "\n".join(out) + "\n", per_level * len(levels)


def prepare(a):
    d = devlog(a.root)
    d.mkdir(parents=True, exist_ok=True)
    args = d / ARGS_NAME
    keep = d / (ARGS_NAME + KEEP_SUFFIX)
    if args.exists() and not keep.exists():
        shutil.copy2(args, keep)
    levels = [tuple(int(x) for x in lv.split("-")) for lv in a.levels.split(",") if lv.strip()]
    controls = [(int(k) if k.isdigit() else k, c) for k, c in (c.split(":", 1) for c in a.ctl)]
    if a.views:
        text, segments = views_script(a.root, levels, a.shots, a.gpuprofile, a.all_views, controls, [int(v) for v in a.view.split(",") if int(v)], a.dwell, [f.strip() for f in a.ab_shots.split(",") if f.strip()], [o.strip() for o in a.options.split(",") if o.strip()])
    else:
        text, segments = route_script(levels, a.minutes, a.shots, a.gpuprofile, controls)
    (d / SCRIPT_NAME).write_text(text, encoding="ascii")
    args.write_text(f"+cp11_debug_skipSplashScreens=1 +automate_loadfile=#/{SCRIPT_NAME} +automate_go\n", encoding="ascii")
    print(f"perf-route: {segments} {'views' if a.views else 'segments of 10 s'} over {a.levels}; script {d / SCRIPT_NAME}")
    print(f"DS_TEXT_HOOK={TEXT_HOOK}")


def restore(a):
    d = devlog(a.root)
    args, keep = d / ARGS_NAME, d / (ARGS_NAME + KEEP_SUFFIX)
    if keep.exists():
        shutil.move(keep, args)
    elif args.exists():
        args.unlink()
    (d / SCRIPT_NAME).unlink(missing_ok=True)


class Log:
    """The run's log, read as it grows."""

    def __init__(self, path):
        self.path, self.pos, self.lines = Path(path), 0, []

    def poll(self):
        try:
            with open(self.path, "rb") as f:
                f.seek(self.pos)
                data = f.read()
        except OSError:
            return
        cut = data.rfind(b"\n")
        if cut >= 0:
            self.pos += cut + 1
            self.lines += data[: cut + 1].decode("utf-8", "replace").splitlines()

    def mark(self):
        self.poll()
        return len(self.lines)

    def found(self, pat, at):
        self.poll()
        pat = pat.casefold()
        return any(pat in line.casefold() for line in self.lines[at:])


class Driver:
    def __init__(self, a):
        self.log = Log(a.log)
        self.control = Path(a.control)
        self.t0 = time.monotonic()
        self.deadline = self.t0 + a.timeout
        self.notes = Path(a.log).parent / "perf-route.txt"
        # The route's own time in real time at most (its waits count the game's frames: at a few
        # frames a second a 10 s segment takes minutes): cut there, and the report says how far
        # it got.
        self.route_limit = a.minutes * 60 * 1.5 + 120

    def note(self, text):
        line = f"{time.monotonic() - self.t0:7.1f} s  {text}"
        print(f"perf-route: {line}", flush=True)
        with open(self.notes, "a", encoding="utf-8") as f:
            f.write(line + "\n")

    def send(self, line):
        with open(self.control, "a", encoding="ascii") as f:
            f.write(line + "\n")

    def press(self, button, ms):
        self.send(f"press {button} {ms}ms")

    def wait_any(self, pats, at, secs):
        end = min(time.monotonic() + secs, self.deadline)
        while time.monotonic() < end:
            if any(self.log.found(p, at) for p in pats):
                return True
            if self.log.found("time limit of", at) or self.log.found("window closed by user", 0):
                return False
            time.sleep(0.25)
        return False

    def cross_until(self, pats, at, tries):
        for _ in range(tries):
            if any(self.log.found(p, at) for p in pats):
                return True
            self.press("cross", 300)
            if self.wait_any(pats, at, 6.0):
                return True
        return False

    def run(self):
        # The way in, as prepplay's `title` and `tour`.
        if not self.wait_any(["attract_movie.bk2", "text: ", "main_menu.bk2"] + PRESS_ANY, 0, 600):
            return self.fail("the title did not start")
        time.sleep(2)
        m = self.log.mark()
        title = lambda: any(self.log.found(p, m) for p in PRESS_ANY) or self.log.found("main_menu.bk2", 0)
        for _ in range(10):
            if title():
                break
            self.press("cross", 4000)
            self.wait_any(["main_menu.bk2"] + PRESS_ANY, m, 8.0)
        if not title():
            return self.fail("no title screen")
        self.note("title screen")
        time.sleep(2)
        if not self.cross_until(["main_menu.bk2"], 0, 6):
            return self.fail("no main menu")
        self.note("main menu")
        time.sleep(2)
        m = self.log.mark()
        if not self.cross_until(OFFLINE, m, 6):
            return self.fail("no offline notice after Continue")
        time.sleep(2)
        self.press("cross", 300)
        self.send("automation inplay")
        self.note("save continued offline; waiting to be in play")
        m = self.log.mark()
        if not self.wait_any(["dsport-route: start"], m, 600):
            return self.fail("the route did not start (not in play?)")
        self.note("route started")
        cut = time.monotonic() + self.route_limit
        levels = 0
        while time.monotonic() < self.deadline:
            if time.monotonic() > cut:
                done = sum(1 for line in self.log.lines[m:] if "frames at " in line)
                self.note(f"CUT: the route's {self.route_limit:.0f} s ran out after {done} frame windows (the game too slow for its waits); quitting")
                self.send("note perf-route cut by time")
                self.send("quit")
                return 2
            if self.log.found("dsport-route: done", m):
                self.note("route done: quitting")
                self.send("quit")
                return 0
            n = sum(1 for line in self.log.lines[m:] if "dsport-route: level" in line)
            if n > levels:
                levels = n
                self.note(f"level {levels} begun")
            if self.log.found("window closed by user", 0):
                return self.fail("the window was closed")
            time.sleep(1)
        return self.fail("time out")

    def fail(self, why):
        self.note(f"FAILED: {why}; quitting")
        self.send("note perf-route failed: " + why)
        self.send("quit")
        return 1


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    pp = sub.add_parser("prepare")
    pp.add_argument("--root", required=True)
    pp.add_argument("--levels", default="1-1")
    pp.add_argument("--minutes", type=float, default=8.0)
    pp.add_argument("--shots", action="store_true")
    pp.add_argument("--gpuprofile", action="store_true")
    pp.add_argument("--views", action="store_true", help="the game's own screenshot positions, a fixed camera each, instead of walking")
    pp.add_argument("--all-views", action="store_true", help="with --views: every position, not VIEWS_PICK's")
    # (One view held for a long window: a GPU Trace's fixed start time then falls inside it
    # whatever the boot and the level load took, 2026-12-17.)
    pp.add_argument("--view", default="0", help="with --views: only this view, or these (<n>,<n>: their numbers in the game's list)")
    pp.add_argument("--options", default="", help="<name>=<value>[+<name>=<value>],...: with --views, each of the game's options compared with the game's own value at each view (scripts/options-ab.py)")
    pp.add_argument("--dwell", type=float, default=VIEW_DWELL_S, help="with --views: each view's window in seconds")
    pp.add_argument("--ab-shots", default="", help="<form>,<form>,...: with --views, the glitch check's shots of each view in those forms and the control's (scripts/glitch-check.py)")
    pp.add_argument("--ctl", action="append", default=[], help="<segment>:<control command>, after that segment of each level (0: as its load begins; with --views: <view number>:<command>, as that view's window begins, <view number>e:<command> as it ends)")
    pd = sub.add_parser("drive")
    pd.add_argument("--root", required=True)
    pd.add_argument("--log", required=True)
    pd.add_argument("--control", required=True)
    pd.add_argument("--timeout", type=float, default=3600)
    pd.add_argument("--minutes", type=float, default=8.0)
    pr = sub.add_parser("restore")
    pr.add_argument("--root", required=True)
    a = p.parse_args()
    if a.cmd == "prepare":
        prepare(a)
    elif a.cmd == "restore":
        restore(a)
    else:
        sys.exit(Driver(a).run())


if __name__ == "__main__":
    main()
