#!/usr/bin/env bash
# usage: mobile_render.sh   (README.md, "Tests")
# Replays one frame of the Unity fixture's recording at its rest pose (avatar-core/fixtures/reference/mobile, the frames
# up to it kept) and requires a record of each VRChat mobile shader the fixture draws to cover 1,000 pixels or more of
# it, and each to differ from Unity's render over its pixels by a mean CIELAB distance of 2 or less.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
recording=$here/../avatar-core/fixtures/reference/mobile
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
"$here/../replay/render.sh" "$recording" "$out"
python3 - "$here/../reference" "$recording" "$out" <<'PY'
import json
import sys
from pathlib import Path

sys.path.insert(0, sys.argv[1])
import compare

recording, out = Path(sys.argv[2]), Path(sys.argv[3])
SHADERS = {"VRChat/Mobile/Toon Standard", "VRChat/Mobile/Particles/Multiply"}
name = compare.rows(recording / "renders.tsv")[0][0]
ref, run = compare.image(recording / name), compare.image(out / name)
names = [m.get("shaderName") for m in json.loads((out / "id" / "materials.json").read_text())]
drawn = [r for r in compare.records(out, name, ref, run, compare.silhouette(ref, compare.background(recording))) if names[r["record"]] in SHADERS]
failed = {s for s in SHADERS if not any(names[r["record"]] == s and r["pixels"] >= 1000 for r in drawn)}
for r in drawn:
    ok = r["pixels"] < 1000 or r["distance"] <= 2
    print(f"{names[r['record']]}\trecord {r['record']}\t{r['pixels']} pixels\tCIELAB distance {r['distance']:.2f}\t{'ok' if ok else 'FAIL'}")
    if not ok:
        failed.add(names[r["record"]])
for s in sorted(failed):
    print(f"FAIL: {s}", file=sys.stderr)
sys.exit(1 if failed else 0)
PY
