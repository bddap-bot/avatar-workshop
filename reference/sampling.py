#!/usr/bin/env python3
"""usage: sampling.py RECORDING RUNTIME [--expect SHARES.tsv]

Reads the texture sampling probe (`reference/run.sh PROJECT OUT sampling`) in RECORDING's render and in RUNTIME's
(`replay/render.sh RECORDING RUNTIME`): for every pixel of each probe surface, the mip level its value shows, from
the level values `sampling.json` records, fractional where a pixel blends two levels. Prints, per surface, its pixels,
the reference's and the runtime's median level and the share of pixels on which the runtime shows the reference's level
(within LEVEL_MATCH). Exits 1 if a surface has no pixels or the reference shows, on more
than UNREADABLE_SHARE of them, a value no level or blend of two holds;
with `--expect`, also if a surface's share differs by more than SLACK from the one SHARES.tsv names for it, or the two
name different surfaces."""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "replay"))
from ids import ids
from compare import rows

LEVEL_MATCH = 0.125
# Pixels this far from a surface's edge, so no pixel's samples cover a neighbour.
INSET = 2
# A pixel whose channels differ by more than this (0-255), or whose value lies farther than this from every level and
# blend of two neighbouring levels, shows no level: the probe's textures are grey.
UNREADABLE = 3
UNREADABLE_SHARE = 0.01
# A share measured on one Vulkan driver may move by a few edge pixels on another (0.005 of a facing surface is ~30).
SLACK = 0.005


def linear(v):
    v = np.asarray(v, dtype=np.float64) / 255
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)


def encoded(x):
    return 255 * np.where(x <= 0.0031308, 12.92 * x, 1.055 * x ** (1 / 2.4) - 0.055)


def levels_of(values, levels):
    """The fractional level each 0-255 value shows, blending linearly in linear light between levels whose values fall
    monotonically; and how far (0-255) it lies from the nearest such blend."""
    lin = linear(values)
    lv = linear(levels)
    if not np.all(np.diff(lv) < 0):
        raise SystemExit(f"the levels' values do not fall level by level: {levels}")
    x = np.clip(lin, lv[-1], lv[0])
    k = np.clip(np.searchsorted(-lv, -x, side="right") - 1, 0, len(lv) - 2)
    level = k + (lv[k] - x) / (lv[k] - lv[k + 1])
    off = np.abs(np.asarray(values, dtype=np.float64) - encoded(x))
    return level, off


def inset(mask, n):
    out = mask.copy()
    for _ in range(n):
        m = out.copy()
        m[1:, :] &= out[:-1, :]
        m[:-1, :] &= out[1:, :]
        m[:, 1:] &= out[:, :-1]
        m[:, :-1] &= out[:, 1:]
        out = m
    return out


def gltf(path):
    data = path.read_bytes()
    length = int.from_bytes(data[12:16], "little")
    return json.loads(data[20:20 + length])


def render_name(recording):
    renders = rows(recording / "renders.tsv")
    if len(renders) != 1:
        raise SystemExit(f"the probe's renders.tsv names {len(renders)} renders, not one")
    return renders[0][0]


def surfaces(recording, runtime):
    record = json.loads((recording / "sampling.json").read_text())
    name = render_name(recording)
    reference = np.asarray(Image.open(recording / name).convert("RGB"))
    replay = np.asarray(Image.open(runtime / name).convert("RGB"))
    slot = ids(np.asarray(Image.open(runtime / "id" / name).convert("RGB")))
    index = {m.get("name"): i for i, m in enumerate(gltf(recording / "avatar.glb").get("materials", []))}
    out = []
    for s in record["surfaces"]:
        if s["material"] not in index:
            raise SystemExit(f"the export has no material {s['material']}")
        mask = inset(slot == index[s["material"]], INSET)
        levels = [l[0] for l in s["levels"]]
        ref, ref_off = levels_of(reference[..., 0][mask], levels)
        grey = reference[mask].astype(int)
        ref_off = np.maximum(ref_off, np.abs(grey - grey[:, :1]).max(axis=1))
        replayed, _ = levels_of(replay[..., 0][mask], levels)
        out.append({
            "surface": s["material"], "pixels": int(mask.sum()),
            "reference": float(np.median(ref)) if mask.any() else float("nan"),
            "runtime": float(np.median(replayed)) if mask.any() else float("nan"),
            "share": float(np.mean(np.abs(replayed - ref) <= LEVEL_MATCH)) if mask.any() else 0.0,
            "unreadable": float(np.mean(ref_off > UNREADABLE)) if mask.any() else 1.0,
        })
    return record, out


def main(argv):
    if len(argv) not in (2, 4) or (len(argv) == 4 and argv[2] != "--expect"):
        raise SystemExit(__doc__)
    record, rows = surfaces(Path(argv[0]), Path(argv[1]))
    print(f"anisotropic_filtering\t{record['anisotropic_filtering']}")
    print("surface\tpixels\treference_level\truntime_level\tshare\tunreadable")
    for r in rows:
        print(f"{r['surface']}\t{r['pixels']}\t{r['reference']:.2f}\t{r['runtime']:.2f}\t{r['share']:.4f}\t{r['unreadable']:.4f}")
    failed = 0
    for r in rows:
        if r["pixels"] == 0 or r["unreadable"] > UNREADABLE_SHARE:
            print(f"FAIL: {r['surface']}: {r['pixels']} pixels, {r['unreadable']:.4f} of them unreadable in the reference")
            failed += 1
    if len(argv) == 2:
        return 1 if failed else 0
    expect = dict(l.split("\t") for l in Path(argv[3]).read_text().splitlines() if l and not l.startswith("#"))
    for name in sorted(set(expect) - {r["surface"] for r in rows}):
        print(f"FAIL: {name} names no surface of the probe")
        failed += 1
    for r in rows:
        if r["surface"] not in expect:
            print(f"FAIL: {r['surface']} has no expected share")
            failed += 1
        elif abs(r["share"] - float(expect[r["surface"]])) > SLACK:
            print(f"FAIL: {r['surface']}: share {r['share']:.4f}, not {expect[r['surface']]}")
            failed += 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
