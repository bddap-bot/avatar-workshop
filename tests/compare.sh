#!/usr/bin/env bash
# reference/compare.py's menu score on a figure whose hair sways between renders.
set -euo pipefail
compare=$(cd "$(dirname "$0")/../reference" && pwd)/compare.py
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
python3 - "$work" <<'PY'
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image
work = Path(sys.argv[1])
NONE = ()
HAT, BELT, SHOE, BADGE = (slice(2, 8), slice(20, 30)), (slice(30, 33), slice(20, 30)), (slice(50, 54), slice(20, 26)), (slice(20, 23), slice(30, 34))
TURN = (slice(10, 50), slice(54, 59))
STRAP, SPECK = (slice(56, 58), slice(2, 32)), (slice(56, 58), slice(36, 38))
CLIP = (slice(14, 17), slice(45, 49))
ONCE, EARLY, LATE = ((slice(52, 55), slice(x, x + 4)) for x in (40, 46, 52))
SHADE = (slice(52, 55), slice(60, 64))
DIM = (*SHADE, 100)
HOLE = (slice(40, 44), slice(22, 26), 0)
# control, what its swept step paints on the reference and the runtime, what each still wears after the reset, what the
# base wears, whether the control's folder holds a parameter
CONTROLS = [
    ("still 1", NONE, NONE, (ONCE,), False), ("still 2", NONE, NONE, (EARLY,), False), ("still 3", NONE, NONE, NONE, False),
    ("worn once, before", (ONCE,), NONE, NONE, False),
    ("worn much later", (LATE,), NONE, NONE, False),
    ("shade 1", NONE, NONE, (DIM,), False), ("shade 2", NONE, NONE, (SHADE,), False),
    ("in the shade's range", (SHADE,), NONE, NONE, False),
    ("past the sway", NONE, NONE, NONE, False),
    ("speck, sways apart", (SPECK,), NONE, NONE, False),
    ("darkened", (HOLE,), NONE, NONE, False),
    ("thin", (STRAP,), NONE, NONE, False),
    ("on the hair", (CLIP,), NONE, NONE, False),
    ("speck, reference only", (SPECK,), NONE, NONE, False),
    ("speck alone", (SPECK,), (SPECK,), NONE, False),
    ("before one never reset", (BADGE,), NONE, NONE, False),
    ("both", (HAT,), (HAT,), NONE, False),
    ("reference only", (HAT,), NONE, NONE, False),
    ("runtime only", NONE, (HAT,), NONE, False),
    ("elsewhere", (HAT,), (SHOE,), NONE, False),
    ("small, runtime only", NONE, (BADGE,), NONE, False),
    ("in another pose", NONE, NONE, (TURN, BELT), False),
    ("where the other pose differs", (BELT,), NONE, NONE, False),
    ("before other settings", (SHOE,), NONE, NONE, False),
    ("under other settings", NONE, NONE, (SHOE,), True), ("under other settings, bare", NONE, NONE, NONE, True),
    ("where other settings differ", (SHOE,), NONE, NONE, False),
    ("never reset", (BADGE,), NONE, NONE, False),
    *((f"still {i}", NONE, NONE, NONE, False) for i in range(4, 10)),
    ("still 10", NONE, NONE, (LATE,), False),
    ("worn much earlier", (EARLY,), NONE, NONE, False),
]
STILL = "speck alone", "in the shade's range"
IN_PHASE = "on the hair", "speck, reference only", "small, runtime only", "in another pose", "under other settings", "under other settings, bare"
def draw(path, hair, worn):
    a = np.zeros((60, 80, 3), np.uint8)
    a[10:50, 20:40] = 100
    a[12:20, 44 + hair:48 + hair] = 200
    for patch in worn:
        a[patch[:2]] = patch[2] if len(patch) > 2 else 250
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(a).save(path)
steps, renders, menu, count = [], [], [], 0
def step(control, label, set_):
    steps.append(f"{len(steps)}\t{10 * len(steps) + 1}\t10\t{control}\t{label}\t{set_}")
