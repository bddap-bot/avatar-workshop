#!/usr/bin/env bash
set -euo pipefail
regions=$(cd "$(dirname "$0")/../reference" && pwd)/regions.py
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
python3 - "$work" <<'PY'
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image
w = Path(sys.argv[1])
def figure(extra=None):
    a = np.zeros((60, 80, 3), np.uint8)
    a[10:50, 20:40] = 200
    if extra is not None:
        a[extra] = 200
    return a
def save(d, img, ids=None):
    d.mkdir(parents=True)
    (d / "steps.tsv").write_text("0\t0\t10\t-\tsettle\n")
    (d / "renders.tsv").write_text("0000.png\t0\t0\n")
    (d / "camera.json").write_text(json.dumps({"background": [0, 0, 0]}))
    Image.fromarray(img).save(d / "0000.png")
    if ids is not None:
        (d / "id").mkdir()
        (d / "id" / "materials.json").write_text("[{}, {}]")
        Image.fromarray(ids).save(d / "id" / "0000.png")
save(w / "ref", figure())
save(w / "same", figure())
tail = (slice(30, 45), slice(40, 60))
id_ = np.zeros((60, 80, 3), np.uint8)
id_[..., 2] = 200
id_[..., 0] = 8
id_[30:40, 40:60] = (24, 8, 200)
id_[40:45, 40:60] = 0
id_[40, 40:60] = (88, 8, 200)
save(w / "tail", figure(tail), id_)
save(w / "at", figure((slice(2, 12), slice(50, 70))))
under = figure((slice(2, 12), slice(50, 70)))
under[2, 50] = 0
save(w / "under", under)
outline = figure()
outline[57, 2:78] = outline[2:58, 2] = outline[2:58, 10] = outline[2:58, 77] = 200
save(w / "line", outline)
PY
st() { "$@" > "$work/out" 2>&1 && echo 0 || echo $?; }
[ "$(st python3 "$regions" "$work/ref" "$work/same")" = 0 ] || { echo "identical renders listed a region"; exit 1; }
[ "$(st python3 "$regions" "$work/ref" "$work/under")" = 0 ] || { echo "a 199-pixel region was listed"; exit 1; }
[ "$(st python3 "$regions" "$work/ref" "$work/at")" = 1 ] || { echo "a 200-pixel region was not listed"; exit 1; }
grep -qP '^runtime\t200\t50,2-69,11\t-$' "$work/out" || { echo "the 200-pixel region's row is wrong:"; cat "$work/out"; exit 1; }
[ "$(st python3 "$regions" "$work/ref" "$work/line")" = 0 ] || { echo "a one-pixel line survived the opening"; exit 1; }
[ "$(st python3 "$regions" "$work/ref" "$work/tail")" = 1 ] || { echo "a 300-pixel region was not listed"; cat "$work/out"; exit 1; }
grep -qP '^runtime\t300\t40,30-59,44\t1:200$' "$work/out" || { echo "the region's row is wrong:"; cat "$work/out"; exit 1; }
[ "$(st python3 "$regions" "$work/tail" "$work/ref")" = 1 ] || { echo "a region only the reference covers was not listed"; exit 1; }
grep -qP '^reference\t300\t' "$work/out" || { echo "the reference's region is misattributed:"; cat "$work/out"; exit 1; }
mkdir "$work/broken" && cp -r "$work/tail/." "$work/broken" && echo '{bad' > "$work/broken/id/materials.json"
[ "$(st python3 "$regions" "$work/ref" "$work/broken")" = 3 ] || { echo "a malformed record list did not exit 3"; exit 1; }
[ "$(st python3 "$regions" "$work/ref" "$work/absent")" = 2 ] || { echo "a missing runtime did not exit 2"; exit 1; }
echo ok
