#!/usr/bin/env python3
"""usage: chroma.py REFERENCE_DIR RUNTIME_DIR [--within DIFFERENCE] [--pixels COUNT]

At the settle render, the runtime's mean CIELAB chroma less the reference's over the pixels both silhouettes cover, and
over each material record's share of them (RUNTIME_DIR/id, `replay/render.sh`) of at least COUNT pixels (default 1000),
with the lightness difference beside each. Exits 1 when any of those chroma differences is past DIFFERENCE (default 0.5),
2 when an input is missing or the silhouettes share no pixel."""
import argparse
import json
import sys
from pathlib import Path

import numpy as np

sys.dont_write_bytecode = True
import compare


def missing(why):
    print(why, file=sys.stderr)
    sys.exit(2)


def rows(reference, runtime, pixels):
    name = compare.settle_render(reference)
    ref, run, id_ = compare.image(reference / name), compare.image(runtime / name), compare.image(runtime / "id" / name)
    if ref is None or run is None or ref.shape != run.shape:
        missing(f"{name}: the runtime's settle render is missing or differs in size from the reference's")
    if id_ is None or id_.shape != ref.shape or not (runtime / "id" / "materials.json").exists():
        missing(f"{name}: the runtime has no material id render of its settle render and records")
    both = compare.silhouette(ref, compare.background(reference)) & compare.silhouette(run, compare.background(reference))
    if not both.any():
        missing(f"{name}: the two silhouettes share no pixel")
    count = len(json.loads((runtime / "id" / "materials.json").read_text()))
    material = compare.ids(np.rint(id_ * 255))
    out = [("all", int(both.sum()), compare.colour_difference(ref, run, both))]
    for m in np.unique(material[both & (material >= 0) & (material < count)]):
        mask = both & (material == m)
        if mask.sum() >= pixels:
            out.append((f"record {m}", int(mask.sum()), compare.colour_difference(ref, run, mask)))
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument("reference", type=Path)
    p.add_argument("runtime", type=Path)
    p.add_argument("--within", type=float, default=0.5)
    p.add_argument("--pixels", type=int, default=1000)
    a = p.parse_args()
    try:
        table = rows(a.reference, a.runtime, a.pixels)
    except (OSError, StopIteration, ValueError, KeyError, IndexError, TypeError) as e:
        missing(f"{a.reference} or {a.runtime} lacks what the settle render's score reads: {e!r}")
    within = [abs(d["chroma"]) <= a.within for _, _, d in table]
    print("part\tpixels\tchroma difference\tlightness difference\twithin")
    for (label, n, d), ok in zip(table, within):
        print(f"{label}\t{n}\t{d['chroma']:+.2f}\t{d['lightness']:+.2f}\t{'yes' if ok else 'no'}")
    sys.exit(0 if all(within) else 1)


if __name__ == "__main__":
    main()