def render(control, label, worn, hair):
    global count
    name = f"render/{count:04}.png"
    renders.append(f"{name}\t{10 * len(steps)}\t{len(steps) - 1}\t{control}\t{label}\t0")
    for side in ("reference", "runtime"):
        draw(work / side / name, hair[side], worn[side])
    count += 1
def hair(control, swept):
    if control in STILL:
        return {"reference": 0, "runtime": 0}
    if control in ("past the sway", "speck, sways apart"):
        return {"reference": 5 * swept, "runtime": 4 - swept}
    if control in IN_PHASE:
        return {"reference": 4 * swept, "runtime": 4 * swept}
    return {"reference": (0, 2, 4, 1, 3)[count % 5], "runtime": (3, 0, 1, 4, 2)[count % 5]}
step("-", "rest", ""), step("-", "motion", ""), step("-", "settle", "")
render("-", "settle", {"reference": NONE, "runtime": NONE}, {"reference": 0, "runtime": 0})
left = NONE
for i, (control, ref, run, base, folder) in enumerate(CONTROLS):
    menu.append(f"{control}\t{control}\tToggle\tp{i}")
    opened = ",folder=1" if folder else ""
    step(control, "base", f"p{i}=0{opened}")
    render(control, "base", {"reference": base + left, "runtime": base}, hair(control, 0))
    step(control, "Toggle", f"p{i}=1")
    render(control, "Toggle", {"reference": base + left + ref, "runtime": base + run}, hair(control, 1))
    step("-", "reset", f"p{i}=0{opened.replace('1', '0')}")
    if control == "never reset":
        left = ref
for side in ("reference", "runtime"):
    (work / side / "menu.tsv").write_text("\n".join(menu if side == "reference" else [m.split("\t", 1)[1] for m in menu]) + "\n")
(work / "reference" / "steps.tsv").write_text("\n".join(steps) + "\n")
(work / "reference" / "renders.tsv").write_text("\n".join(renders) + "\n")
(work / "reference" / "chains.tsv").write_text("tip\tlength\n")
(work / "reference" / "camera.json").write_text(json.dumps({"background": [0, 0, 0]}))
PY
python3 "$compare" "$work/reference" "$work/runtime" > /dev/null
got=$(cut -f1,9 "$work/runtime/compare-steps.tsv" | tail -n +2)
want=$(printf '%s\t%s\n' "still 1" pass "still 2" pass "still 3" pass "worn once, before" fail "worn much later" fail "shade 1" pass "shade 2" pass \
  "in the shade's range" pass "past the sway" pass "speck, sways apart" fail darkened fail thin fail "on the hair" fail "speck, reference only" pass "speck alone" pass \
  "before one never reset" fail both pass "reference only" fail "runtime only" fail elsewhere fail \
  "small, runtime only" fail "in another pose" pass "where the other pose differs" fail "before other settings" fail "under other settings" pass "under other settings, bare" pass \
  "where other settings differ" fail "never reset" fail "still 4" pass "still 5" pass "still 6" pass "still 7" pass "still 8" pass "still 9" pass \
  "still 10" pass "worn much earlier" fail)
diff <(echo "$want") <(echo "$got") || { echo "the menu score is wrong (wanted <, got >):"; cat "$work/runtime/compare-steps.tsv"; exit 1; }
awk -F'\t' '$1 ~ /^still/ && $8 < 0.5 { apart = 1 } $1 ~ /^small/ && $8 >= 0.5 { together = 1 } END { exit !(apart && together) }' "$work/runtime/compare-steps.tsv" ||
  { echo "no still step's sways miss each other, or the small one's do, so the score is not tested:"; cat "$work/runtime/compare-steps.tsv"; exit 1; }
echo ok
