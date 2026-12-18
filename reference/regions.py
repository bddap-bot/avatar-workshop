#!/usr/bin/env python3
"""usage: regions.py REFERENCE_DIR RUNTIME_DIR [--pixels COUNT]

At the settle render, the regions of at least COUNT pixels (default 200) that one silhouette covers and the other does
not, after a one-pixel opening (a 3x3 erosion, then a 3x3 dilation) of each one-sided mask. Each region prints which
render covers it, its pixels and bounding box, and, where RUNTIME_DIR/id holds the runtime's material id render
(`replay/render.sh`), the material records the runtime draws over it. Exits 1 when any region is listed, 2 when an
input is missing, 3 on any other failure."""
import os
import sys
import traceback


def crashed(kind, value, trace):
    """An uncaught failure exits 3, since Python's own 1 would read as a listed region."""
    traceback.print_exception(kind, value, trace)
    sys.stdout.flush()
    os._exit(3)


sys.excepthook = crashed

import argparse
import collections
import json
from pathlib import Path

import numpy as np

sys.dont_write_bytecode = True
import compare


def missing(why):
    print(why, file=sys.stderr)
    sys.exit(2)


def erode(mask):
    p = np.pad(mask, 1, constant_values=False)
    h, w = mask.shape
    return np.logical_and.reduce([p[y:y + h, x:x + w] for y in range(3) for x in range(3)])


def dilate(mask):
    p = np.pad(mask, 1, constant_values=False)
    h, w = mask.shape
    return np.logical_or.reduce([p[y:y + h, x:x + w] for y in range(3) for x in range(3)])


def components(mask):
    """Each 8-connected component of `mask` as an array of (row, column) pairs."""
    seen = np.zeros_like(mask)
    h, w = mask.shape
    out = []
    for start in zip(*np.nonzero(mask)):
        if seen[start]:
            continue
        seen[start] = True
        queue, part = collections.deque([start]), []
        while queue:
            y, x = queue.popleft()
            part.append((y, x))
            for ny in (y - 1, y, y + 1):
                for nx in (x - 1, x, x + 1):
                    if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        queue.append((ny, nx))
        out.append(np.array(part))
    return out


def inputs(reference, runtime):
    """The settle render's name, the two renders, the reference's background, and the runtime's material id per pixel
    (-1 where none, or None without an id render and records); exits 2 when a render or what names it is missing."""
    for path in (reference / "steps.tsv", reference / "renders.tsv", reference / "camera.json"):
        if not path.exists():
            missing(f"{path} is missing")
    try:
        name = compare.settle_render(reference)
        sky = compare.background(reference)
    except (StopIteration, KeyError, ValueError, IndexError) as e:
        missing(f"{reference} names no settle render and background: {e!r}")
    ref, run = compare.image(reference / name), compare.image(runtime / name)
    if ref is None or run is None or ref.shape != run.shape:
        missing(f"{name}: the runtime's settle render is missing or differs in size from the reference's")
    id_render, records = compare.image(runtime / "id" / name), runtime / "id" / "materials.json"
    material = None
    if id_render is not None and id_render.shape == ref.shape and records.exists():
        material = compare.ids(np.rint(id_render * 255))
        material[material >= len(json.loads(records.read_text()))] = -1
    return name, ref, run, sky, material


def regions(ref, run, sky, material, pixels):
    ref_cover, run_cover = compare.silhouette(ref, sky), compare.silhouette(run, sky)
    out = []
    for side, mask in (("reference", ref_cover & ~run_cover), ("runtime", run_cover & ~ref_cover)):
        for part in components(dilate(erode(mask))):
            if len(part) < pixels:
                continue
            ys, xs = part[:, 0], part[:, 1]
            drawn = "-"
            if material is not None:
                counts = collections.Counter(int(m) for m in material[ys, xs] if m >= 0)
                drawn = ",".join(f"{m}:{n}" for m, n in counts.most_common()) or "-"
            out.append((side, len(part), f"{xs.min()},{ys.min()}-{xs.max()},{ys.max()}", drawn))
    return sorted(out, key=lambda r: -r[1])


def main():
    p = argparse.ArgumentParser()
    p.add_argument("reference", type=Path)
    p.add_argument("runtime", type=Path)
    p.add_argument("--pixels", type=int, default=200)
    a = p.parse_args()
    name, *read = inputs(a.reference, a.runtime)
    table = regions(*read, a.pixels)
    print(f"render {name}")
    print("covered by\tpixels\tbox\truntime records (index:pixels)")
    for row in table:
        print("\t".join(str(c) for c in row))
    sys.exit(1 if table else 0)


if __name__ == "__main__":
    main()
