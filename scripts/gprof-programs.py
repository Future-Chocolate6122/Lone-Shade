#!/usr/bin/env python3
"""The programs a session's GPU profiles timed (`native gpuprofile`, gpu-profile-<flip>.tsv in the
run folder), ms of GPU per flip: each program's dispatches or draws summed over each profile and
divided by its flips (`DS_NATIVE_GPROF_FLIPS`, from perf-run.json), one column a profile (in the
views route, one a view) and their mean; with a second run, its profiles and means beside them (a
profile of B against the same column of A: the same view in the views route) and the change of
the means. The costliest programs' catalogue of the action plan's step 3 (docs/perf/resultados.md).

    python scripts/gprof-programs.py <run> [<run B>] [--top N] [--kind dispatches|draws|all]
"""
import argparse, collections, glob, json, os, sys


def flips_of(run):
    try:
        env = json.load(open(os.path.join(run, "perf-run.json"), encoding="utf-8-sig")).get("env", {})
        return int(env.get("DS_NATIVE_GPROF_FLIPS", "1"))
    except (OSError, ValueError):
        return 1


def profiles(run, kind):
    """{program: [ms a flip in each profile]}, the profiles' flips, and each part's ms a flip."""
    files = sorted(glob.glob(os.path.join(run, "gpu-profile-*.tsv")), key=lambda f: int(f.rsplit("-", 1)[1].split(".")[0]))
    n = flips_of(run)
    progs = collections.defaultdict(lambda: [0.0] * len(files))
    parts = collections.defaultdict(float)
    for i, f in enumerate(files):
        for line in open(f):
            p = line.rstrip("\n").split("\t")
            if p[0] == "kind" or len(p) < 4:
                continue
            ms = int(p[3]) / 1e6 / n
            parts[p[0]] += ms / len(files)
            if p[0] in (("dispatches", "draws") if kind == "all" else (kind,)):
                progs[({"dispatches": "dispatch", "draws": "draw"}[p[0]], p[1])][i] += ms
    return progs, [os.path.basename(f) for f in files], parts


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--top", type=int, default=20)
    ap.add_argument("--kind", default="all", choices=["dispatches", "draws", "all"])
    a = ap.parse_args()
    a_progs, a_files, a_parts = profiles(a.runs[0], a.kind)
    if not a_files:
        sys.exit(f"no gpu-profile-*.tsv in {a.runs[0]}")
    b = profiles(a.runs[1], a.kind) if len(a.runs) > 1 else None
    mean = lambda v: sum(v) / len(v) if v else 0.0
    print(f"{a.runs[0]}: {len(a_files)} profiles of {flips_of(a.runs[0])} flips; ms of GPU a flip by part: " + ", ".join(f"{k} {v:.2f}" for k, v in sorted(a_parts.items(), key=lambda kv: -kv[1])))
    if b:
        print(f"{a.runs[1]}: {len(b[1])} profiles; by part: " + ", ".join(f"{k} {v:.2f}" for k, v in sorted(b[2].items(), key=lambda kv: -kv[1])))
    rows = sorted(a_progs.items(), key=lambda kv: -mean(kv[1]))[: a.top]
    head = "kind      program           " + " ".join(f"{'p' + str(i + 1):>6}" for i in range(len(a_files))) + "   mean"
    print(head + ("  " + " ".join(f"{'B' + str(i + 1):>6}" for i in range(len(b[1]))) + "  B mean  change" if b else ""))
    for (k, prog), v in rows:
        line = f"{k:9} {prog} " + " ".join(f"{x:6.3f}" for x in v) + f" {mean(v):6.3f}"
        if b:
            bp = b[0].get((k, prog), [0.0] * len(b[1]))
            line += "  " + " ".join(f"{x:6.3f}" for x in bp) + f"  {mean(bp):6.3f} {mean(bp) - mean(v):+7.3f}"
        print(line)
    tot = sum(mean(v) for _, v in rows)
    print(f"the {len(rows)} above: {tot:.3f} ms a flip" + (f", B {sum(mean(b[0].get(key, [])) for key, _ in rows):.3f}" if b else ""))


if __name__ == "__main__":
    main()
