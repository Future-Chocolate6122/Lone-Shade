#!/usr/bin/env python3
"""A program's machine code on this NVIDIA card, without the game or Nsight: its pipeline made by
`native-gpu pipe-stats --code`, the code found in the driver's cache data and read by the CUDA
Toolkit's nvdisasm (docs/perf/plan-shaders.md, phase 3). Writes the listing to
local-data/native/<hash>-<form>.sass and prints the instructions by kind.

    python scripts/sass.py <hash> [<form> ...]
    (a form: the changes of pipe-stats' --forms after the runtime's own, `nolock,fma,ubo`; `base`)
"""
import collections
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "local-data" / "native"
BASE = "wavesg,nest,depth,lean,groups,nolod"
ARCH = "SM120"
KINDS = [
    ("memory", r"LDG|LD|LDC|LDCU|STG|ST|LDS|STS|LDL|STL|REDG|ATOMG?|ATOMS"),
    ("texture", r"TEX|TLD4?|TXQ|TXD|TMML|SULD|SUST|SUQ"),
    ("float", r"F(ADD|MUL|FMA|SEL|MNMX|SETP|RND|CMP|SWZADD)|MUFU|UF\w+|HADD2|HFMA2|HMUL2"),
    ("conversion", r"I2F\w*|F2I\w*|F2F|I2I|SGXT|USGXT|FRND"),
    ("branch", r"BRA|BRX|BSSY|BSYNC|BREAK|EXIT|WARPSYNC|BMOV|CALL|RET|KILL|NOP|DEPBAR"),
    ("lanes", r"VOTE|SHFL|REDUX|R2UR|UREDGR|ELECT|VOTEU|S2U?R|CS2R"),
    ("integer", r".*"),
]


def program(h, form):
    forms = BASE if form == "base" else f"{BASE},{form}"
    r = subprocess.run([str(ROOT / "target" / "release" / "native-gpu.exe"), "pipe-stats", "--hash", h, "--forms", forms, "--code"], capture_output=True, text=True, cwd=ROOT)
    size = re.search(r"Binary Size (\d+)", r.stdout)
    f = OUT / f"{h}-{forms.replace(',', '_')}-0.bin"
    if not size or not f.is_file():
        sys.exit(f"{h} [{form}]: no code ({r.stdout[-400:]}{r.stderr[-400:]})")
    data, n = f.read_bytes(), int(size[1])
    # (The code ends in its padding of NOPs, 16 bytes each: the last one's end.)
    ends = [i + 16 for i in range(len(data) - 16, -1, -4) if data[i:i + 2] == b"\x18\x79" and data[i + 2:i + 8] == bytes(6)]
    for end in ends:
        if end >= n and data[end - n:end - n + 2] != b"\0\0":
            raw = OUT / "sass.raw"
            raw.write_bytes(data[end - n:end])
            nv = Path(os.environ["CUDA_PATH"]) / "bin" / "nvdisasm.exe"
            d = subprocess.run([str(nv), "-b", ARCH, "-ndf", str(raw)], capture_output=True, text=True)
            raw.unlink()
            if d.returncode == 0 and d.stdout.count(";") > n // 20:
                p = OUT / f"{h}-{form.replace(',', '_')}.sass"
                p.write_text(d.stdout)
                return p, d.stdout
    sys.exit(f"{h} [{form}]: the code not found in {f}")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    h = sys.argv[1]
    for form in sys.argv[2:] or ["base"]:
        p, text = program(h, form)
        ops = collections.Counter(m[1] for m in re.finditer(r"/\*[0-9a-f]+\*/\s+(?:\{\s*)?(?:@!?U?P\w+\s+)?([A-Z][A-Z0-9_]*)", text))
        ops.pop("NOP", None)
        n = sum(ops.values())
        kinds = collections.Counter()
        for o, c in ops.items():
            kinds[next(k for k, r in KINDS if re.fullmatch(r, o))] += c
        print(f"{h} [{form}]: {n} instructions -> {p}")
        print("   " + ", ".join(f"{k} {c} ({100 * c // n} %)" for k, c in kinds.most_common()))
        print("   " + ", ".join(f"{o} {c}" for o, c in ops.most_common(24)))


if __name__ == "__main__":
    main()
